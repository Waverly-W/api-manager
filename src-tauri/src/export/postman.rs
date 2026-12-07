//! 由 export.rs 拆分：Postman Collection v2.1
use super::*;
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

/// 生成 Postman Collection v2.1 JSON
pub fn to_postman(apis: &[(Vec<(String, bool)>, ApiFile)]) -> Value {
    let mut root = PNode {
        name: "API Manager".to_string(),
        apis: Vec::new(),
        children: BTreeMap::new(),
    };
    for (segs, api) in apis {
        let mut cur = &mut root;
        for (s, _dep) in segs {
            cur = cur.children.entry(s.clone()).or_insert_with(|| PNode {
                name: s.clone(),
                apis: Vec::new(),
                children: BTreeMap::new(),
            });
        }
        cur.apis.push(api);
    }
    let mut items = Vec::new();
    for api in &root.apis {
        items.push(api_to_postman(api));
    }
    for (_, c) in &root.children {
        items.push(pnode_to_postman(c));
    }
    json!({
        "info": {
            "name": "API Manager 导出",
            "description": "由 API Manager 导出的 Postman Collection",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": items
    })
}

fn pnode_to_postman(n: &PNode) -> Value {
    let mut item = Vec::new();
    for api in &n.apis {
        item.push(api_to_postman(api));
    }
    for (_, c) in &n.children {
        item.push(pnode_to_postman(c));
    }
    json!({ "name": n.name, "item": item })
}

/// 单个接口 → Postman request item
/// 未启用的 header / query / 表单字段输出为 "disabled": true（而不是丢弃），导入回来仍是未启用状态
fn api_to_postman(api: &ApiFile) -> Value {
    let headers: Vec<Value> = api
        .headers
        .iter()
        .filter(|h| !h.key.trim().is_empty())
        .map(|h| {
            let mut v = json!({ "key": h.key, "value": h.value, "type": "text", "description": h.description });
            if !h.enabled {
                v["disabled"] = Value::Bool(true);
            }
            v
        })
        .collect();
    let query: Vec<Value> = api
        .query
        .iter()
        .filter(|q| !q.key.trim().is_empty())
        .map(|q| {
            let mut v = json!({ "key": q.key, "value": q.value, "description": q.description });
            if !q.enabled {
                v["disabled"] = Value::Bool(true);
            }
            v
        })
        .collect();
    let url_raw = if !api.url.trim().is_empty() {
        api.url.trim().to_string()
    } else {
        api.path.trim().to_string()
    };
    let (host, path) = parse_url(&url_raw);
    let mut url = json!({
        "raw": url_raw,
        "host": host,
        "path": path,
    });
    if !query.is_empty() {
        url["query"] = Value::Array(query);
    }
    let mut request = json!({
        "method": api.method,
        "header": headers,
        "url": url,
    });
    if api.protocol == "graphql" {
        // GraphQL：body.raw 为 {"query": "...", "variables": {...}} → Postman graphql 模式
        if let Ok(v) = serde_json::from_str::<Value>(&api.body.raw) {
            if let Some(q) = v.get("query").and_then(|q| q.as_str()) {
                let vars = match v.get("variables") {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(s)) => s.clone(),
                    Some(other) => serde_json::to_string_pretty(other).unwrap_or_default(),
                };
                request["body"] = json!({ "mode": "graphql", "graphql": { "query": q, "variables": vars } });
                return json!({ "name": api.name, "request": request });
            }
        }
    }
    match api.body.mode.as_str() {
        "json" | "raw" | "xml" => {
            let lang = match api.body.mode.as_str() {
                "json" => "json",
                "xml" => "xml",
                _ => "text",
            };
            request["body"] = json!({ "mode": "raw", "raw": api.body.raw, "options": { "raw": { "language": lang } } });
        }
        "form" => {
            // 与实际发送一致：含文件字段 → formdata（multipart）；否则 urlencoded
            let has_file = api.body.form.iter().any(|f| f.enabled && f.is_file && !f.key.trim().is_empty());
            let fields: Vec<Value> = api
                .body
                .form
                .iter()
                .filter(|f| !f.key.trim().is_empty())
                .map(|f| {
                    let mut v = if f.is_file && has_file {
                        let src = if f.value.trim().is_empty() { Value::Null } else { Value::String(f.value.clone()) };
                        json!({ "key": f.key, "type": "file", "src": src, "description": f.description })
                    } else {
                        json!({ "key": f.key, "value": f.value, "type": "text", "description": f.description })
                    };
                    if !f.enabled {
                        v["disabled"] = Value::Bool(true);
                    }
                    v
                })
                .collect();
            request["body"] = if has_file {
                json!({ "mode": "formdata", "formdata": fields })
            } else {
                json!({ "mode": "urlencoded", "urlencoded": fields })
            };
        }
        _ => {}
    }
    json!({ "name": api.name, "request": request })
}
