//! OpenAPI 增量同步（IDE 插件推送 / 重复导入同一份文档）：
//! 与 `import_openapi_file` 每次新建分组不同，这里把文档合并进同一个分组：
//! - 匹配：先按 `x-source`（代码位置，如 `com.foo.UserController#getUser`），再按「方法 + 路径」
//! - 覆盖：名称 / 方法 / 路径 / 参数 / 请求体结构 / 入参文档等可由代码推导的字段
//! - 保留：Mock、示例、前置脚本、响应页签、参数里用户填过的值、额外 Header、文件位置与排序
//! - 内容有变化时先保存旧内容为一个版本，再写入
//! - `mark_missing` 为 true 时，分组内来自代码（有 source）但本次未出现的接口标记为废弃（不删除文件）
use super::openapi::{
    build_openapi_objects, has_object_schemas, openapi_base_url, openapi_op_to_api, read_object_groups,
    resolve_ref, servers_url, OpenApiObjectResult,
};
use crate::objects::{list_objects_impl, save_objects_impl, ObjectGroup};
use crate::{
    is_real_dir, read_api_file, read_info_file, sanitize_filename, save_api_version_at, unique_path,
    write_pretty, ApiFile, BodyData, InfoJson, KeyValue, ENV_FILE, INFO_FILE,
};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// 同步选项
#[derive(Clone, Debug, Default)]
pub struct OpenApiSyncOptions {
    /// 目标分组目录名（工作区根下一级）；为空时取文档 info.title
    pub folder: Option<String>,
    /// 是否把分组内来自代码、但本次文档中不存在的接口标记为废弃（仅整模块同步时开启）
    pub mark_missing: bool,
}

/// 同步结果
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenApiSyncResult {
    /// 目标分组绝对路径
    pub folder: String,
    pub created: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub deprecated: usize,
    pub failed: usize,
    pub objects: usize,
    /// 本次写入过的接口文件（绝对路径），前端据此刷新当前打开的接口
    pub changed_paths: Vec<String>,
}

/// 工作区内已有的接口
struct Existing {
    path: PathBuf,
    api: ApiFile,
}

/// 把 OpenAPI / Swagger 文档增量合并进工作区 root 下的分组
pub(crate) fn sync_openapi_value(
    root: &Path,
    json: &Value,
    opts: &OpenApiSyncOptions,
) -> Result<OpenApiSyncResult, String> {
    let version = json
        .get("openapi")
        .or_else(|| json.get("swagger"))
        .and_then(|v| v.as_str())
        .ok_or("不是有效的 OpenAPI / Swagger 文档（缺少 openapi 或 swagger 字段）")?
        .to_string();
    let title = json
        .pointer("/info/title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let dir_name = opts
        .folder
        .as_deref()
        .map(sanitize_filename)
        .filter(|s| !s.is_empty())
        .or_else(|| Some(sanitize_filename(&title)).filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "OpenAPI 同步".to_string());
    let folder = root.join(&dir_name);
    if folder.exists() && !is_real_dir(&folder) {
        return Err(format!("「{dir_name}」已存在且不是目录"));
    }
    let paths = json
        .get("paths")
        .and_then(|v| v.as_object())
        .filter(|m| !m.is_empty())
        .ok_or("OpenAPI 文档中没有可同步的接口（未找到 paths）")?;

    if !folder.exists() {
        fs::create_dir_all(&folder).map_err(|e| format!("创建分组失败: {e}"))?;
        let display = opts
            .folder
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| if title.is_empty() { dir_name.clone() } else { title.clone() });
        write_pretty(
            &folder.join(INFO_FILE),
            &InfoJson {
                name: Some(display),
                description: format!("由 OpenAPI {version} 同步"),
                ..Default::default()
            },
        )?;
        crate::info_append_child(root, &dir_name, true);
    }

    let mut existing = Vec::new();
    collect_apis(&folder, &mut existing);
    let mut by_source: HashMap<String, usize> = HashMap::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (i, e) in existing.iter().enumerate() {
        if e.api.protocol != "http" {
            continue;
        }
        if !e.api.source.is_empty() {
            by_source.entry(e.api.source.clone()).or_insert(i);
        }
        by_key.entry(match_key(&e.api.method, &e.api.path)).or_insert(i);
    }

    // 文档级对象定义 → 对象管理（结构相同的对象复用，不会重复创建）
    let obj_store = if has_object_schemas(json) {
        Some(list_objects_impl(root)?)
    } else {
        None
    };
    let obj_result = match &obj_store {
        Some(store) => build_openapi_objects(store, json, &dir_name),
        None => OpenApiObjectResult::default(),
    };

    let base_url = openapi_base_url(json);
    let mut result = OpenApiSyncResult {
        folder: folder.to_string_lossy().to_string(),
        ..Default::default()
    };
    let mut used: HashSet<usize> = HashSet::new();
    // 本次文档里出现的全部 x-source：已有接口的 source 不在其中时（如方法改名），允许按「方法 + 路径」接管它
    let incoming_sources: HashSet<String> = paths
        .values()
        .map(|item| resolve_ref(item, json))
        .filter_map(|item| item.as_object())
        .flat_map(|m| m.values())
        .filter_map(|op| op.get("x-source").and_then(|v| v.as_str()))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let mut tag_dirs: HashMap<String, PathBuf> = HashMap::new();
    let mut entries: Vec<(&String, &Value)> = paths.iter().collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    for (path_str, path_item) in entries {
        let path_item = resolve_ref(path_item, json);
        let shared_params = path_item
            .get("parameters")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let item_base = servers_url(path_item).unwrap_or_else(|| base_url.clone());
        for method in ["get", "post", "put", "delete", "patch", "options", "head", "trace"] {
            let Some(op) = path_item.get(method).filter(|v| v.is_object()) else {
                continue;
            };
            let op_base = servers_url(op).unwrap_or_else(|| item_base.clone());
            let Ok(mut api) = openapi_op_to_api(
                method,
                path_str,
                op,
                &shared_params,
                &op_base,
                json,
                &obj_result.name_by_schema,
            ) else {
                result.failed += 1;
                continue;
            };
            api.source = op
                .get("x-source")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            api.deprecated = op.get("deprecated").and_then(|v| v.as_bool()).unwrap_or(false);

            let matched = find_match(&api, &existing, &by_source, &by_key, &used, &incoming_sources);
            match matched {
                Some(i) => {
                    used.insert(i);
                    let old = &existing[i];
                    let merged = merge_api(&old.api, api);
                    if same_content(&old.api, &merged) {
                        result.unchanged += 1;
                        continue;
                    }
                    // 覆盖前保存旧内容为一个版本，便于对比 / 回滚
                    save_api_version_at(root, old.api.clone())?;
                    write_pretty(&old.path, &merged)?;
                    result.updated += 1;
                    result.changed_paths.push(old.path.to_string_lossy().to_string());
                }
                None => {
                    let tag = op
                        .get("tags")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let target = sync_tag_dir(&folder, &tag, &mut tag_dirs)?;
                    let base = sanitize_filename(&api.name);
                    let base = if base.is_empty() {
                        sanitize_filename(&format!("{} {}", method.to_uppercase(), path_str))
                    } else {
                        base
                    };
                    let target_path = unique_path(&target, &base, ".json");
                    write_pretty(&target_path, &api)?;
                    if let Some(name) = target_path.file_name() {
                        crate::info_append_child(&target, &name.to_string_lossy(), false);
                    }
                    result.created += 1;
                    result.changed_paths.push(target_path.to_string_lossy().to_string());
                }
            }
        }
    }

    if opts.mark_missing {
        for (i, e) in existing.iter().enumerate() {
            if used.contains(&i) || e.api.source.is_empty() || e.api.deprecated || e.api.protocol != "http" {
                continue;
            }
            let mut api = e.api.clone();
            api.deprecated = true;
            write_pretty(&e.path, &api)?;
            result.deprecated += 1;
            result.changed_paths.push(e.path.to_string_lossy().to_string());
        }
    }

    // 接口写入完成后再写对象
    if let Some(mut store) = obj_store {
        result.objects = obj_result.count;
        if !obj_result.objects.is_empty() {
            let mut groups = read_object_groups(root);
            if !groups.iter().any(|g| g.id == dir_name) {
                groups.push(ObjectGroup {
                    id: dir_name.clone(),
                    name: dir_name.clone(),
                    deprecated: false,
                    order: None,
                });
            }
            store.groups = groups;
            store.objects.extend(obj_result.objects);
            save_objects_impl(root, &store)?;
        }
    }
    Ok(result)
}

/// 递归收集目录下的接口文件（跳过隐藏项、__info.json / __envs.json、无法解析的文件）
fn collect_apis(dir: &Path, out: &mut Vec<Existing>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if is_real_dir(&path) {
            collect_apis(&path, out);
        } else if name.ends_with(".json") && name != INFO_FILE && name != ENV_FILE {
            if let Ok(api) = read_api_file(&path.to_string_lossy()) {
                out.push(Existing { path, api });
            }
        }
    }
}

/// 匹配键：大写方法 + 路径（路径参数名统一为 {}，去掉结尾 /）
fn match_key(method: &str, path: &str) -> String {
    let norm: Vec<String> = path
        .trim()
        .trim_end_matches('/')
        .split('/')
        .map(|seg| {
            if seg.starts_with(':') {
                return "{}".to_string();
            }
            // 段内的 {name} 统一成 {}（兼容 /files/{id}.json 这类写法）
            let mut out = String::with_capacity(seg.len());
            let mut in_brace = false;
            for c in seg.chars() {
                match c {
                    '{' => {
                        in_brace = true;
                        out.push_str("{}");
                    }
                    '}' => in_brace = false,
                    _ if in_brace => {}
                    _ => out.push(c),
                }
            }
            out
        })
        .collect();
    format!("{} {}", method.trim().to_uppercase(), norm.join("/"))
}

/// 查找已有接口：有 source 时先按 source 匹配；否则（或未命中）按方法 + 路径匹配。
/// 方法 + 路径命中的接口若属于本次文档里另一个仍存在的 source，则不抢占（那个 source 会自己匹配它）；
/// 若它的 source 已不在本次文档中（如方法改名），视为同一接口并更新 source
fn find_match(
    api: &ApiFile,
    existing: &[Existing],
    by_source: &HashMap<String, usize>,
    by_key: &HashMap<String, usize>,
    used: &HashSet<usize>,
    incoming_sources: &HashSet<String>,
) -> Option<usize> {
    if !api.source.is_empty() {
        if let Some(&i) = by_source.get(&api.source) {
            if !used.contains(&i) {
                return Some(i);
            }
        }
    }
    let &i = by_key.get(&match_key(&api.method, &api.path))?;
    if used.contains(&i) {
        return None;
    }
    let old_source = &existing[i].api.source;
    if !old_source.is_empty()
        && !api.source.is_empty()
        && *old_source != api.source
        && incoming_sources.contains(old_source)
    {
        return None;
    }
    Some(i)
}

/// 合并：代码可推导的字段取新值，用户在 App 中维护的内容保留
fn merge_api(old: &ApiFile, new: ApiFile) -> ApiFile {
    let mut m = old.clone();
    if !new.name.trim().is_empty() {
        m.name = new.name;
    }
    m.url = rebase_url(&old.url, &old.path, &new.path, &new.url);
    m.method = new.method;
    m.path = new.path;
    if !new.description.trim().is_empty() {
        m.description = new.description;
    }
    m.params = merge_kv(&old.params, &new.params, false);
    m.query = merge_kv(&old.query, &new.query, false);
    // Header 常有用户手动补的鉴权头（Authorization / Cookie 等），代码里没有的保留
    m.headers = merge_kv(&old.headers, &new.headers, true);
    m.body = merge_body(&old.body, new.body);
    if !new.doc_params.is_empty() {
        m.doc_params = new.doc_params;
    }
    m.deprecated = new.deprecated;
    if !new.source.is_empty() {
        m.source = new.source;
    }
    m.protocol = "http".into();
    m
}

/// 路径变化时只替换 URL 末尾的路径部分，保留用户改过的前缀（如 {{baseUrl}}）
fn rebase_url(old_url: &str, old_path: &str, new_path: &str, new_url: &str) -> String {
    if old_url.trim().is_empty() {
        return new_url.to_string();
    }
    if !old_path.is_empty() {
        if let Some(prefix) = old_url.strip_suffix(old_path) {
            return format!("{prefix}{new_path}");
        }
    }
    if old_path == new_path {
        old_url.to_string()
    } else {
        new_url.to_string()
    }
}

/// 参数合并：参数集合以代码为准；同名参数保留用户填过的值与启用状态，说明优先取代码里的
fn merge_kv(old: &[KeyValue], new: &[KeyValue], keep_extra: bool) -> Vec<KeyValue> {
    let mut out: Vec<KeyValue> = new
        .iter()
        .map(|n| match old.iter().find(|o| o.key == n.key) {
            Some(o) => KeyValue {
                key: n.key.clone(),
                value: if o.value.is_empty() { n.value.clone() } else { o.value.clone() },
                enabled: o.enabled,
                description: if n.description.is_empty() {
                    o.description.clone()
                } else {
                    n.description.clone()
                },
                is_file: n.is_file,
            },
            None => n.clone(),
        })
        .collect();
    if keep_extra {
        for o in old {
            if !new.iter().any(|n| n.key == o.key) {
                out.push(o.clone());
            }
        }
    }
    out
}

/// 请求体合并：类型变化时取新的；JSON 结构（字段集合）没变时保留用户填写的示例值
fn merge_body(old: &BodyData, new: BodyData) -> BodyData {
    if old.mode != new.mode {
        return new;
    }
    let mut m = new;
    match m.mode.as_str() {
        "form" | "urlencoded" => m.form = merge_kv(&old.form, &m.form, false),
        "binary" => m.binary_path = old.binary_path.clone(),
        _ => {
            let old_v = serde_json::from_str::<Value>(&old.raw).ok();
            let new_v = serde_json::from_str::<Value>(&m.raw).ok();
            match (old_v, new_v) {
                (Some(o), Some(n)) if same_shape(&o, &n) => m.raw = old.raw.clone(),
                (_, None) if m.raw.trim().is_empty() => m.raw = old.raw.clone(),
                _ => {}
            }
        }
    }
    m
}

/// JSON 结构是否一致：对象键集合相同且各字段结构一致；数组比较首元素；null 与任意值兼容；
/// 标量只比较「是否同为标量」（示例值的类型可能被用户改写，如 0 → "0"）
fn same_shape(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, _) | (_, Value::Null) => true,
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).map(|w| same_shape(v, w)).unwrap_or(false))
        }
        (Value::Array(x), Value::Array(y)) => match (x.first(), y.first()) {
            (Some(p), Some(q)) => same_shape(p, q),
            _ => true,
        },
        (Value::Object(_), _) | (_, Value::Object(_)) | (Value::Array(_), _) | (_, Value::Array(_)) => false,
        _ => true,
    }
}

fn same_content(a: &ApiFile, b: &ApiFile) -> bool {
    match (serde_json::to_value(a), serde_json::to_value(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// 按 tag 取（或创建）分组目录：与导入不同，已存在的同名分组直接复用，不会生成「xxx (2)」
fn sync_tag_dir(folder: &Path, tag: &str, cache: &mut HashMap<String, PathBuf>) -> Result<PathBuf, String> {
    let segs: Vec<&str> = tag.split('/').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    let mut parent = folder.to_path_buf();
    for i in 0..segs.len() {
        let key = segs[..=i].join("/");
        if let Some(d) = cache.get(&key) {
            parent = d.clone();
            continue;
        }
        let raw = segs[i];
        let (display, deprecated) = match raw.strip_suffix("（已废弃）") {
            Some(n) if !n.trim().is_empty() => (n.trim().to_string(), true),
            _ => (raw.to_string(), false),
        };
        let d = match find_child_dir(&parent, &display) {
            Some(d) => d,
            None => {
                let base = sanitize_filename(&display);
                let base = if base.is_empty() { "未分组".to_string() } else { base };
                let d = unique_path(&parent, &base, "");
                fs::create_dir_all(&d).map_err(|e| format!("创建分组失败: {e}"))?;
                write_pretty(
                    &d.join(INFO_FILE),
                    &InfoJson {
                        name: Some(display),
                        deprecated: if deprecated { Some(true) } else { None },
                        ..Default::default()
                    },
                )?;
                if let Some(n) = d.file_name() {
                    crate::info_append_child(&parent, &n.to_string_lossy(), true);
                }
                d
            }
        };
        cache.insert(key, d.clone());
        parent = d;
    }
    Ok(parent)
}

/// 在 parent 下找显示名（__info.json name）或目录名等于 display 的子分组
fn find_child_dir(parent: &Path, display: &str) -> Option<PathBuf> {
    let direct = parent.join(sanitize_filename(display));
    if is_real_dir(&direct) {
        return Some(direct);
    }
    fs::read_dir(parent).ok()?.flatten().map(|e| e.path()).find(|p| {
        is_real_dir(p)
            && !p.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(true)
            && read_info_file(p).name.as_deref() == Some(display)
    })
}

#[cfg(test)]
#[path = "openapi_sync_test.rs"]
mod tests;
