//! 由 export.rs 拆分：OpenAPI 3.0
#[allow(unused_imports)]
use crate::{read_api, read_info_file, sanitize_filename, ApiFile, BodyData, KeyValue, MockConfig, ENV_FILE, INFO_FILE};
#[allow(unused_imports)]
use serde_json::{json, Map, Value};
#[allow(unused_imports)]
use std::collections::BTreeMap;
#[allow(unused_imports)]
use std::fs;
#[allow(unused_imports)]
use std::path::{Path, PathBuf};

/// 生成 OpenAPI 3.0 规范 YAML 文本（内容与 to_openapi 完全一致，仅序列化为 YAML）
pub fn to_openapi_yaml(title: &str, apis: &[(Vec<(String, bool)>, ApiFile)]) -> Result<String, String> {
    serde_yaml::to_string(&to_openapi(title, apis)).map_err(|e| format!("序列化失败: {e}"))
}

/// 把接口地址拆成 (服务地址, 路径)：
/// - path 非空：路径取 path（去掉 ?query），url（去掉 ?query）以该路径结尾时前缀即服务地址
/// - path 为空：从 url 拆出 scheme://host（或 {{变量}} 前缀）作服务地址，其余为路径
pub(crate) fn split_server_path(api: &ApiFile) -> (String, String) {
    let strip_q = |s: &str| s.split(['?', '#']).next().unwrap_or("").trim().to_string();
    let url = strip_q(&api.url);
    let path = strip_q(&api.path);
    if !path.is_empty() && !path.contains("://") {
        let mut p = path.clone();
        if !p.starts_with('/') {
            p.insert(0, '/');
        }
        let server = url
            .strip_suffix(p.as_str())
            .or_else(|| url.strip_suffix(path.as_str()))
            .map(|s| s.trim_end_matches('/').to_string())
            .unwrap_or_default();
        return (server, p);
    }
    let full = if url.is_empty() { path } else { url };
    if let Some(i) = full.find("://") {
        let after = &full[i + 3..];
        return match after.find('/') {
            Some(j) => (full[..i + 3 + j].to_string(), after[j..].to_string()),
            None => (full.clone(), "/".to_string()),
        };
    }
    // {{baseUrl}}/xxx 形式
    if full.starts_with("{{") {
        if let Some(e) = full.find("}}") {
            let rest = &full[e + 2..];
            let p = if rest.is_empty() { "/".to_string() } else if rest.starts_with('/') { rest.to_string() } else { format!("/{rest}") };
            return (full[..e + 2].to_string(), p);
        }
    }
    if full.is_empty() {
        return (String::new(), String::new());
    }
    let p = if full.starts_with('/') { full } else { format!("/{full}") };
    (String::new(), p)
}

/// 生成 OpenAPI 3.0 规范 JSON
/// - 文档级 servers 取出现最多的服务地址；与之不同的接口在 operation 上单独写 servers，导入时据此还原完整 url
/// - 同一路径 + 同一方法重复时只保留第一个（OpenAPI 的 paths 键必须是合法路径，同一路径同一方法只能有一个 operation）
pub fn to_openapi(title: &str, apis: &[(Vec<(String, bool)>, ApiFile)]) -> Value {
    let mut paths: Map<String, Value> = Map::new();
    let split: Vec<(String, String)> = apis.iter().map(|(_, a)| split_server_path(a)).collect();
    // 统计服务地址出现次数（保持首次出现顺序，次数相同取先出现的）
    let mut server_counts: Vec<(String, usize)> = Vec::new();
    for (srv, _) in &split {
        if srv.is_empty() {
            continue;
        }
        match server_counts.iter_mut().find(|(s, _)| s == srv) {
            Some(e) => e.1 += 1,
            None => server_counts.push((srv.clone(), 1)),
        }
    }
    let mut main_server = String::new();
    let mut best = 0;
    for (s, c) in &server_counts {
        if *c > best {
            best = *c;
            main_server = s.clone();
        }
    }
    for ((segs, api), (srv, p)) in apis.iter().zip(split.iter()) {
        if p.is_empty() {
            continue;
        }
        let method = api.method.trim().to_lowercase();
        if !is_valid_method(&method) {
            continue;
        }
        if paths.get(p).and_then(|v| v.get(&method)).is_some() {
            continue; // 重复的 路径 + 方法：保留第一个
        }
        let mut operation = openapi_operation(segs, api);
        if srv != &main_server {
            // 与文档级服务地址不同：operation 级 servers（无服务地址时写 "/" 表示相对当前主机）
            let u = if srv.is_empty() { "/".to_string() } else { srv.clone() };
            operation["servers"] = json!([{ "url": u }]);
        }
        let entry = paths.entry(p.clone()).or_insert_with(|| json!({}));
        let obj = entry.as_object_mut().expect("paths 条目为对象");
        obj.insert(method, operation);
    }
    let mut doc = json!({
        "openapi": "3.0.1",
        "info": {
            "title": if title.trim().is_empty() { "API 文档" } else { title },
            "version": "1.0.0",
            "description": "由 API Manager 导出的 OpenAPI 规范"
        },
        "paths": Value::Object(paths)
    });
    if !main_server.is_empty() {
        doc["servers"] = json!([{ "url": main_server }]);
    }
    doc
}

pub(crate) fn is_valid_method(m: &str) -> bool {
    matches!(m, "get" | "put" | "post" | "delete" | "options" | "head" | "patch" | "trace")
}

fn openapi_operation(segs: &[(String, bool)], api: &ApiFile) -> Value {
    let mut params: Vec<Value> = Vec::new();
    for prm in api.params.iter().filter(|p| !p.key.trim().is_empty()) {
        params.push(json!({
            "name": prm.key,
            "in": "path",
            "required": true,
            "description": prm.description,
            "schema": { "type": "string" }
        }));
    }
    for q in api.query.iter().filter(|q| !q.key.trim().is_empty()) {
        params.push(json!({
            "name": q.key,
            "in": "query",
            "description": q.description,
            "schema": { "type": "string" }
        }));
    }
    for h in api.headers.iter().filter(|h| !h.key.trim().is_empty()) {
        params.push(json!({
            "name": h.key,
            "in": "header",
            "description": h.description,
            "schema": { "type": "string" }
        }));
    }
    let mut responses = Map::new();
    // 优先使用「响应」页签条目（名称 + 状态码 + 示例体）；旧数据回退到 Mock 响应
    for r in &api.responses {
        let status = if r.status > 0 {
            r.status.to_string()
        } else {
            "default".to_string()
        };
        let mut desc = r.name.trim().to_string();
        if desc.is_empty() {
            desc = "响应".to_string();
        }
        let mut content = Map::new();
        if !r.body.trim().is_empty() {
            let example = serde_json::from_str::<Value>(&r.body)
                .unwrap_or_else(|_| Value::String(r.body.clone()));
            content.insert(
                r.content_type.trim().to_string(),
                json!({ "example": example }),
            );
        }
        responses.insert(status, json!({ "description": desc, "content": content }));
    }
    if responses.is_empty() {
        responses.insert(
            "200".to_string(),
            json!({ "description": format!("Mock 响应（状态码 {}）", api.mock.status) }),
        );
    }
    let mut op = json!({
        "summary": api.name,
        "description": api.description,
        "parameters": params,
        "responses": responses
    });
    if !segs.is_empty() {
        let tag = segs
            .iter()
            .map(|(n, dep)| if *dep { format!("{n}（已废弃）") } else { n.clone() })
            .collect::<Vec<_>>()
            .join("/");
        op["tags"] = json!([tag]);
    }
    match api.body.mode.as_str() {
        "json" => {
            let example = serde_json::from_str::<Value>(&api.body.raw).unwrap_or_else(|_| Value::String(api.body.raw.clone()));
            op["requestBody"] = json!({ "content": { "application/json": { "example": example } } });
        }
        "raw" => {
            op["requestBody"] = json!({ "content": { "text/plain": { "example": api.body.raw } } });
        }
        "xml" => {
            op["requestBody"] = json!({ "content": { "application/xml": { "example": api.body.raw } } });
        }
        "form" => {
            // 与实际发送一致：含文件字段 → multipart/form-data；否则 application/x-www-form-urlencoded
            let fields: Vec<&KeyValue> = api.body.form.iter().filter(|f| !f.key.trim().is_empty()).collect();
            let has_file = fields.iter().any(|f| f.enabled && f.is_file);
            let mut props = Map::new();
            let mut example = Map::new();
            for f in &fields {
                if f.is_file {
                    props.insert(
                        f.key.clone(),
                        json!({ "type": "string", "format": "binary", "description": f.description }),
                    );
                } else {
                    props.insert(
                        f.key.clone(),
                        json!({ "type": "string", "description": f.description }),
                    );
                    if !f.value.is_empty() {
                        example.insert(f.key.clone(), Value::String(f.value.clone()));
                    }
                }
            }
            let ct = if has_file { "multipart/form-data" } else { "application/x-www-form-urlencoded" };
            let mut media = json!({ "schema": { "type": "object", "properties": Value::Object(props) } });
            if !example.is_empty() {
                media["example"] = Value::Object(example);
            }
            op["requestBody"] = json!({ "content": { (ct): media } });
        }
        _ => {}
    }
    op
}

// ==================== Docsify 文档目录 ====================
