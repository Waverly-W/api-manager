import { useEffect, useMemo, useState } from "react";
import { HttpResult } from "../../../types";
import { useT } from "../../../i18n";
import { Icon } from "../../../components/Icon";
import { prettyHtml, prettyXml } from "../../../utils/format";
import { prepareJsonDisplay } from "../../../utils/jsonFormat";

interface Props {
  result: HttpResult | null;
  sending: boolean;
  /** 点击「保存为示例」并确认名称后回调（App 负责写入 .examples 目录） */
  onSaveExample?: (name: string) => void;
  /** WebSocket 响应无 HTTP 状态码：为 true 时不展示状态码 */
  hideStatus?: boolean;
}

type View = "auto" | "raw" | "html" | "xml" | "json" | "text";
const VIEWS: { value: View; label: string }[] = [
  { value: "raw", label: "RAW" },
  { value: "html", label: "HTML" },
  { value: "xml", label: "XML" },
  { value: "json", label: "JSON" },
  { value: "text", label: "TEXT" },
  { value: "auto", label: "" },
];

/** 分段按钮的展示顺序：自动排最前（VIEWS 保持原顺序，别处可能依赖） */
const VIEW_ORDER = [...VIEWS.filter((v) => v.value === "auto"), ...VIEWS.filter((v) => v.value !== "auto")].map(
  (v) => (v.value === "text" ? { ...v, label: "Text" } : v.value === "raw" ? { ...v, label: "Raw" } : v),
);

export function statusClass(status: number) {
  if (status >= 200 && status < 300) return "status-2xx";
  if (status >= 300 && status < 400) return "status-3xx";
  if (status >= 400 && status < 500) return "status-4xx";
  if (status >= 500) return "status-5xx";
  return "";
}

function escapeHtml(s: string) {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

/** 对 HTML / XML 做简单语法高亮，返回 HTML 片段 */
export function highlightMarkup(text: string): string {
  const esc = escapeHtml(text);
  return esc.replace(
    /(&lt;!--[\s\S]*?--&gt;)|(&lt;\/?\??[\w:.-]+)|(\/?&gt;)|([\w:.-]+=)("[^"]*"|'[^']*')/g,
    (m, comment: string | undefined, tag: string | undefined, tagEnd: string | undefined, attr: string | undefined, val: string | undefined) => {
      if (comment) return `<span class="xml-comment">${comment}</span>`;
      if (tag) return `<span class="xml-tag">${tag}</span>`;
      if (tagEnd) return `<span class="xml-tag">${tagEnd}</span>`;
      if (attr) return `<span class="xml-attr">${attr}</span><span class="xml-value">${val}</span>`;
      return m;
    }
  );
}

/** 根据 Content-Type 与内容自动判断实际视图 */
function detectView(body: string, contentType: string | undefined): View {
  const ct = (contentType || "").toLowerCase();
  if (ct.includes("json") || ct.includes("javascript")) return "json";
  if (ct.includes("html")) return "html";
  if (ct.includes("xml")) return "xml";
  const t = body.trim();
  if (!t) return "text";
  if (t.startsWith("{") || t.startsWith("[")) return "json";
  if (t.startsWith("<")) return /<!doctype|<html|<head|<body/i.test(t) ? "html" : "xml";
  return "text";
}

async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    try {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand("copy");
      document.body.removeChild(ta);
      return ok;
    } catch {
      return false;
    }
  }
}

export function Response({ result, sending, onSaveExample, hideStatus }: Props) {
  const t = useT();
  const [tab, setTab] = useState<"body" | "headers">("body");
  const [view, setView] = useState<View>("auto");
  const [copied, setCopied] = useState(false);
  const [saveOpen, setSaveOpen] = useState(false);
  const [saveName, setSaveName] = useState("");

  const contentType = useMemo(
    () => result?.headers.find(([k]) => k.toLowerCase() === "content-type")?.[1],
    [result]
  );

  // 新响应到达时回到自动选择
  useEffect(() => {
    setView("auto");
  }, [result]);

  const actualView: View = useMemo(() => {
    if (!result) return "text";
    return view === "auto" ? detectView(result.body, contentType) : view;
  }, [result, view, contentType]);

  // JSON 视图：逐字符格式化（保留数字 / 字符串原文）+ 单遍高亮；超大响应按阈值跳过高亮 / 格式化
  const jsonDisplay = useMemo(
    () => (result && actualView === "json" ? prepareJsonDisplay(result.body) : null),
    [result, actualView]
  );

  // 实际视图下用于展示的文本：html / xml / json 先做格式化（缩进排版），格式化失败时回退原文
  const formattedText = useMemo(() => {
    if (!result) return null;
    const raw = result.body;
    switch (actualView) {
      case "json":
        return jsonDisplay ? jsonDisplay.text : raw;
      case "html":
        try {
          return prettyHtml(raw);
        } catch {
          return raw;
        }
      case "xml":
        try {
          return prettyXml(raw);
        } catch {
          return raw;
        }
      default:
        return raw;
    }
  }, [result, actualView, jsonDisplay]);

  const bodyEl = useMemo(() => {
    if (!result || formattedText === null) return null;
    switch (actualView) {
      case "raw":
      case "text":
        return <div className="json-view raw-view">{formattedText}</div>;
      case "html":
      case "xml":
        return (
          <div
            className="json-view"
            dangerouslySetInnerHTML={{ __html: highlightMarkup(formattedText) }}
          />
        );
      case "json":
        // 无高亮 HTML（非法 JSON 或超过高亮阈值）时按纯文本节点渲染
        if (!jsonDisplay || jsonDisplay.html === null)
          return <div className="json-view">{formattedText}</div>;
        return (
          <div className="json-view" dangerouslySetInnerHTML={{ __html: jsonDisplay.html }} />
        );
      default:
        return null;
    }
  }, [result, actualView, formattedText, jsonDisplay]);

  const handleCopy = async () => {
    if (!result) return;
    const text = formattedText ?? result.body;
    const ok = await copyText(text);
    if (ok) {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    }
  };

  if (sending && !result) {
    return (
      <div className="response">
        <div className="response-body">
          <div className="response-empty">
            <span className="big">
              <Icon name="loading" spin />
            </span>
            <span>{t("resp.sending")}</span>
          </div>
        </div>
      </div>
    );
  }

  if (!result) {
    return (
      <div className="response">
        <div className="response-head response-head-empty">
          {t("resp.response")}
        </div>
        <div className="response-body">
          <div className="response-empty">
            <span className="big">
              <Icon name="send" />
            </span>
            <span>{t("resp.hint")}</span>
          </div>
        </div>
      </div>
    );
  }

  const kb = (result.size / 1024).toFixed(2);

  return (
    <div className="response">
      <div className="response-head">
        {!result.error && (
          <div className="resp-tabs">
            <div className={`resp-tab ${tab === "body" ? "active" : ""}`} onClick={() => setTab("body")}>
              Body
            </div>
            <div className={`resp-tab ${tab === "headers" ? "active" : ""}`} onClick={() => setTab("headers")}>
              Header<span className="count">{result.headers.length}</span>
            </div>
          </div>
        )}
        <div className="resp-head-right">
        {hideStatus ? (
          <>
            <span className="status-badge status-2xx">{t("resp.wsConnected")}</span>
            <span className="resp-meta">
              <span>
                <span className="label">{t("resp.time")} </span>
                <b>{result.timeMs} ms</b>
              </span>
              <span>
                <span className="label">{t("resp.size")} </span>
                <b>{kb} KB</b>
              </span>
            </span>
          </>
        ) : result.ok ? (
          <>
            <span className={`status-badge ${statusClass(result.status)}`}>
              {result.status} {result.statusText}
            </span>
            <span className="resp-meta">
              <span>
                <span className="label">{t("resp.time")} </span>
                <b>{result.timeMs} ms</b>
              </span>
              <span>
                <span className="label">{t("resp.size")} </span>
                <b>{kb} KB</b>
              </span>
            </span>
          </>
        ) : (
          <span className="status-badge status-5xx">{t("resp.failed")}</span>
        )}
        {onSaveExample && (
          <div className="resp-save-example">
            {saveOpen ? (
              <>
                <input
                  className="resp-save-input"
                  autoFocus
                  placeholder={t("resp.exampleName")}
                  value={saveName}
                  onChange={(e) => setSaveName(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && saveName.trim()) {
                      onSaveExample(saveName.trim());
                      setSaveOpen(false);
                      setSaveName("");
                    }
                    if (e.key === "Escape") {
                      setSaveOpen(false);
                      setSaveName("");
                    }
                  }}
                />
                <button
                  type="button"
                  className="btn small primary"
                  disabled={!saveName.trim()}
                  onClick={() => {
                    if (saveName.trim()) {
                      onSaveExample(saveName.trim());
                      setSaveOpen(false);
                      setSaveName("");
                    }
                  }}
                >
                  {t("common.save")}
                </button>
                <button type="button" className="btn small" onClick={() => setSaveOpen(false)}>
                  {t("common.cancel")}
                </button>
              </>
            ) : (
              <button type="button" className="btn small" onClick={() => setSaveOpen(true)}>
                <Icon name="save" /> {t("resp.saveExample")}
              </button>
            )}
          </div>
        )}
        </div>
      </div>
      <div className="response-body">
        {result.error ? (
          <div className="error-banner">{result.error}</div>
        ) : (
          <>
            {tab === "body" && (
              <>
                {result.body !== "" && (
                  <div className="view-bar">
                    <div className="view-seg" role="tablist" title={t("resp.viewFormat")}>
                      {VIEW_ORDER.map((v) => (
                        <button
                          key={v.value}
                          type="button"
                          role="tab"
                          aria-selected={view === v.value}
                          className={`view-seg-btn${view === v.value ? " active" : ""}`}
                          onClick={() => setView(v.value)}
                        >
                          {v.value === "auto" ? t("resp.auto") : v.label}
                        </button>
                      ))}
                    </div>
                    <button
                      type="button"
                      className={`view-copy ${copied ? "ok" : ""}`}
                      onClick={() => void handleCopy()}
                      title={t("resp.copyResult")}
                    >
                      <Icon name={copied ? "check" : "copy"} />
                      {copied ? t("resp.copied") : t("common.copy")}
                    </button>
                    {contentType && (
                      <span className="view-ct" title={t("resp.contentType")}>
                        {contentType.split(";")[0]}
                      </span>
                    )}
                  </div>
                )}
                {result.body ? (
                  bodyEl
                ) : (
                  <div className="response-empty">
                    <span>{t("resp.emptyBody")}</span>
                  </div>
                )}
              </>
            )}
            {tab === "headers" && (
              <table className="resp-headers-table">
                <tbody>
                  {result.headers.map(([k, v], i) => (
                    <tr key={i}>
                      <td>{k}</td>
                      <td>{v}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </>
        )}
      </div>
    </div>
  );
}
