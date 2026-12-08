use super::*;
use serde_json::json;

fn temp_root(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("apim-sync-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn doc(summary: &str, body_props: Value, extra_query: bool) -> Value {
    let mut params = vec![json!({ "in": "path", "name": "id", "required": true, "schema": { "type": "integer" } })];
    if extra_query {
        params.push(json!({ "in": "query", "name": "verbose", "schema": { "type": "boolean" } }));
    }
    json!({
        "openapi": "3.0.1",
        "info": { "title": "用户服务", "version": "1" },
        "servers": [{ "url": "http://localhost:8080" }],
        "paths": {
            "/users/{id}": {
                "post": {
                    "tags": ["用户"],
                    "summary": summary,
                    "x-source": "com.demo.UserController#update",
                    "parameters": params,
                    "requestBody": { "content": { "application/json": {
                        "schema": { "type": "object", "properties": body_props }
                    } } }
                }
            },
            "/users": {
                "get": {
                    "tags": ["用户"],
                    "summary": "用户列表",
                    "x-source": "com.demo.UserController#list"
                }
            }
        }
    })
}

fn all_apis(dir: &Path) -> Vec<Existing> {
    let mut v = Vec::new();
    collect_apis(dir, &mut v);
    v
}

#[test]
fn repeated_sync_updates_in_place_and_keeps_user_content() {
    let root = temp_root("repeat");
    let opts = OpenApiSyncOptions::default();
    let first = sync_openapi_value(&root, &doc("更新用户", json!({ "name": { "type": "string" } }), false), &opts).unwrap();
    assert_eq!((first.created, first.updated), (2, 0));
    let folder = root.join("用户服务");
    let apis = all_apis(&folder);
    assert_eq!(apis.len(), 2);

    // 用户在 App 里改动：Mock、参数值、额外 Header、请求体示例值
    let target = apis.iter().find(|e| e.api.method == "POST").unwrap();
    let mut edited = target.api.clone();
    edited.mock.enabled = true;
    edited.mock.body = "{\"ok\":true}".into();
    edited.params[0].value = "42".into();
    edited.headers.push(KeyValue {
        key: "Authorization".into(),
        value: "Bearer x".into(),
        enabled: true,
        description: String::new(),
        is_file: false,
    });
    edited.body.raw = "{\"name\":\"张三\"}".into();
    write_pretty(&target.path, &edited).unwrap();

    // 再次同步同一份文档：不新建、不覆盖用户内容
    let second = sync_openapi_value(&root, &doc("更新用户", json!({ "name": { "type": "string" } }), false), &opts).unwrap();
    assert_eq!((second.created, second.updated, second.unchanged), (0, 0, 2));
    assert_eq!(fs::read_dir(&root).unwrap().flatten().filter(|e| is_real_dir(&e.path()) && !e.file_name().to_string_lossy().starts_with('.')).count(), 1);

    // 代码变化：改名、新增 query、请求体增加字段
    let third = sync_openapi_value(
        &root,
        &doc("修改用户", json!({ "name": { "type": "string" }, "age": { "type": "integer" } }), true),
        &opts,
    )
    .unwrap();
    assert_eq!((third.created, third.updated, third.unchanged), (0, 1, 1));
    let api = read_api_file(&target.path.to_string_lossy()).unwrap();
    assert_eq!(api.name, "修改用户");
    assert_eq!(api.uuid, target.api.uuid);
    assert!(api.mock.enabled);
    assert_eq!(api.params[0].value, "42");
    assert!(api.headers.iter().any(|h| h.key == "Authorization"));
    assert!(api.query.iter().any(|q| q.key == "verbose"));
    // 请求体结构变了，取新的示例
    assert!(api.body.raw.contains("age"));
    // 覆盖前保存了旧版本
    let ver_dir = root.join(crate::VERSION_DATA_DIR).join(&api.uuid);
    assert_eq!(fs::read_dir(ver_dir).unwrap().count(), 1);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn matches_by_source_when_path_changes_and_marks_missing() {
    let root = temp_root("source");
    let opts = OpenApiSyncOptions { folder: Some("后端".into()), mark_missing: true };
    sync_openapi_value(&root, &doc("更新用户", json!({}), false), &opts).unwrap();

    // 路径改了，但 x-source 相同 → 原地更新；/users 不再出现 → 标记废弃
    let mut d = doc("更新用户", json!({}), false);
    let item = d["paths"]["/users/{id}"].take();
    d["paths"] = json!({ "/v2/users/{userId}": item });
    d["paths"]["/v2/users/{userId}"]["post"]["parameters"][0]["name"] = json!("userId");
    let r = sync_openapi_value(&root, &d, &opts).unwrap();
    assert_eq!((r.created, r.updated, r.deprecated), (0, 1, 1));
    let apis = all_apis(&root.join("后端"));
    assert_eq!(apis.len(), 2);
    let moved = apis.iter().find(|e| e.api.method == "POST").unwrap();
    assert_eq!(moved.api.path, "/v2/users/{userId}");
    assert_eq!(moved.api.url, "http://localhost:8080/v2/users/{userId}");
    assert!(apis.iter().find(|e| e.api.method == "GET").unwrap().api.deprecated);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn renamed_method_takes_over_same_path() {
    let root = temp_root("rename");
    let opts = OpenApiSyncOptions { folder: Some("后端".into()), mark_missing: true };
    sync_openapi_value(&root, &doc("更新用户", json!({}), false), &opts).unwrap();
    let uuid_before = all_apis(&root.join("后端")).into_iter().find(|e| e.api.method == "POST").unwrap().api.uuid;

    // 方法改名：x-source 变了，路径不变 → 原地更新，不重复创建、不标废弃
    let mut d = doc("更新用户", json!({}), false);
    d["paths"]["/users/{id}"]["post"]["x-source"] = json!("com.demo.UserController#modify");
    let r = sync_openapi_value(&root, &d, &opts).unwrap();
    assert_eq!((r.created, r.updated, r.deprecated), (0, 1, 0));
    let apis = all_apis(&root.join("后端"));
    assert_eq!(apis.len(), 2);
    let post = apis.iter().find(|e| e.api.method == "POST").unwrap();
    assert_eq!(post.api.uuid, uuid_before);
    assert_eq!(post.api.source, "com.demo.UserController#modify");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn match_key_normalizes_path_params() {
    assert_eq!(match_key("get", "/a/{id}/"), match_key("GET", "/a/:userId"));
    assert_eq!(match_key("get", "/f/{id}.json"), "GET /f/{}.json");
    assert_ne!(match_key("get", "/a"), match_key("post", "/a"));
}

#[test]
fn rebase_url_keeps_custom_prefix() {
    assert_eq!(rebase_url("{{base}}/a/{id}", "/a/{id}", "/b/{id}", "http://x/b/{id}"), "{{base}}/b/{id}");
    assert_eq!(rebase_url("", "", "/b", "http://x/b"), "http://x/b");
}

#[test]
fn rejects_non_openapi() {
    let root = temp_root("reject");
    assert!(sync_openapi_value(&root, &json!({ "foo": 1 }), &OpenApiSyncOptions::default()).is_err());
    assert!(sync_openapi_value(&root, &json!({ "openapi": "3.0.0", "paths": {} }), &OpenApiSyncOptions::default()).is_err());
    let _ = fs::remove_dir_all(&root);
}
