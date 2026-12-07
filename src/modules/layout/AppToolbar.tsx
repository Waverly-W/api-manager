import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { AppSettings, EnvStore, MockStatus, UpdateInfo } from "../../types";
import logoUrl from "../../assets/logo.svg";
import { Icon } from "../../components/Icon";

/**
 * 顶栏：工作目录选择器（下拉切换最近目录 / 打开其他目录）/ 环境切换 / Mock 开关 / 刷新。
 * workspace 为 null 时渲染落地页（开始页）的简约顶栏。
 */
interface AppToolbarProps {
  workspace: string | null;
  version: string;
  updateInfo: UpdateInfo | null;
  recent: string[];
  recentLimit: number;
  envs: EnvStore;
  mock: MockStatus;
  settings: AppSettings;
  onPickWorkspace: () => void;
  onOpenRecent: (ws: string) => void;
  onSwitchEnv: (name: string) => void;
  onOpenEnvValue: () => void;
  onOpenEnvModal: () => void;
  onToggleMock: () => void;
  onRefresh: () => void;
  onOpenUpdate: () => void;
  onToast: (msg: string) => void;
}

/** 路径最后一段（目录名），兼容 / 与 \ 两种分隔符 */
function baseName(p: string): string {
  const parts = p.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] || p;
}

export function AppToolbar({
  workspace,
  version,
  updateInfo,
  recent,
  recentLimit,
  envs,
  mock,
  settings,
  onPickWorkspace,
  onOpenRecent,
  onSwitchEnv,
  onOpenEnvValue,
  onOpenEnvModal,
  onToggleMock,
  onRefresh,
  onOpenUpdate,
  onToast,
}: AppToolbarProps) {
  const t = useT();
  const [showRecent, setShowRecent] = useState(false);
  const recentBtnRef = useRef<HTMLDivElement | null>(null);

  // 下拉打开时：点击外部 / 按 Esc 关闭
  useEffect(() => {
    if (!showRecent) return;
    const closeOnOutside = (e: MouseEvent) => {
      if (recentBtnRef.current && !recentBtnRef.current.contains(e.target as Node)) {
        setShowRecent(false);
      }
    };
    const closeOnEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setShowRecent(false);
    };
    document.addEventListener("mousedown", closeOnOutside);
    document.addEventListener("keydown", closeOnEsc);
    return () => {
      document.removeEventListener("mousedown", closeOnOutside);
      document.removeEventListener("keydown", closeOnEsc);
    };
  }, [showRecent]);

  const activeEnv = envs.environments.find((e) => e.name === envs.active);
  // 当前目录始终排第一，其余按最近打开顺序
  const recentList = [workspace, ...recent.filter((p) => p !== workspace)]
    .filter((p): p is string => !!p)
    .slice(0, recentLimit);

  return (
    <div className="toolbar">
      <div className="logo">
        <img className="logo-img" src={logoUrl} alt="API Manager" />
        <span>API Manager</span>
        {updateInfo?.hasUpdate && (
          <button className="logo-update-badge" title={t("update.badgeTip")} onClick={onOpenUpdate}>
            {t("update.badge")}
          </button>
        )}
      </div>
      {!workspace ? (
        <>
          <div className="toolbar-spacer" />
          <span className="toolbar-tagline">
            {t("start.tagline")} · v{version}
          </span>
        </>
      ) : (
        <>
          <div className="workspace-picker" ref={recentBtnRef}>
            <button
              className={`workspace-chip ${showRecent ? "active" : ""}`}
              title={workspace}
              aria-haspopup="menu"
              aria-expanded={showRecent}
              onClick={() => setShowRecent((s) => !s)}
            >
              <Icon name="folder" />
              <span className="workspace-chip-path">{workspace}</span>
              <Icon name="chevronDown" className="workspace-chip-caret" />
            </button>
            {showRecent && (
              <div className="recent-dropdown" role="menu">
                <div className="recent-dropdown-title">{t("toolbar.recentTitle")}</div>
                {recentList.length === 0 ? (
                  <div className="recent-dropdown-empty">{t("toolbar.recentEmpty")}</div>
                ) : (
                  recentList.map((p) => {
                    const current = p === workspace;
                    return (
                      <button
                        key={p}
                        role="menuitem"
                        className={`recent-dropdown-item ${current ? "current" : ""}`}
                        title={p}
                        onClick={() => {
                          setShowRecent(false);
                          if (!current) onOpenRecent(p);
                        }}
                      >
                        <Icon name={current ? "check" : "folder"} />
                        <span className="recent-item-text">
                          <span className="recent-item-name">{baseName(p)}</span>
                          <span className="recent-item-path">{p}</span>
                        </span>
                      </button>
                    );
                  })
                )}
                <div className="recent-dropdown-sep" />
                <button
                  role="menuitem"
                  className="recent-dropdown-item recent-dropdown-open"
                  onClick={() => {
                    setShowRecent(false);
                    onPickWorkspace();
                  }}
                >
                  <Icon name="folderOpen" />
                  <span>{t("toolbar.openOther")}</span>
                </button>
              </div>
            )}
          </div>
          <div className="toolbar-spacer" />
          <div className="env-box">
            <span className="toolbar-label">{t("toolbar.env")}</span>
            <select
              className="env-select"
              value={envs.active || ""}
              onChange={(e) => onSwitchEnv(e.target.value)}
              title={t("toolbar.envTip")}
            >
              <option value="">{t("toolbar.noEnv")}</option>
              {envs.environments.map((e) => (
                <option key={e.name} value={e.name}>
                  {e.name}
                </option>
              ))}
            </select>
            <button
              className="btn small icon-only"
              disabled={!activeEnv}
              title={activeEnv ? t("toolbar.envManageTip", { name: activeEnv.name }) : t("toolbar.envPickTip")}
              aria-label={activeEnv ? t("toolbar.envManageTip", { name: activeEnv.name }) : t("toolbar.envPickTip")}
              onClick={onOpenEnvValue}
            >
              <Icon name="list" />
            </button>
            <button
              className="btn small icon-only"
              title={t("toolbar.envsTip")}
              aria-label={t("toolbar.envsTip")}
              onClick={onOpenEnvModal}
            >
              <Icon name="earth" />
            </button>
          </div>
          {settings.enableMock && (
            <div className="mock-box">
              <span className="toolbar-label">{t("toolbar.mockLabel", { port: settings.mockPort })}</span>
              <button
                className={`switch ${mock.running ? "on" : ""}`}
                onClick={onToggleMock}
                title={t("toolbar.mockToggleTip", { port: settings.mockPort })}
                aria-label={t("toolbar.mockToggleTip", { port: settings.mockPort })}
              />
              <span className="mock-status">
                {mock.running ? t("toolbar.mockRunning", { count: mock.routeCount }) : t("toolbar.mockStopped")}
              </span>
              {mock.running && mock.url && (
                <button
                  className="btn small icon-only mock-copy-btn"
                  onClick={() => {
                    // 默认复制 /mock-list 接口地址（列出所有 mock 路由）
                    void navigator.clipboard
                      .writeText(`${mock.url}/mock-list`)
                      .then(() => onToast(t("toolbar.mockAddrCopied")))
                      .catch(() => onToast(t("toolbar.mockAddrCopyFailed")));
                  }}
                  title={t("toolbar.mockAddrTip", { url: mock.url })}
                  aria-label={t("toolbar.mockAddrTip", { url: mock.url })}
                >
                  <Icon name="copy" />
                </button>
              )}
            </div>
          )}
          <button
            className="btn icon-only"
            onClick={onRefresh}
            title={t("toolbar.refresh")}
            aria-label={t("toolbar.refresh")}
          >
            <Icon name="refresh" />
          </button>
        </>
      )}
    </div>
  );
}
