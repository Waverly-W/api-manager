//! IDE 插件同步服务：只监听 127.0.0.1，接收插件推送的 OpenAPI 文档并增量合并进当前工作区。
//!
//! - `GET  /api/status`        → 应用版本、当前工作区（插件据此判断 App 是否在运行）
//! - `POST /api/sync/openapi`  → 请求体为 OpenAPI 文档本身，或 `{ "document": {...}, "folder": "分组名", "markMissing": true }`
//!
//! 安全：本服务会写工作区文件，因此
//! - 只绑定 127.0.0.1；
//! - 带 `Origin` 头的请求一律拒绝（浏览器发出的跨站请求都会带 Origin，IDE 插件不会）；
//! - `Host` 必须是 127.0.0.1 / localhost（防 DNS 重绑定）；
//! - 写操作要求 `Content-Type: application/json`。
use crate::import::{sync_openapi_value, OpenApiSyncOptions};
use crate::{load_settings, WorkspaceState};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State as AxState};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

/// 同步服务默认端口
pub const DEFAULT_SYNC_PORT: u32 = 5051;
/// 同步完成后发给前端的事件
pub const SYNC_EVENT: &str = "workspace-synced";

#[derive(Default)]
pub struct SyncServerState {
    inner: Mutex<SyncServerInner>,
    /// 同一时间只处理一个同步请求（避免两次同步交错写同一批文件）
    lock: tokio::sync::Mutex<()>,
}

#[derive(Default)]
struct SyncServerInner {
    port: Option<u16>,
    error: Option<String>,
    handle: Option<tauri::async_runtime::JoinHandle<()>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncServerStatus {
    pub running: bool,
    pub port: Option<u16>,
    pub error: Option<String>,
}

/// 按设置启动 / 停止 / 换端口重启同步服务（启动时与保存设置后调用）
pub(crate) fn apply_sync_server(app: &AppHandle) {
    let settings = load_settings(app.clone()).unwrap_or_default();
    let want = settings
        .sync_server
        .then(|| u16::try_from(settings.sync_server_port).ok().filter(|p| *p > 0))
        .flatten();
    let state = app.state::<SyncServerState>();
    let mut inner = state.inner.lock().unwrap();
    if inner.handle.is_some() && inner.port == want {
        return;
    }
    if let Some(h) = inner.handle.take() {
        h.abort();
    }
    inner.port = None;
    inner.error = None;
    let Some(port) = want else {
        if settings.sync_server {
            inner.error = Some(format!("端口 {} 无效", settings.sync_server_port));
        }
        return;
    };
    let listener = match std::net::TcpListener::bind(("127.0.0.1", port))
        .and_then(|l| l.set_nonblocking(true).map(|_| l))
    {
        Ok(l) => l,
        Err(e) => {
            inner.error = Some(format!("端口 {port} 绑定失败: {e}"));
            return;
        }
    };
    let router = Router::new()
        .route("/api/status", get(status_handler))
        .route("/api/sync/openapi", post(sync_handler))
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .with_state(app.clone());
    inner.handle = Some(tauri::async_runtime::spawn(async move {
        if let Ok(l) = tokio::net::TcpListener::from_std(listener) {
            let _ = axum::serve(l, router).await;
        }
    }));
    inner.port = Some(port);
}

/// 同步服务状态（设置页展示）
#[tauri::command]
pub(crate) fn sync_server_status(state: tauri::State<'_, SyncServerState>) -> SyncServerStatus {
    let inner = state.inner.lock().unwrap();
    SyncServerStatus {
        running: inner.handle.is_some(),
        port: inner.port,
        error: inner.error.clone(),
    }
}

fn error(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(json!({ "ok": false, "error": msg.into() }))).into_response()
}

/// 拒绝浏览器跨站请求与 DNS 重绑定
fn check_local(headers: &HeaderMap) -> Result<(), Response> {
    if headers.contains_key(header::ORIGIN) {
        return Err(error(StatusCode::FORBIDDEN, "不接受浏览器发起的请求"));
    }
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let name = host.rsplit_once(':').map(|(h, _)| h).unwrap_or(host);
    if !matches!(name, "127.0.0.1" | "localhost" | "[::1]") {
        return Err(error(StatusCode::FORBIDDEN, "只接受本机请求"));
    }
    Ok(())
}

fn current_root(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.state::<WorkspaceState>().root.lock().ok()?.clone()
}

async fn status_handler(AxState(app): AxState<AppHandle>, headers: HeaderMap) -> Response {
    if let Err(r) = check_local(&headers) {
        return r;
    }
    let ws = current_root(&app).map(|p| p.to_string_lossy().to_string());
    Json(json!({
        "ok": true,
        "app": "api-manager",
        "version": env!("CARGO_PKG_VERSION"),
        "workspace": ws,
    }))
    .into_response()
}

async fn sync_handler(AxState(app): AxState<AppHandle>, headers: HeaderMap, body: Bytes) -> Response {
    if let Err(r) = check_local(&headers) {
        return r;
    }
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().to_ascii_lowercase().starts_with("application/json"))
        .unwrap_or(false);
    if !is_json {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "Content-Type 必须是 application/json");
    }
    let text = String::from_utf8_lossy(&body);
    let v: Value = match serde_json::from_str(text.trim_start_matches('\u{FEFF}')) {
        Ok(v) => v,
        Err(e) => return error(StatusCode::BAD_REQUEST, format!("JSON 解析失败: {e}")),
    };
    let (document, opts) = split_payload(v);
    let Some(root) = current_root(&app) else {
        return error(StatusCode::CONFLICT, "API Manager 尚未打开工作区");
    };

    let state = app.state::<SyncServerState>();
    let _guard = state.lock.lock().await;
    let res = tokio::task::spawn_blocking(move || sync_openapi_value(&root, &document, &opts)).await;
    match res {
        Ok(Ok(r)) => {
            let _ = app.emit(SYNC_EVENT, &r);
            let mut out = serde_json::to_value(&r).unwrap_or_default();
            out["ok"] = json!(true);
            Json(out).into_response()
        }
        Ok(Err(e)) => error(StatusCode::BAD_REQUEST, e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, format!("同步失败: {e}")),
    }
}

/// 请求体可以直接是 OpenAPI 文档，也可以是带选项的信封 `{ document, folder, markMissing }`
fn split_payload(v: Value) -> (Value, OpenApiSyncOptions) {
    if v.get("openapi").is_some() || v.get("swagger").is_some() {
        return (v, OpenApiSyncOptions::default());
    }
    let opts = OpenApiSyncOptions {
        folder: v
            .get("folder")
            .and_then(|f| f.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        mark_missing: v.get("markMissing").and_then(|b| b.as_bool()).unwrap_or(false),
    };
    let doc = v.get("document").cloned().unwrap_or(Value::Null);
    (doc, opts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(pairs: &[(header::HeaderName, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(k.clone(), HeaderValue::from_str(v).unwrap());
        }
        h
    }

    #[test]
    fn check_local_rejects_browser_and_rebinding() {
        assert!(check_local(&headers(&[(header::HOST, "127.0.0.1:5051")])).is_ok());
        assert!(check_local(&headers(&[(header::HOST, "localhost:5051")])).is_ok());
        assert!(check_local(&headers(&[
            (header::HOST, "127.0.0.1:5051"),
            (header::ORIGIN, "https://evil.example"),
        ]))
        .is_err());
        assert!(check_local(&headers(&[(header::HOST, "evil.example:5051")])).is_err());
        assert!(check_local(&HeaderMap::new()).is_err());
    }

    #[test]
    fn split_payload_supports_raw_and_envelope() {
        let (d, o) = split_payload(json!({ "openapi": "3.0.0" }));
        assert_eq!(d["openapi"], "3.0.0");
        assert!(o.folder.is_none() && !o.mark_missing);
        let (d, o) = split_payload(json!({ "document": { "swagger": "2.0" }, "folder": " 订单 ", "markMissing": true }));
        assert_eq!(d["swagger"], "2.0");
        assert_eq!(o.folder.as_deref(), Some("订单"));
        assert!(o.mark_missing);
    }
}
