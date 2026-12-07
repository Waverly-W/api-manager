import { useEffect, useRef } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";

/**
 * 窗口隐藏到托盘一段时间后，Rust 侧会销毁 WebView 以释放内存：
 * - 销毁前发送 `app://flush-before-destroy`（payload 为代际 token），这里保存未保存的改动后调用 `flush_done` 确认；
 * - 窗口重建后前端挂载时调用 `take_pending_tray_events`，标记前端就绪并取回重建期间暂存的托盘事件（如打开环境变量编辑器）。
 */
/**
 * 是否还有 flush 无法自动保存的编辑：打开着的弹窗（环境变量、设置等草稿在组件内部），
 * 或对象管理有未保存的草稿（保存按钮可用）。有则让 Rust 本轮放弃销毁窗口，避免丢失输入。
 */
function hasUnflushableEdits(): boolean {
  return (
    document.querySelector(".modal-mask") !== null ||
    document.querySelector(".objects-save-btn:not(:disabled)") !== null
  );
}

export function useHideFlush(opts: {
  /** 保存当前未保存的改动（App 中的 handleAutoSave） */
  flush: () => Promise<void>;
  /** 托盘「环境」菜单：打开环境变量编辑器 */
  onOpenEnvEditor: () => void;
}) {
  const optsRef = useRef(opts);
  optsRef.current = opts;

  useEffect(() => {
    let disposed = false;
    let off: (() => void) | undefined;
    listen<number>("app://flush-before-destroy", async (e) => {
      try {
        await optsRef.current.flush();
      } catch {
        /* 保存失败也要确认，避免 Rust 侧空等 */
      }
      invoke("flush_done", { token: e.payload, keep: hasUnflushableEdits() }).catch(() => {});
    })
      .then((u) => {
        if (disposed) u();
        else off = u;
      })
      .catch(() => {});

    // 取回暂存事件：不受 disposed 影响（StrictMode 下首轮 effect 会被立即清理，但组件实例不变，回调仍有效）
    invoke<string[]>("take_pending_tray_events")
      .then((events) => {
        for (const name of events ?? []) {
          if (name === "open-env-editor") optsRef.current.onOpenEnvEditor();
        }
      })
      .catch(() => {});

    return () => {
      disposed = true;
      off?.();
    };
  }, []);
}
