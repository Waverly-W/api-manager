import { useState } from "react";
import { Modal } from "../layout/Modal";
import { CopyBtn } from "../api/common/CopyBtn";
import { useT } from "../../i18n";
import { Icon } from "../../components/Icon";

interface Props {
  name: string;
  html: string;
  md: string;
  onSave: (format: "md" | "html") => Promise<void>;
  onClose: () => void;
}

/** 查看接口 Markdown 格式：HTML 预览 + 保存为 .md / .html 文件 */
export function MarkdownModal({ name, html, md, onSave, onClose }: Props) {
  const t = useT();
  const [busy, setBusy] = useState<"md" | "html" | null>(null);
  const [tab, setTab] = useState<"preview" | "source">("preview");

  const save = async (fmt: "md" | "html") => {
    if (busy) return;
    setBusy(fmt);
    try {
      await onSave(fmt);
    } finally {
      setBusy(null);
    }
  };

  return (
    <Modal
      title={`${t("markdown.title")} · ${name}`}
      icon="notes"
      onClose={onClose}
      className="md-modal"
      footer={
        <>
          <button className="btn" onClick={() => setTab(tab === "preview" ? "source" : "preview")}>
            {tab === "preview" ? t("markdown.viewSource") : t("markdown.preview")}
          </button>
          <CopyBtn text={md} title={t("markdown.copySource")} />
          <button className="btn" disabled={!!busy} onClick={() => void save("md")}>
            <Icon name={busy === "md" ? "loading" : "save"} spin={busy === "md"} />
            {busy === "md" ? t("markdown.saving") : t("markdown.saveMd")}
          </button>
          <button className="btn primary" disabled={!!busy} onClick={() => void save("html")}>
            <Icon name={busy === "html" ? "loading" : "save"} spin={busy === "html"} />
            {busy === "html" ? t("markdown.saving") : t("markdown.saveHtml")}
          </button>
        </>
      }
    >
      {tab === "preview" ? (
        <div className="md-preview" dangerouslySetInnerHTML={{ __html: html }} />
      ) : (
        <pre className="md-source">{md}</pre>
      )}
    </Modal>
  );
}
