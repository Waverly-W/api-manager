import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { Icon } from "../../components/Icon";

/**
 * 项目切换（侧栏「接口管理」右侧）：只显示当前项目名，点开下拉切换最近项目 / 打开其他目录。
 */
interface Props {
  workspace: string;
  /** 项目显示名（工作区配置里的名称），为空时取目录名 */
  name?: string;
  recent: string[];
  recentLimit: number;
  onPickWorkspace: () => void;
  onOpenRecent: (ws: string) => void;
}

/** 路径最后一段（目录名），兼容 / 与 \ 两种分隔符 */
export function baseName(p: string): string {
  const parts = p.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] || p;
}

export function WorkspaceSwitcher({ workspace, name, recent, recentLimit, onPickWorkspace, onOpenRecent }: Props) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const boxRef = useRef<HTMLDivElement | null>(null);

  // 下拉打开时：点击外部 / 按 Esc 关闭
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (boxRef.current && !boxRef.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  // 当前项目始终排第一，其余按最近打开顺序
  const list = [workspace, ...recent.filter((p) => p !== workspace)].slice(0, recentLimit);

  return (
    <div className="ws-switcher" ref={boxRef}>
      <button
        className={`ws-switcher-btn${open ? " active" : ""}`}
        title={workspace}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((s) => !s)}
      >
        <span className="ws-switcher-name">{name || baseName(workspace)}</span>
        <Icon name="chevronDown" className="ws-switcher-caret" />
      </button>
      {open && (
        <div className="recent-dropdown" role="menu">
          <div className="recent-dropdown-title">{t("toolbar.recentTitle")}</div>
          {list.map((p) => {
            const current = p === workspace;
            return (
              <button
                key={p}
                role="menuitem"
                className={`recent-dropdown-item ${current ? "current" : ""}`}
                title={p}
                onClick={() => {
                  setOpen(false);
                  if (!current) onOpenRecent(p);
                }}
              >
                <Icon name={current ? "check" : "folder"} />
                <span className="recent-item-text">
                  <span className="recent-item-name">{baseName(p)}</span>
                </span>
              </button>
            );
          })}
          <div className="recent-dropdown-sep" />
          <button
            role="menuitem"
            className="recent-dropdown-item recent-dropdown-open"
            onClick={() => {
              setOpen(false);
              onPickWorkspace();
            }}
          >
            <Icon name="folderOpen" />
            <span>{t("toolbar.openOther")}</span>
          </button>
        </div>
      )}
    </div>
  );
}
