import { ReactNode, useEffect } from "react";
import { Icon, IconName } from "../../components/Icon";

interface ModalProps {
  title: ReactNode;
  /** 标题前的图标（替代原先拼在标题字符串里的 emoji） */
  icon?: IconName;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  className?: string;
  maskClassName?: string;
  /** 禁止右键（输入框/文本域保留原生菜单以便粘贴） */
  noContextMenu?: boolean;
}

export function Modal({ title, icon, onClose, children, footer, className, maskClassName, noContextMenu }: ModalProps) {
  // 按 ESC 关闭弹窗（快捷键录制中不关闭，交给录制逻辑取消）
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      const target = e.target as HTMLElement | null;
      if (target?.closest?.("[data-shortcut-recording]")) return;
      e.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  return (
    <div
      className={`modal-mask${maskClassName ? " " + maskClassName : ""}`}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
      onContextMenu={
        noContextMenu
          ? (e) => {
              const target = e.target as HTMLElement;
              if (target.tagName === "INPUT" || target.tagName === "TEXTAREA") return;
              e.preventDefault();
            }
          : undefined
      }
    >
      <div className={`modal${className ? " " + className : ""}`} role="dialog" aria-modal="true">
        <div className="modal-head">
          <span className="modal-title">
            {icon && <Icon name={icon} />}
            {title}
          </span>
          <button className="modal-close" onClick={onClose} aria-label="Close">
            <Icon name="close" />
          </button>
        </div>
        <div className="modal-body">{children}</div>
        {footer && <div className="modal-foot">{footer}</div>}
      </div>
    </div>
  );
}
