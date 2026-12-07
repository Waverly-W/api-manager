import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getAppVersion, getRecentWorkspaces, mockStatus } from "../commands";
import { MockStatus, UpdateInfo, WorkspaceSyncResult } from "../types";
import { setLang } from "../i18n";
import { normalizeLang } from "./useSettings";

/**
 * 订阅 Tauri 事件，返回取消函数。
 * listen 是异步的：若组件在 listen 返回前已卸载（如 StrictMode 双调用），返回后立即注销，避免重复监听。
 */
function subscribe<T = unknown>(name: string, cb: (payload: T) => void): () => void {
  let disposed = false;
  let off: (() => void) | undefined;
  listen<T>(name, (e) => cb(e.payload))
    .then((u) => {
      if (disposed) u();
      else off = u;
    })
    .catch(() => {});
  return () => {
    disposed = true;
    off?.();
  };
}

/**
 * 应用启动：版本号、最近打开目录、托盘事件监听、Mock 状态、主题跟随。
 */
export function useBootstrap(opts: {
  displayMode: string; // 来自设置（dark / light / system）
  onLanguageChanged: (lang: "zh" | "zh-tw" | "en") => void;
  onDisplayModeChanged: (mode: string) => void;
  onUpdateAvailable: (info: UpdateInfo) => void;
  onOpenEnvEditor: () => void;
  onMockChanged: (s: MockStatus) => void;
  /** IDE 插件同步写入了工作区（刷新接口树 / 当前接口 / 对象） */
  onWorkspaceSynced: (r: WorkspaceSyncResult) => void;
}) {
  const optsRef = useRef(opts);
  optsRef.current = opts;
  const [version, setVersion] = useState("");
  const [recent, setRecent] = useState<string[]>([]);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [showUpdateModal, setShowUpdateModal] = useState(false);

  // 应用显示模式（深色 / 浅色 / 跟随系统）
  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const mode =
        opts.displayMode === "system"
          ? mq.matches
            ? "dark"
            : "light"
          : opts.displayMode;
      document.documentElement.setAttribute("data-theme", mode);
    };
    apply();
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [opts.displayMode]);

  useEffect(() => {
    (async () => {
      try {
        const v = await getAppVersion();
        setVersion(v);
      } catch {
        /* noop */
      }
      getRecentWorkspaces()
        .then(setRecent)
        .catch(() => {});
      mockStatus().then(opts.onMockChanged).catch(() => {});
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // 窗口标题带上版本号
  useEffect(() => {
    if (!version) return;
    const title = `API Manager v${version}`;
    document.title = title;
    getCurrentWindow().setTitle(title).catch(() => {});
  }, [version]);

  // 托盘事件：监听只注册一次，回调统一通过 optsRef 取最新的 opts，避免闭包拿到首帧的旧状态
  useEffect(() => {
    const offs = [
      // 托盘菜单切换语言后，前端同步刷新文案与设置状态
      subscribe<unknown>("language-changed", (payload) => {
        const lang = normalizeLang(payload);
        setLang(lang);
        optsRef.current.onLanguageChanged(lang);
      }),
      // 托盘菜单切换显示模式后，前端同步设置并刷新主题
      subscribe<unknown>("display-mode-changed", (payload) => {
        optsRef.current.onDisplayModeChanged(String(payload));
      }),
      // 托盘检查更新发现新版本后，弹出更新提醒弹窗
      subscribe<UpdateInfo>("update-available", (info) => {
        setUpdateInfo(info);
        optsRef.current.onUpdateAvailable(info);
      }),
      // 托盘菜单点击「环境变量」-> 打开环境变量编辑器
      subscribe("open-env-editor", () => optsRef.current.onOpenEnvEditor()),
      // 托盘 Mock 服务启动/停止后，主页面联动刷新状态并提示
      subscribe("mock-status-changed", () => {
        mockStatus()
          .then((s) => optsRef.current.onMockChanged(s))
          .catch(() => {});
      }),
      // IDE 插件推送的 OpenAPI 已合并进工作区
      subscribe<WorkspaceSyncResult>("workspace-synced", (r) => optsRef.current.onWorkspaceSynced(r)),
    ];
    return () => offs.forEach((off) => off());
  }, []);

  return { version, recent, setRecent, updateInfo, showUpdateModal, setShowUpdateModal };
}
