//! 请求测试（HTTP 发送），含文件上传/二进制/表单等。

use crate::{HttpRequestData, HttpResult};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tauri::AppHandle;


fn decode_body(bytes: &[u8], headers: &[(String, String)]) -> String {
    let charset = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
        // charset 可能不是第一个参数（如 text/html; foo=bar; charset=gbk），参数名大小写不敏感
        .and_then(|(_, v)| {
            v.split(';').skip(1).find_map(|p| {
                let (k, val) = p.split_once('=')?;
                k.trim().eq_ignore_ascii_case("charset").then(|| val.to_string())
            })
        })
        .map(|s| s.trim().trim_matches('"').to_lowercase());
    match charset.as_deref() {
        Some("gbk") | Some("gb2312") | Some("gb18030") | Some("cp936") | Some("gbk-2312") => {
            let (cow, _, _) = encoding_rs::GBK.decode(bytes);
            cow.to_string()
        }
        Some("big5") => {
            let (cow, _, _) = encoding_rs::BIG5.decode(bytes);
            cow.to_string()
        }
        Some("latin1") | Some("iso-8859-1") | Some("windows-1252") => {
            let (cow, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
            cow.to_string()
        }
        Some("utf-8") | Some("utf8") | None => String::from_utf8_lossy(bytes).to_string(),
        Some(other) => {
            let (cow, _, _) = encoding_rs::Encoding::for_label(other.as_bytes())
                .map(|enc| enc.decode(bytes))
                .unwrap_or_else(|| encoding_rs::UTF_8.decode(bytes));
            cow.to_string()
        }
    }
}

#[tauri::command(async)]
pub(crate) fn pick_file(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app.dialog().file().blocking_pick_file();
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub(crate) async fn send_request(app: AppHandle, req: HttpRequestData) -> Result<HttpResult, String> {
    send_request_with(req, crate::verify_ssl_enabled(&app)).await
}

/// 进程内复用的 HTTP Client（校验证书 / 不校验证书各一个），共享连接池与 TLS 会话。
/// 超时按请求通过 `RequestBuilder::timeout` 设置，不放在 Client 上。
static CLIENT_VERIFY: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static CLIENT_INSECURE: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

fn http_client(verify_ssl: bool) -> Result<reqwest::Client, String> {
    let cell = if verify_ssl { &CLIENT_VERIFY } else { &CLIENT_INSECURE };
    cell.get_or_init(|| {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::limited(10))
            .danger_accept_invalid_certs(!verify_ssl)
            .build()
            .map_err(|e| format!("创建客户端失败: {e}"))
    })
    .clone()
}

/// 发送 HTTP 请求。verify_ssl=false 时接受无效 / 自签名证书（由设置「校验 HTTPS 证书」控制，默认开启）
pub(crate) async fn send_request_with(req: HttpRequestData, verify_ssl: bool) -> Result<HttpResult, String> {
    let client = http_client(verify_ssl)?;

    let method =
        reqwest::Method::from_bytes(req.method.as_bytes()).map_err(|e| format!("非法请求方法: {e}"))?;
    let mut rb = client
        .request(method, &req.url)
        .timeout(Duration::from_millis(req.timeout_ms.max(1000)));

    for h in req.headers.iter().filter(|h| h.enabled && !h.key.trim().is_empty()) {
        // 先校验请求头：非法名称 / 值在 reqwest 里会归为 builder 错误，被误报成「URL 格式不正确」
        let name = reqwest::header::HeaderName::from_bytes(h.key.trim().as_bytes())
            .map_err(|_| format!("非法的请求头名称: {}", h.key.trim()))?;
        let value = reqwest::header::HeaderValue::from_str(h.value.trim())
            .map_err(|_| format!("请求头 {} 的值包含非法字符（如换行或控制字符）", h.key.trim()))?;
        rb = rb.header(name, value);
    }
    // 表单（含文件字段）：multipart/form-data；否则按原始 body 发送
    if let Some(form) = &req.form {
        if !form.is_empty() {
            let mut mp = reqwest::multipart::Form::new();
            for f in form.iter().filter(|f| f.enabled && !f.key.trim().is_empty()) {
                if f.is_file {
                    let path = f.value.trim();
                    if path.is_empty() {
                        return Err(format!("表单文件字段 [{}] 未选择文件", f.key.trim()));
                    }
                    let bytes = tokio::fs::read(path)
                        .await
                        .map_err(|e| format!("读取文件失败 [{}]: {e}", path))?;
                    let fname = std::path::Path::new(path)
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "file".to_string());
                    mp = mp.part(
                        f.key.trim().to_string(),
                        reqwest::multipart::Part::bytes(bytes).file_name(fname),
                    );
                } else {
                    mp = mp.text(f.key.trim().to_string(), f.value.clone());
                }
            }
            rb = rb.multipart(mp);
        }
    } else if let Some(path) = &req.body_file {
        // 二进制模式：读取本地文件字节作为请求体
        if !path.trim().is_empty() {
            let bytes = tokio::fs::read(path.trim())
                .await
                .map_err(|e| format!("读取文件失败 [{path}]: {e}"))?;
            let has_ct = req
                .headers
                .iter()
                .any(|h| h.enabled && h.key.eq_ignore_ascii_case("content-type"));
            if !has_ct {
                rb = rb.header("Content-Type", "application/octet-stream");
            }
            rb = rb.body(bytes);
        }
    } else if let Some(body) = &req.body {
        if !body.is_empty() {
            let has_ct = req
                .headers
                .iter()
                .any(|h| h.enabled && h.key.eq_ignore_ascii_case("content-type"));
            if !has_ct {
                rb = rb.header("Content-Type", "application/json; charset=utf-8");
            }
            rb = rb.body(body.clone());
        }
    }

    let start = Instant::now();
    match rb.send().await {
        Ok(resp) => {
            let status = resp.status();
            let headers: Vec<(String, String)> = resp
                .headers()
                .iter()
                .map(|(k, v)| {
                    (
                        k.as_str().to_string(),
                        // 非 ASCII 的响应头值（如 UTF-8 文件名）按 UTF-8 宽松解码，而不是置空
                        String::from_utf8_lossy(v.as_bytes()).to_string(),
                    )
                })
                .collect();
            let bytes = match resp.bytes().await {
                Ok(b) => b,
                Err(e) => {
                    // 读取响应体失败（连接中断 / 超时 / 解压失败）不能当成成功的空响应
                    return Ok(HttpResult {
                        ok: false,
                        status: status.as_u16(),
                        status_text: status.canonical_reason().unwrap_or("").to_string(),
                        headers,
                        body: String::new(),
                        time_ms: start.elapsed().as_millis() as u64,
                        size: 0,
                        url: req.url.clone(),
                        error: Some(format!("读取响应体失败: {e}")),
                    });
                }
            };
            let time_ms = start.elapsed().as_millis() as u64;
            let text = decode_body(&bytes, &headers);
            Ok(HttpResult {
                ok: true,
                status: status.as_u16(),
                status_text: status
                    .canonical_reason()
                    .unwrap_or("")
                    .to_string(),
                headers,
                body: text,
                time_ms,
                size: bytes.len(),
                url: req.url.clone(),
                error: None,
            })
        }
        Err(e) => {
            let time_ms = start.elapsed().as_millis() as u64;
            // 完整错误链（reqwest 顶层信息不含证书错误细节）
            let mut chain = e.to_string();
            let mut src = std::error::Error::source(&e);
            while let Some(s) = src {
                chain.push_str(": ");
                chain.push_str(&s.to_string());
                src = s.source();
            }
            let cert_err = verify_ssl && chain.to_ascii_lowercase().contains("certificate");
            let err = if e.is_timeout() {
                "请求超时".to_string()
            } else if cert_err {
                format!("HTTPS 证书校验失败: {chain}（如为自签名证书，可在「设置」中关闭「校验 HTTPS 证书」）")
            } else if e.is_connect() {
                format!("连接失败: {chain}")
            } else if e.is_builder() {
                // URL 无法解析为合法地址（缺少 http(s):// 前缀，或包含未替换的 {{变量}}）
                format!("URL 格式不正确: {}（请检查是否缺少 http:// 前缀或存在未替换的 {{变量}}）", req.url)
            } else {
                e.to_string()
            };
            Ok(HttpResult {
                ok: false,
                status: 0,
                status_text: String::new(),
                headers: vec![],
                body: String::new(),
                time_ms,
                size: 0,
                url: req.url.clone(),
                error: Some(err),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_body_finds_charset_anywhere() {
        // "中" 的 GBK 编码
        let gbk = [0xD6u8, 0xD0];
        let h = |v: &str| vec![("Content-Type".to_string(), v.to_string())];
        assert_eq!(decode_body(&gbk, &h("text/html; foo=bar; charset=gbk")), "中");
        assert_eq!(decode_body(&gbk, &h("text/html;CHARSET=\"GBK\"")), "中");
        assert_eq!(decode_body("中".as_bytes(), &h("application/json")), "中");
    }
}
