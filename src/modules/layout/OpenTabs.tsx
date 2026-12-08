import { ReactNode, memo, useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { TreeNode } from "../../types";
import { Icon } from "../../components/Icon";
import { NodeTypeIcon } from "./NodeTypeIcon";
import { shortMethod } from "../../utils/tree";

/**
 * 编辑区顶部的多标签页（Apifox 风格）：Method 前置 + 接口名，未保存显示圆点，
 * 悬停显示关闭按钮；中键关闭；右键「关闭 / 关闭其他 / 关闭右侧 / 关闭全部」；拖动排序。
 */
interface Props {
  nodes: TreeNode[];
  activePath: string | null;
  /** 当前接口有未保存改动（只有活动标签可能未保存：切换标签会先自动保存） */
  dirty: boolean;
  onSelect: (node: TreeNode) => void;
  onClose: (paths: string[]) => void;
  onMove: (from: string, to: string) => void;
  onNewApi: () => void;
  /** 行最右侧的附加内容（环境切换 / 刷新）；有它时即使没有标签也显示整行 */
  extra?: ReactNode;
}

export const OpenTabs = memo(function OpenTabs({ nodes, activePath, dirty, onSelect, onClose, onMove, onNewApi, extra }: Props) {
  const t = useT();
  const stripRef = useRef<HTMLDivElement | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number; path: string } | null>(null);
  const [dragPath, setDragPath] = useState<string | null>(null);
  const [overPath, setOverPath] = useState<string | null>(null);

  // 活动标签滚动到可见区域
  useEffect(() => {
    if (!activePath || !stripRef.current) return;
    const el = stripRef.current.querySelector<HTMLElement>(".open-tab.active");
    el?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [activePath, nodes.length]);

  // 右键菜单：点击任意处 / Esc / 滚动关闭
  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("click", close);
    window.addEventListener("scroll", close, true);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("keydown", onKey);
    };
  }, [menu]);

  if (nodes.length === 0 && !extra) return null;

  const paths = nodes.map((n) => n.path);
  const menuIndex = menu ? paths.indexOf(menu.path) : -1;

  return (
    <div className="open-tabs">
      <div
        className="open-tabs-strip"
        ref={stripRef}
        role="tablist"
        onWheel={(e) => {
          // 竖向滚轮转为横向滚动
          if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) e.currentTarget.scrollLeft += e.deltaY;
        }}
      >
        {nodes.map((node) => {
          const active = node.path === activePath;
          const isHttp = !node.protocol || node.protocol === "http";
          const unsaved = active && dirty;
          return (
            <div
              key={node.path}
              role="tab"
              aria-selected={active}
              className={`open-tab${active ? " active" : ""}${unsaved ? " unsaved" : ""}${dragPath === node.path ? " dragging" : ""}${overPath === node.path && dragPath && dragPath !== node.path ? " drag-over" : ""}`}
              title={node.endpoint ? `${node.name}\n${node.endpoint}` : node.name}
              draggable
              onClick={() => {
                if (!active) onSelect(node);
              }}
              onAuxClick={(e) => {
                // 中键关闭
                if (e.button === 1) {
                  e.preventDefault();
                  onClose([node.path]);
                }
              }}
              onContextMenu={(e) => {
                e.preventDefault();
                e.stopPropagation();
                setMenu({
                  x: Math.min(e.clientX, window.innerWidth - 180),
                  y: Math.min(e.clientY, window.innerHeight - 160),
                  path: node.path,
                });
              }}
              onDragStart={(e) => {
                e.dataTransfer.effectAllowed = "move";
                e.dataTransfer.setData("text/x-open-tab", node.path);
                setDragPath(node.path);
              }}
              onDragEnd={() => {
                setDragPath(null);
                setOverPath(null);
              }}
              onDragOver={(e) => {
                if (!dragPath) return;
                e.preventDefault();
                if (overPath !== node.path) setOverPath(node.path);
              }}
              onDrop={(e) => {
                e.preventDefault();
                if (dragPath && dragPath !== node.path) onMove(dragPath, node.path);
                setDragPath(null);
                setOverPath(null);
              }}
            >
              {isHttp ? (
                <span className={`open-tab-method method-${(node.method || "get").toLowerCase()}`}>
                  {shortMethod(node.method)}
                </span>
              ) : (
                <span className="open-tab-icon">
                  <NodeTypeIcon protocol={node.protocol} mqType={node.mqType} />
                </span>
              )}
              <span className={`open-tab-name${node.deprecated ? " deprecated" : ""}`}>{node.name}</span>
              <span className="open-tab-end">
                {unsaved && <span className="open-tab-dot" title={t("tabs.unsaved")} />}
                <button
                  className="open-tab-close"
                  title={t("tabs.close")}
                  aria-label={t("tabs.close")}
                  onClick={(e) => {
                    e.stopPropagation();
                    onClose([node.path]);
                  }}
                >
                  <Icon name="closeSmall" />
                </button>
              </span>
            </div>
          );
        })}
      </div>
      <button className="open-tabs-add" title={t("sidebar.newApi")} aria-label={t("sidebar.newApi")} onClick={onNewApi}>
        <Icon name="plus" />
      </button>
      {extra && <div className="open-tabs-extra">{extra}</div>}

      {menu && (
        <div className="node-ctx-menu" style={{ left: menu.x, top: menu.y }}>
          <button onClick={() => onClose([menu.path])}>
            <Icon name="close" />
            {t("tabs.close")}
          </button>
          <button disabled={paths.length < 2} onClick={() => onClose(paths.filter((p) => p !== menu.path))}>
            {t("tabs.closeOthers")}
          </button>
          <button
            disabled={menuIndex < 0 || menuIndex >= paths.length - 1}
            onClick={() => onClose(paths.slice(menuIndex + 1))}
          >
            {t("tabs.closeRight")}
          </button>
          <div className="node-ctx-sep" />
          <button onClick={() => onClose(paths)}>{t("tabs.closeAll")}</button>
        </div>
      )}
    </div>
  );
});
