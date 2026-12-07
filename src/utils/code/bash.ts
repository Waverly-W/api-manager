/** Bash / cURL / Wget / HTTPie 代码生成 */

import { lineCmt, Req, shQuote as q, WsReq } from "./shared";

/** curl -F 的文件路径：含 ; , " \ 时用双引号包裹（curl 支持 \" \\ 转义），避免被当作 ;type= 等参数分隔 */
function curlFilePath(p: string): string {
  return /[;,"\\]/.test(p) ? `"${p.replace(/[\\"]/g, "\\$&")}"` : p;
}

export function genCurl(r: Req): string {
  const parts = [`curl -X ${r.method} ${q(r.url)}`];
  for (const h of r.headers) parts.push(`-H ${q(`${h.key}: ${h.value}`)}`);
  if (r.files.length) {
    // multipart：文本字段用 --form-string（值以 @ / < 开头也按字面量发送，不会读取本地文件），
    // 文件字段用 -F key=@路径
    for (const t of r.formText) parts.push(`--form-string ${q(`${t.key}=${t.value}`)}`);
    for (const f of r.files) parts.push(`-F ${q(`${f.key}=@${curlFilePath(f.path)}`)}`);
  } else if (r.body) {
    parts.push(`--data-raw ${q(r.body)}`);
  }
  return parts.map((p, i) => (i < parts.length - 1 ? p + " \\" : p)).join("\n");
}

export function genBashWget(r: Req): string {
  const parts = [`wget --method=${r.method} ${q(r.url)}`];
  for (const h of r.headers) parts.push(`--header=${q(`${h.key}: ${h.value}`)}`);
  if (r.body) parts.push(`--body-data=${q(r.body)}`);
  parts.push("-O -");
  const lines = parts.map((p, i) => (i < parts.length - 1 ? p + " \\" : p));
  if (r.files.length) {
    lines.unshift("# 注意：wget 不支持 multipart/form-data 文件上传");
  }
  return lines.join("\n");
}

/** HTTPie 请求项的 key：分隔符相关字符（\ : = @ ;）前加反斜杠，避免被误判为其他类型的请求项 */
const httpieKey = (s: string) => s.replace(/[\\:=@;]/g, "\\$&");
/** HTTPie `key=value` 的 value：转义反斜杠，开头的 @ 转义（否则 `key=@x` 会被当作读取文件内容） */
const httpieVal = (s: string) => s.replace(/\\/g, "\\\\").replace(/^@/, "\\@");

export function genBashHttpie(r: Req): string {
  const parts = [`http ${r.method} ${q(r.url)}`];
  for (const h of r.headers) parts.push(q(`${h.key}: ${h.value}`));
  if (r.files.length) {
    for (const t of r.formText) parts.push(q(`${httpieKey(t.key)}=${httpieVal(t.value)}`));
    for (const f of r.files) parts.push(q(`${httpieKey(f.key)}@${f.path}`));
  } else if (r.body) {
    parts.push(`--raw=${q(r.body)}`);
  }
  return parts.map((p, i) => (i < parts.length - 1 ? p + " \\" : p)).join("\n");
}

export function genWsBash(r: WsReq): string {
  const out: string[] = [];
  out.push("# 需要安装 websocat: https://github.com/vi/websocat");
  for (const h of r.headers) out.push(`# 请求头：${lineCmt(`${h.key}: ${h.value}`)}`);
  // 消息与 URL 都用 POSIX 单引号字面量，$(...) / 反引号 / $VAR 不会被 shell 展开
  out.push(`printf '%s' ${q(r.message)} | websocat ${q(r.url)}`);
  return out.join("\n");
}
