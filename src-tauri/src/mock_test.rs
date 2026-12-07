    use super::*;

    #[test]
    fn test_parse_route_segments() {
        let mut api = ApiFile {
        source: String::new(),
        pack: vec![],
        unpack: vec![],
        net: None,
        mq: None,
            uuid: "test-uuid".into(),
            name: "t".into(),
            method: "GET".into(),
            path: "/api/users/{id}".into(),
            url: String::new(),
            description: String::new(),
            headers: vec![],
            query: vec![],
            params: vec![],
            body: crate::BodyData::default(),
            mock: crate::MockConfig {
                enabled: true,
                status: 200,
                headers: vec![],
                delay: 5,
                body: "{\"id\": \"{{path.id}}\"}".into(),
            },
            prescript: String::new(),
            examples: vec![],
            responses: vec![],
            doc_params: vec![],
            deprecated: false,
            protocol: "http".into(),
        };
        let route = parse_route(&api).unwrap();
        assert_eq!(route.segments.len(), 3);
        match &route.segments[0] {
            Segment::Literal(l) => assert_eq!(l, "api"),
            _ => panic!(),
        }
        match &route.segments[2] {
            Segment::Param(p) => assert_eq!(p, "id"),
            _ => panic!(),
        }
        assert_eq!(route.method, "GET");
        assert_eq!(route.delay_ms, 5);
        assert!(route.body.contains("{{path.id}}"));

        // 未启用 mock 则返回 None
        api.mock.enabled = false;
        assert!(parse_route(&api).is_none());

        // 空方法 → ANY
        api.mock.enabled = true;
        api.method = "".into();
        assert_eq!(parse_route(&api).unwrap().method, "ANY");

        // :id 语法
        api.method = "POST".into();
        api.path = "/v1/orders/:orderId".into();
        let r2 = parse_route(&api).unwrap();
        match &r2.segments[2] {
            Segment::Param(p) => assert_eq!(p, "orderId"),
            _ => panic!(),
        }
    }

    #[test]
    fn test_scan_workspace() {
        // 构造临时工作区（原示例工作区 examples/demo-workspace 已删除），
        // 覆盖：多级目录 / 多方法、未启用 mock、分组说明文件、Webhook（不支持 Mock）
        let root = std::env::temp_dir().join(format!("apim-scan-mock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("用户管理")).unwrap();
        std::fs::create_dir_all(root.join("订单管理").join("子分组")).unwrap();

        let api = |method: &str, path: &str, mock_enabled: bool, protocol: &str| {
            serde_json::json!({
                "uuid": format!("u-{method}-{path}"),
                "name": format!("{method} {path}"),
                "method": method,
                "path": path,
                "url": "", "description": "", "headers": [], "query": [], "params": [],
                "body": { "mode": "none", "raw": "", "form": [] },
                "mock": { "enabled": mock_enabled, "status": 200, "headers": [], "delay": 0, "body": "{}" },
                "examples": [], "responses": [], "docParams": [], "deprecated": false,
                "protocol": protocol
            })
        };
        let write = |rel: &str, v: serde_json::Value| {
            std::fs::write(root.join(rel), serde_json::to_string_pretty(&v).unwrap()).unwrap();
        };

        // 4 条启用 mock 的接口（含多级分组）
        write("用户管理/获取用户.json", api("GET", "/api/users/{id}", true, "http"));
        write("用户管理/创建用户.json", api("POST", "/api/users", true, "http"));
        write("订单管理/删除订单.json", api("DELETE", "/api/orders/{id}", true, "http"));
        write("订单管理/子分组/订单预检.json", api("OPTIONS", "/api/orders", true, "http"));
        // 以下均不应产生 mock 路由
        write("订单管理/未启用 mock.json", api("GET", "/api/off", false, "http"));
        write("订单管理/回调通知.json", api("POST", "/notify", true, "webhook"));
        write(INFO_FILE, serde_json::json!({ "name": "订单管理" }));

        let routes = scan_workspace(&root);
        assert_eq!(routes.len(), 4, "期望 4 条 mock 路由");
        let methods: Vec<&str> = routes.iter().map(|r| r.method.as_str()).collect();
        assert!(methods.contains(&"GET"));
        assert!(methods.contains(&"POST"));
        assert!(methods.contains(&"DELETE"));
        // Webhook 接口不支持 Mock，不应注册路由
        assert!(!routes.iter().any(|r| r.segments.iter().any(|s| matches!(s, Segment::Literal(l) if l == "notify"))));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_custom_mock_crud() {
        let d = std::env::temp_dir().join(format!("apim-custom-mock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();

        // 空目录 → 空列表
        assert!(list_custom_mocks_impl(&d).is_empty());

        // 保存两个占位符
        save_custom_mock_impl(
            &d,
            &CustomMock { name: "cusId".into(), enabled: true, desc: "自定义ID".into(), code: "(ctx) => 'CUS-' + ctx.randInt(1, 9)".into() },
            None,
        )
        .unwrap();
        save_custom_mock_impl(
            &d,
            &CustomMock { name: "cusTime".into(), enabled: false, desc: "自定义时间".into(), code: "(ctx) => 'T'".into() },
            None,
        )
        .unwrap();
        let list = list_custom_mocks_impl(&d);
        assert_eq!(list.len(), 2);
        let cus_id = list.iter().find(|m| m.name == "cusId").unwrap();
        assert!(cus_id.enabled);
        assert_eq!(cus_id.desc, "自定义ID");
        assert!(cus_id.code.contains("randInt"));
        let cus_time = list.iter().find(|m| m.name == "cusTime").unwrap();
        assert!(!cus_time.enabled);

        // 重命名：old_name 指向旧名，旧文件被删除
        save_custom_mock_impl(
            &d,
            &CustomMock { name: "cusUid".into(), enabled: true, desc: "改名".into(), code: "(ctx) => 'U'".into() },
            Some("cusId"),
        )
        .unwrap();
        let list = list_custom_mocks_impl(&d);
        assert_eq!(list.len(), 2);
        assert!(list.iter().any(|m| m.name == "cusUid"));
        assert!(!list.iter().any(|m| m.name == "cusId"));

        // 与内置 mock.js 冲突
        let r = save_custom_mock_impl(&d, &CustomMock { name: "cname".into(), enabled: true, desc: "".into(), code: "x".into() }, None);
        assert!(r.is_err());
        // 重复名称
        let r2 = save_custom_mock_impl(&d, &CustomMock { name: "cusUid".into(), enabled: true, desc: "".into(), code: "y".into() }, None);
        assert!(r2.is_err());
        // 非法名称
        let r3 = save_custom_mock_impl(&d, &CustomMock { name: "1bad".into(), enabled: true, desc: "".into(), code: "y".into() }, None);
        assert!(r3.is_err());
        // 空代码
        let r4 = save_custom_mock_impl(&d, &CustomMock { name: "ok".into(), enabled: true, desc: "".into(), code: " ".into() }, None);
        assert!(r4.is_err());

        // 删除
        delete_custom_mock_impl(&d, "cusTime").unwrap();
        let list = list_custom_mocks_impl(&d);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "cusUid");

        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn test_apply_env_vars() {
        let mut envs = HashMap::new();
        envs.insert("token".to_string(), "T-123".to_string());
        envs.insert("baseUrl".to_string(), "http://x".to_string());
        envs.insert("path".to_string(), "应被保留".to_string()); // 系统变量不替换
        let out = apply_env_vars(
            "{\"token\": \"{{token}}\", \"base\": \"{{baseUrl}}\", \"p\": \"{{path}}\", \"pd\": \"{{path.id}}\"}",
            &envs,
        );
        assert!(out.contains("\"T-123\""));
        assert!(out.contains("\"http://x\""));
        assert!(out.contains("{{path}}")); // 保留
        assert!(out.contains("{{path.id}}")); // 保留
    }
// 临时验证脚本（并入 mock_test.rs 运行一次后删除）
#[test]
fn test_render_mock_body() {
    let d = std::env::temp_dir().join(format!("apim-verify-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let api = serde_json::json!({
        "uuid": "u1", "name": "t", "method": "GET", "path": "/api/users/{id}",
        "url": "", "description": "", "headers": [], "query": [], "params": [],
        "body": { "mode": "json", "raw": "", "form": [] },
        "mock": { "enabled": true, "status": 200, "headers": [], "delay": 0,
                  "body": "{\n  \"code\": 0,\n  \"data\": { \"name\": \"@cname\", \"age\": \"@integer(1,100)\", \"tags|1-2\": [\"a\",\"b\",\"c\"] }\n}" },
        "examples": [], "responses": [], "docParams": [], "deprecated": false,
        "protocol": "http"
    });
    std::fs::write(d.join("t.json"), serde_json::to_string_pretty(&api).unwrap()).unwrap();
    let routes = scan_workspace(&d);
    assert_eq!(routes.len(), 1, "应扫描到 1 条路由");
    let customs = list_custom_mocks_impl(&d);
    let out = render_mock_body(&routes[0].body, &customs);
    eprintln!("RENDERED: {}", out);
    assert!(out.contains("code"));
    assert!(out.contains("data"));
    // 非 JSON body 原样返回
    let text = render_mock_body("<html>hi @cname</html>", &customs);
    assert_eq!(text, "<html>hi @cname</html>");
    // 单模板元素 list|min-max：生成 min~max 条（可重复）
    let out2 = render_mock_body(r#"{"list|1-5":[{"id":"@integer(1,100)"}]}"#, &customs);
    let v2: serde_json::Value = serde_json::from_str(&out2).unwrap();
    let arr = v2["list"].as_array().unwrap();
    assert!(
        (1..=5).contains(&arr.len()),
        "list|1-5 长度应为 1-5，实际 {}",
        arr.len()
    );
    assert!(arr.iter().all(|x| x["id"].is_string()));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn test_custom_mock_rendered_in_body() {
    let d = std::env::temp_dir().join(format!("apim-cusrender-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(crate::MOCK_DATA_DIR)).unwrap();
    // 默认模板风格：多行 JS + const + 字符串拼接
    std::fs::write(
        d.join(crate::MOCK_DATA_DIR).join("cusNo.js"),
        "/**\n * @enabled true\n * @desc 自定义编号\n */\n(ctx) => { const no = ctx.randInt(1000, 9999); return \"CUS-\" + no; }",
    )
    .unwrap();
    // demo 风格：ctx.pick 直接返回
    std::fs::write(
        d.join(crate::MOCK_DATA_DIR).join("zodiac.js"),
        "/**\n * @enabled true\n * @desc 星座\n */\n(ctx) => ctx.pick([\"白羊座\", \"双鱼座\"]) ",
    )
    .unwrap();
    // 未启用：不生效
    std::fs::write(
        d.join(crate::MOCK_DATA_DIR).join("off.js"),
        "/**\n * @enabled false\n */\n(ctx) => 'OFF'",
    )
    .unwrap();
    let customs = list_custom_mocks_impl(&d);
    assert_eq!(customs.len(), 3);
    let out = render_mock_body(r#"{"no": "@cusNo", "zodiac": "@zodiac", "off": "@off"}"#, &customs);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(v["no"].as_str().unwrap().starts_with("CUS-"), "no 应为 CUS- 前缀，实际 {}", v["no"]);
    assert!(
        ["白羊座", "双鱼座"].contains(&v["zodiac"].as_str().unwrap()),
        "zodiac 应为星座之一，实际 {}",
        v["zodiac"]
    );
    assert_eq!(v["off"], "@off", "未启用占位符应原样保留");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn test_new_builtin_mock_values() {
    for _ in 0..300 {
        // 车牌号：7 位（蓝牌）或 8 位（新能源）
        let plate = builtin_mock_value("plate", "").unwrap();
        let plate_chars = plate.chars().count();
        assert!(
            plate_chars == 7 || plate_chars == 8,
            "plate 长度异常: {plate}"
        );
        assert!(
            !plate.chars().next().unwrap().is_ascii(),
            "plate 应以汉字开头: {plate}"
        );

        // 银行卡号：16/19 位且 Luhn 合法
        let bc = builtin_mock_value("bankcard", "").unwrap();
        assert!(bc.len() == 16 || bc.len() == 19, "bankcard 长度异常: {bc}");
        let sum: u64 = bc
            .chars()
            .rev()
            .enumerate()
            .map(|(i, c)| {
                let mut v = c.to_digit(10).unwrap() as u64 * if i % 2 == 1 { 2 } else { 1 };
                if v > 9 {
                    v -= 9;
                }
                v
            })
            .sum();
        assert_eq!(sum % 10, 0, "bankcard Luhn 校验失败: {bc}");

        // IPv4 / IPv6 / MAC
        assert_eq!(builtin_mock_value("ipv4", "").unwrap().split('.').count(), 4);
        assert_eq!(builtin_mock_value("ipv6", "").unwrap().split(':').count(), 8);
        assert_eq!(builtin_mock_value("mac", "").unwrap().split(':').count(), 6);

        // ISBN-13：978/979 开头、13 位
        let isbn = builtin_mock_value("isbn", "").unwrap();
        assert_eq!(isbn.len(), 13, "isbn 长度异常: {isbn}");
        assert!(isbn.starts_with("978") || isbn.starts_with("979"), "isbn 前缀异常: {isbn}");
    }
    // @ip 与 @ipv4 等价（mock.js 兼容）
    assert_eq!(builtin_mock_value("ip", "").unwrap().split('.').count(), 4);
}

#[test]
fn test_user_agent_builtin() {
    let prefixes = [
        "Mozilla/", "curl/", "PostmanRuntime/", "Go-http-client/", "Apache-HttpClient/",
    ];
    for _ in 0..100 {
        let ua = builtin_mock_value("ua", "").unwrap();
        assert!(!ua.is_empty(), "ua 不应为空");
        assert!(
            prefixes.iter().any(|p| ua.starts_with(p)),
            "ua 前缀异常: {ua}"
        );
    }
}

    #[test]
    fn test_mock_rules_are_bounded() {
        // 超大数量：钳制到上限，不会耗尽内存
        let out = render_mock_body(r#"{"list|1-99999999999": [1]}"#, &[]);
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(v["list"].as_array().unwrap().len() <= 1000);
        // 负数范围：不会 capacity overflow panic
        let out = render_mock_body(r#"{"a|1--5": [1], "s|-3": "x", "o|-2": {"k": 1}}"#, &[]);
        assert!(serde_json::from_str::<serde_json::Value>(&out).is_ok());
        // 字符串重复：结果长度受限
        let out = render_mock_body(r#"{"s|99999999": "abcdef"}"#, &[]);
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(v["s"].as_str().unwrap().len() <= 1 << 20);
        // 极端整数范围 / 小数位：不 panic
        let out = render_mock_body(
            r#"{"i": "@integer(-9223372036854775808,9223372036854775807)", "f": "@float(0,1,-1)", "t": "@string(99999999999)"}"#,
            &[],
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(v["t"].as_str().unwrap().len() <= 1000);
    }

fn test_route(path: &str, source: &str, uuid: &str) -> MockRoute {
    MockRoute {
        method: "GET".into(),
        segments: vec![Segment::Literal(path.into())],
        status: 200,
        headers: vec![],
        delay_ms: 0,
        body: String::new(),
        source: PathBuf::from(source),
        uuid: uuid.into(),
    }
}

#[test]
fn test_apply_api_route_keeps_position() {
    let mut routes = vec![test_route("a", "/w/a.json", "ua"), test_route("b", "/w/b.json", "ub"), test_route("c", "/w/c.json", "uc")];
    // 按来源路径命中：原位替换
    apply_api_route(&mut routes, Path::new("/w/b.json"), "ub", Some(test_route("b2", "/w/b.json", "ub")));
    let names: Vec<String> = routes.iter().map(|r| route_path_str(r)).collect();
    assert_eq!(names, vec!["/a", "/b2", "/c"]);
    // 来源路径对不上时按 uuid 兜底（如文件被改名）
    apply_api_route(&mut routes, Path::new("/w/a-renamed.json"), "ua", Some(test_route("a2", "/w/a-renamed.json", "ua")));
    assert_eq!(route_path_str(&routes[0]), "/a2");
    assert_eq!(routes[0].source, PathBuf::from("/w/a-renamed.json"));
    // Mock 关闭：删除对应路由
    apply_api_route(&mut routes, Path::new("/w/b.json"), "ub", None);
    assert_eq!(routes.len(), 2);
    assert_eq!(route_path_str(&routes[1]), "/c");
    // 新开启：追加到末尾
    apply_api_route(&mut routes, Path::new("/w/d.json"), "ud", Some(test_route("d", "/w/d.json", "ud")));
    assert_eq!(route_path_str(&routes[2]), "/d");
    // 都不存在且无新路由：不变
    apply_api_route(&mut routes, Path::new("/w/x.json"), "", None);
    assert_eq!(routes.len(), 3);
}

#[test]
fn test_load_api_route_single_file() {
    let root = std::env::temp_dir().join(format!("apim-load-route-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("g")).unwrap();
    std::fs::create_dir_all(root.join(".hidden")).unwrap();
    let api = |enabled: bool| {
        serde_json::json!({
            "uuid": "u-1", "name": "n", "method": "GET", "path": "/api/one",
            "url": "", "description": "", "headers": [], "query": [], "params": [],
            "body": { "mode": "none", "raw": "", "form": [] },
            "mock": { "enabled": enabled, "status": 200, "headers": [], "delay": 0, "body": "{}" },
            "examples": [], "responses": [], "docParams": [], "deprecated": false, "protocol": "http"
        })
        .to_string()
    };
    let f = root.join("g").join("one.json");
    std::fs::write(&f, api(true)).unwrap();
    let (uuid, route) = load_api_route(&root, &f);
    assert_eq!(uuid, "u-1");
    let route = route.unwrap();
    assert_eq!(route.source, f);
    assert_eq!(route_path_str(&route), "/api/one");
    // 与 scan_workspace 的结果一致（来源路径相同，可被单接口热更新定位）
    let scanned = scan_workspace(&root);
    assert_eq!(scanned.len(), 1);
    assert_eq!(scanned[0].source, f);
    // Mock 关闭：uuid 仍返回（用于兜底删除），路由为 None
    std::fs::write(&f, api(false)).unwrap();
    let (uuid, route) = load_api_route(&root, &f);
    assert_eq!(uuid, "u-1");
    assert!(route.is_none());
    // 点开头目录 / 不存在的文件：与 scan 一致，不收录
    let hidden = root.join(".hidden").join("one.json");
    std::fs::write(&hidden, api(true)).unwrap();
    assert!(load_api_route(&root, &hidden).1.is_none());
    assert!(load_api_route(&root, &root.join("g").join("missing.json")).1.is_none());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn test_custom_mock_compiled_once_per_render() {
    // 同一次渲染内：同一段代码只编译一次（闭包计数器递增），ctx.seq 共享、不重复
    let customs = vec![
        CustomMock {
            name: "counter".into(),
            enabled: true,
            desc: String::new(),
            code: "(() => { let n = 0; return (ctx) => ++n; })()".into(),
        },
        CustomMock { name: "sid".into(), enabled: true, desc: String::new(), code: "(ctx) => ctx.seq()".into() },
        CustomMock { name: "bad".into(), enabled: true, desc: String::new(), code: "(ctx) => {".into() },
    ];
    let out = render_mock_body(r#"{"list|5": [{"n": "@counter", "s": "@sid", "b": "@bad"}]}"#, &customs);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let arr = v["list"].as_array().unwrap();
    let ns: Vec<&str> = arr.iter().map(|x| x["n"].as_str().unwrap()).collect();
    assert_eq!(ns, vec!["1", "2", "3", "4", "5"]);
    let mut ss: Vec<&str> = arr.iter().map(|x| x["s"].as_str().unwrap()).collect();
    ss.sort();
    ss.dedup();
    assert_eq!(ss.len(), 5, "ctx.seq 在同一次渲染内应不重复");
    // 编译失败的占位符保留原样
    assert!(arr.iter().all(|x| x["b"] == "@bad"));
    // 下一次渲染重新开始（Context 不跨请求复用）
    let out2 = render_mock_body(r#"{"n": "@counter"}"#, &customs);
    let v2: serde_json::Value = serde_json::from_str(&out2).unwrap();
    assert_eq!(v2["n"], "1");
}

#[test]
fn test_custom_mock_runaway_code_keeps_placeholder() {
    // 死循环：触发循环上限或整体超时，占位符保留原样，其余字段照常渲染
    let customs = vec![CustomMock {
        name: "spin".into(),
        enabled: true,
        desc: String::new(),
        code: "(ctx) => { while (true) {} }".into(),
    }];
    let out = render_mock_body(r#"{"a": "@spin", "b": "@integer(1,1)"}"#, &customs);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["a"], "@spin");
    assert_eq!(v["b"], "1");
}
