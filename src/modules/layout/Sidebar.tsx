import { ReactNode, Suspense, lazy, memo, useCallback, useDeferredValue, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { AppSettings, TreeNode, mqKindLabel } from "../../types";
import { HistoryDay, HistorySummary, setFolderCollapsed } from "../../commands";
import { ObjectImportResult, ObjectStore, ObjectUsageItem } from "../../types";
import { FormatIcon } from "./FormatSelect";
import { useT } from "../../i18n";
import { FavoritesList } from "../favorite/FavoritesList";
import { NodeTypeIcon } from "./NodeTypeIcon";
import { Icon } from "../../components/Icon";
import { useEvent } from "../../hooks/useEvent";
import { shortMethod, within } from "../../utils/tree";
import { hideHoverTip, showHoverTip } from "../../utils/hoverTip";

// 对象管理 / 生成记录 / 请求历史只在切换到对应视图时才需要，按需加载以减小首屏主包
const ObjectsTree = lazy(() => import("../object/ObjectsTree"));
const GenLogsList = lazy(() => import("../gen-records/GenLogsList").then((m) => ({ default: m.GenLogsList })));
const HistoryList = lazy(() => import("../history/HistoryList").then((m) => ({ default: m.HistoryList })));
import { GenLogItem } from "../../commands";

export type AppView = "api" | "history" | "objects" | "genlogs" | "favorites";

interface Props {
  width?: number;
  tree: TreeNode | null;
  /** 工作目录树加载中（显示加载动画） */
  loading?: boolean;
  selectedPath: string | null;
  view: AppView;
  onSwitchView: (v: AppView) => void;
  onSelect: (node: TreeNode) => void;
  onNewApi: (parent: string) => void;
  onNewFolder: (parent: string) => void;
  onRename: (node: TreeNode) => void;
  onCopy: (node: TreeNode) => void;
  onDelete: (node: TreeNode) => void;
  onToggleDeprecated: (node: TreeNode) => void;
  onEditInfo: (node: TreeNode) => void;
  onVersions: (node: TreeNode) => void;
  onStats?: (node: TreeNode) => void;
  onViewMarkdown?: (node: TreeNode) => void;
  onViewApiDoc?: (node: TreeNode) => void;
  onOpenSettings?: () => void;
  /** 收藏的接口节点（按收藏顺序，展示在收藏视图，支持拖动排序） */
  favorites: TreeNode[];
  /** 收藏列表拖动排序：回传新顺序的 uuid 列表 */
  onReorderFavorites: (uuids: string[]) => void;
  /** 收藏 / 取消收藏接口 */
  onToggleFavorite: (node: TreeNode) => void;
  /** 打开数据生成记录管理 */
  onOpenGenLogs?: () => void;
  onImportPostman?: () => void;
  onImportCurl?: () => void;
  onImportOpenApi?: () => void;
  onImportMarkdown?: () => void;
  onImportApifox?: () => void;
  onImportApipost?: () => void;
  onImportRaml?: () => void;
  onImportWadl?: () => void;
  onImportHar?: () => void;
  onImportYapi?: () => void;
  onImportEolink?: () => void;
  onImportInsomnia?: () => void;
  onImportJmeter?: () => void;
  onImportApiDoc?: () => void;
  /** 扩展格式导入（apidog/bruno/apizza/nei/doclever/io-docs/easydoc/docway/hoppscotch/metersphere） */
  onImportExtra?: (format: string) => void;
  /** 当前设置（导入菜单按 importTypes 开关过滤格式） */
  settings?: AppSettings;
  /** 快捷键「导入」请求信号（每次 +1，打开导入下拉菜单） */
  importMenuReq?: number;
  onExport?: () => void;
  onExportNode?: (node: TreeNode) => void;
  /** 工作目录版本控制类型（.git / .svn），为空时不显示同步/提交按钮 */
  vcs?: "git" | "svn" | null;
  /** 「接口管理」标题右侧（项目切换） */
  titleExtra?: ReactNode;
  onVcsSync?: () => void;
  onVcsCommitPush?: () => void;
  onMove: (srcPath: string, dstDir: string) => Promise<string | null>;
  /** 拖动排序：把父分组下同级子项的有序路径列表写入 __info.json */
  onReorder: (parent: string, paths: string[]) => Promise<void>;
  enableVersion: boolean;
  // 请求历史列表数据（由 App 通过 useHistory 提供）
  historyRecords: HistorySummary[];
  historyDays: HistoryDay[];
  historyLoading: boolean;
  historyHasMore: boolean;
  historySelected: string | null;
  historyTotal: number;
  onHistorySelect: (id: string) => void;
  onHistoryLoadMore: () => void;
  onHistoryReload: () => void;
  onHistoryClear: () => void;
  // Diff 比对
  historyDiffMode: boolean;
  /** 数据生成记录（视图模式，与请求历史一致） */
  genLogsRecords: GenLogItem[];
  genLogsLoading: boolean;
  genLogsSelected: string | null;
  onGenLogsSelect: (id: string) => void;
  onGenLogsReload: () => void;
  historyDiffIds: string[];
  historyDiffError: string;
  onHistoryToggleDiffMode: (on: boolean) => void;
  onHistoryToggleDiffSelect: (r: HistorySummary) => void;
  onHistoryStartDiff: () => void;
  // 对象管理树
  objectsStore: ObjectStore;
  objectsUsage: ObjectUsageItem[];
  onObjectsSave: (store: ObjectStore) => Promise<ObjectStore>;
  objectsSelectedUuid: string | null;
  onObjectsSelect: (uuid: string | null) => void;
  /** 右侧空状态请求信号（每次 +1） */
  objectsNewReq: number;
  objectsImportReq: number;
  onObjectsImport: (name: string, group: string, json: string) => Promise<ObjectImportResult>;
  onObjectsImportDdl: (group: string, ddl: string) => Promise<ObjectImportResult>;
  onObjectsToast: (msg: string) => void;
}

interface CtxMenu {
  x: number;
  y: number;
  node: TreeNode;
}

function methodClass(method?: string) {
  return `method-${(method || "get").toLowerCase()}`;
}

// 取父目录（Windows 路径兼容）
function parentDir(p: string): string {
  const i = Math.max(p.lastIndexOf("/"), p.lastIndexOf("\\"));
  return i > 0 ? p.slice(0, i) : "";
}

// 拖拽落点有效性：非自身、非自身子目录、非原地
// dstIsFolder：落点是目录时，src 已在该目录（原地）视为无效；落点是接口时允许同级排序
function validDrop(dragSrc: string, dst: string, dstIsFolder: boolean): boolean {
  if (!dst || dst === dragSrc) return false;
  if (dst.startsWith(dragSrc + "/") || dst.startsWith(dragSrc + "\\")) return false; // 子目录
  if (dstIsFolder && parentDir(dragSrc) === dst) return false; // 已在目标目录（原地）
  return true;
}
// 废弃状态筛选：all=全部 / active=未废弃 / deprecated=已废弃
type DepFilter = "all" | "active" | "deprecated";

/** 递归收集树中全部分组的 path → 默认展开状态（openMap 无记录时按节点 collapsed 判断） */
function folderOpenDefaults(
  node: TreeNode | null,
  out: Record<string, boolean> = {},
): Record<string, boolean> {
  for (const c of node?.children ?? []) {
    if (c.kind !== "folder") continue;
    out[c.path] = c.collapsed !== true;
    folderOpenDefaults(c, out);
  }
  return out;
}

/** 节点类型标签：实时 / TCP / UDP 接口没有 Method，直接用协议名展示 */
function protoLabel(node: TreeNode): string {
  if (node.protocol === "websocket") return "WebSocket";
  if (node.protocol === "socketio") return "Socket.IO";
  if (node.protocol === "udp") return "UDP";
  if (node.protocol === "tcp") return "TCP";
  if (node.protocol === "mq") return `MQ · ${mqKindLabel(node.mqType)}`;
  return node.method || "";
}

/** 没有 Method 的协议：选中任何 Method 过滤时均不匹配 */
const NO_METHOD_PROTOCOLS = new Set(["websocket", "socketio", "tcp", "udp", "mq"]);

/** 单个节点的过滤结果 */
interface NodeFilterInfo {
  /** 自身命中关键词 + 协议 + Method（分组只看关键词） */
  match: boolean;
  /** 任意层级后代接口命中关键词 / 协议 / Method（仅查询过滤生效时计算） */
  childrenMatch: boolean;
  /** 任意层级后代命中废弃筛选（废弃分组视同其下内容均废弃；仅废弃筛选生效时计算） */
  depChildrenMatch: boolean;
  /** 最终是否渲染 */
  visible: boolean;
}

interface TreeFilterResult {
  /** path → 过滤结果 */
  info: Map<string, NodeFilterInfo>;
  /** 需要自动展开的分组 path（命中项所在的可见分组） */
  expand: string[];
}

/**
 * 一次后序遍历算出整棵树的过滤结果（O(N)），替代每个分组各自递归子树（O(N·深度)）。
 * 无任何过滤条件时返回 null（全部可见、无需展开）。
 */
function computeTreeFilter(
  tree: TreeNode | null,
  filter: string,
  protocolFilters: string[],
  methodFilters: string[],
  depFilter: DepFilter,
): TreeFilterResult | null {
  const filtering = !!filter || protocolFilters.length > 0 || methodFilters.length > 0;
  const depActive = depFilter !== "all";
  if (!tree || (!filtering && !depActive)) return null;
  const info = new Map<string, NodeFilterInfo>();
  const expand: string[] = [];
  const kwHit = (n: TreeNode) =>
    !filter ||
    n.name.toLowerCase().includes(filter) ||
    (n.endpoint || "").toLowerCase().includes(filter);
  const depHit = (ed: boolean) => depFilter === "all" || (depFilter === "deprecated" ? ed : !ed);

  /** 返回 [子树内是否有接口命中查询, 子树内（含自身）是否命中废弃筛选] */
  const walk = (n: TreeNode, inheritedDep: boolean): [boolean, boolean] => {
    const ed = n.deprecated === true || inheritedDep;
    const depSelf = depHit(ed);
    if (n.kind !== "folder") {
      const proto = n.protocol || "http";
      const protocolOk = protocolFilters.length === 0 || protocolFilters.includes(proto);
      const methodOk =
        methodFilters.length === 0 ||
        (NO_METHOD_PROTOCOLS.has(proto)
          ? false
          : methodFilters.includes((n.method || "").toUpperCase()));
      const match = protocolOk && methodOk && kwHit(n);
      info.set(n.path, { match, childrenMatch: false, depChildrenMatch: false, visible: match && depSelf });
      return [match, depActive && depSelf];
    }
    let childrenMatch = false;
    let depChildrenMatch = false;
    for (const c of n.children ?? []) {
      const [h, d] = walk(c, ed);
      if (h) childrenMatch = true;
      if (d) depChildrenMatch = true;
    }
    if (!filtering) childrenMatch = false;
    if (!depActive) depChildrenMatch = false;
    const match = kwHit(n);
    const visible =
      (filtering ? childrenMatch : match || childrenMatch) && (depSelf || depChildrenMatch);
    info.set(n.path, { match, childrenMatch, depChildrenMatch, visible });
    if (visible && ((filtering && childrenMatch) || (depActive && depChildrenMatch))) expand.push(n.path);
    return [childrenMatch, depActive && (depSelf || depChildrenMatch)];
  };
  for (const c of tree.children ?? []) walk(c, false);
  return { info, expand };
}

/** 高级搜索可选的接口协议类型 */
const PROTOCOL_OPTIONS = [
  { id: "http", label: "HTTP" },
  { id: "webhook", label: "Webhook" },
  { id: "websocket", label: "WebSocket" },
  { id: "socketio", label: "Socket.IO" },
  { id: "graphql", label: "GraphQL" },
  { id: "webdav", label: "WebDAV" },
  { id: "mcp", label: "MCP" },
  { id: "tcp", label: "TCP" },
  { id: "udp", label: "UDP" },
  { id: "mq", label: "MQ" },
] as const;

/** 高级搜索可选的接口 Method（WebSocket / Socket.IO / GraphQL / TCP / UDP 接口无 Method） */
const METHOD_OPTIONS = [
  "GET",
  "POST",
  "PUT",
  "DELETE",
  "PATCH",
  "HEAD",
  "OPTIONS",
  // WebDAV 专用方法
  "PROPFIND",
  "PROPPATCH",
  "MKCOL",
  "COPY",
  "MOVE",
  "LOCK",
  "UNLOCK",
  "REPORT",
];

/** 树节点操作回调集合（Sidebar 内一次性创建，引用稳定，配合 memo 避免整树重渲染） */
interface RowActions {
  toggleOpen: (path: string, open: boolean) => void;
  select: (node: TreeNode) => void;
  newApi: (parent: string) => void;
  rename: (node: TreeNode) => void;
  remove: (node: TreeNode) => void;
  editInfo: (node: TreeNode) => void;
  contextMenu: (e: React.MouseEvent, node: TreeNode) => void;
  dragStart: (path: string) => void;
  dragEnd: () => void;
  dragOverTarget: (dst: string) => void;
  dragLeaveTarget: (dst: string) => void;
  dropTarget: (
    src: string,
    dst: string,
    dstIsFolder: boolean,
    dropPos: "top" | "bottom" | "inside" | null,
  ) => void;
}

/** 分组展开状态的外部 store：每个节点只订阅自己的 path，展开/收起一个分组不触发整树重渲染 */
interface OpenStore {
  get: (path: string) => boolean | undefined;
  getMap: () => Record<string, boolean>;
  set: (update: (m: Record<string, boolean>) => Record<string, boolean>) => void;
  subscribe: (listener: () => void) => () => void;
}

function createOpenStore(): OpenStore {
  let map: Record<string, boolean> = {};
  const listeners = new Set<() => void>();
  return {
    get: (path) => map[path],
    getMap: () => map,
    set: (update) => {
      const next = update(map);
      if (next === map) return;
      map = next;
      listeners.forEach((l) => l());
    },
    subscribe: (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
  };
}

const NodeRow = memo(function NodeRow({
  node,
  depth,
  selectedPath,
  openStore,
  actions,
  filter,
  filterInfo,
  depInherited,
  dragSrc,
  dragOver,
}: {
  node: TreeNode;
  depth: number;
  /** 仅当选中项位于本节点子树内时才传入，其余节点为 null（选中切换时只重渲染相关路径） */
  selectedPath: string | null;
  openStore: OpenStore;
  actions: RowActions;
  filter: string;
  /** 顶层一次算出的整树过滤结果（关键词 / 协议 / Method / 废弃筛选）；null = 无过滤，全部可见 */
  filterInfo: TreeFilterResult | null;
  /** 父级分组是否已废弃（子节点继承渲染样式） */
  depInherited: boolean;
  dragSrc: string | null;
  /** 同 selectedPath：仅当悬停目标位于本节点子树内时传入 */
  dragOver: string | null;
}) {
  const t = useT();
  const [dropPos, setDropPos] = useState<"top" | "bottom" | "inside" | null>(null);
  const isFolder = node.kind === "folder";
  // 普通 HTTP 接口：树里 Method 前置
  const isHttp = !isFolder && (!node.protocol || node.protocol === "http");
  // 展开状态提升到 Sidebar 顶层（openStore），导入/刷新重建树后保持不变；只订阅自身 path
  const storedOpen = useSyncExternalStore(openStore.subscribe, () => openStore.get(node.path));
  const open = storedOpen ?? node.collapsed !== true;
  // 已废弃：自身标记或继承自上层已废弃分组
  const deprecated = node.deprecated === true || depInherited;

  // 过滤结果由 Sidebar 顶层一次遍历算好，这里只查表
  const visible = filterInfo === null || filterInfo.info.get(node.path)?.visible === true;

  if (!visible) return null;

  const selected = selectedPath === node.path;
  const indent = depth * 14 + 6;
  // 拖拽落点：上/下边缘 = 排序插入位置（虚线框），分组中间 = 移入该分组（整行高亮）
  const dropTarget = node.path;
  const canDrop = !!dragSrc && validDrop(dragSrc, dropTarget, isFolder);
  // 排序插入（上/下虚线）不受同级限制：跨目录拖到目标元素前/后 = 移动 + 排序
  const isSortPos = dropPos === "top" || dropPos === "bottom";
  const isMoveInto = dropPos === "inside";
  const showDragOver = canDrop && dragOver === dropTarget && isMoveInto;

  return (
    <div>
      <div
        className={`node ${selected ? "selected" : ""} ${showDragOver ? "drag-over" : ""} ${dragSrc === node.path ? "dragging" : ""} ${isFolder ? "folder-node" : ""} ${deprecated ? "deprecated" : ""}`}
        style={{ paddingLeft: indent }}
        draggable={true}
        onMouseEnter={
          isFolder
            ? undefined
            : (e) =>
                showHoverTip(e.currentTarget, {
                  label: protoLabel(node),
                  text: node.endpoint || "—",
                  note: deprecated ? t("sidebar.deprecated") : undefined,
                })
        }
        onMouseLeave={isFolder ? undefined : hideHoverTip}
        onDragStart={(e) => {
          e.stopPropagation();
          hideHoverTip();
          e.dataTransfer.effectAllowed = "move";
          e.dataTransfer.setData("text/plain", node.path);
          actions.dragStart(node.path);
        }}
        onDragEnd={(e) => {
          e.stopPropagation();
          actions.dragEnd();
          setDropPos(null);
        }}
        onDragOver={(e) => {
          // 始终允许放置，避免出现禁止图标；有效性在 drop 时校验
          e.preventDefault();
          e.stopPropagation();
          e.dataTransfer.dropEffect = "move";
          if (canDrop) {
            actions.dragOverTarget(dropTarget);
            // 上/下 1/4 边缘 = 排序插入位置（虚线框）；分组中间 = 移入；接口中间无操作
            const r = e.currentTarget.getBoundingClientRect();
            const rel = e.clientY - r.top;
            if (rel < r.height / 4) setDropPos("top");
            else if (rel > (r.height * 3) / 4) setDropPos("bottom");
            else if (isFolder) setDropPos("inside");
            else setDropPos(null);
          }
        }}
        onDragLeave={(e) => {
          e.stopPropagation();
          // 仅当真正离开本行时清除高亮（移动到行内子元素不算离开）
          const rt = e.relatedTarget as Node | null;
          if (rt && e.currentTarget.contains(rt)) return;
          actions.dragLeaveTarget(dropTarget);
          setDropPos(null);
        }}
        onDrop={(e) => {
          e.preventDefault();
          e.stopPropagation();
          const src = e.dataTransfer.getData("text/plain") || dragSrc;
          if (src) actions.dropTarget(src, dropTarget, isFolder, dropPos);
          setDropPos(null);
        }}
        onClick={() => {
          if (isFolder) actions.toggleOpen(node.path, !open);
          else actions.select(node);
        }}
        onContextMenu={(e) => {
          e.preventDefault();
          e.stopPropagation();
          actions.contextMenu(e, node);
        }}
        title={
          canDrop
            ? t("sidebar.dropHere")
            : isFolder
              ? `${deprecated ? `${t("sidebar.deprecated")} · ` : ""}${node.name}${node.description && node.description !== node.name ? `\n${node.description}` : ""}`
              : undefined // 接口行用 hoverTip 显示路径
        }
      >
        {canDrop && dragOver === dropTarget && isSortPos && dropPos && (
          <div className={`drop-indicator ${dropPos}`} />
        )}
        {isFolder ? (
          <span className={`caret ${open ? "open" : ""}`}>
            <Icon name="chevronRight" />
          </span>
        ) : (
          <span className="caret"></span>
        )}
        {isHttp ? (
          // HTTP 接口：Method 文字前置（Apifox 风格），不显示协议图标
          <span className={`node-method-prefix ${methodClass(node.method)}`}>{shortMethod(node.method)}</span>
        ) : (
          <span className="node-icon">
            {isFolder ? (
              <Icon name={open ? "folderOpen" : "folder"} />
            ) : (
              <NodeTypeIcon protocol={node.protocol} mqType={node.mqType} />
            )}
          </span>
        )}
        {deprecated && (
          <span className="node-dep-badge" title={t("sidebar.deprecatedBadge")}>
            {t("sidebar.deprecated")}
          </span>
        )}
        <span className="node-name">{node.name}</span>
        {isFolder && !!node.apiCount && (
          <span className="node-count" title={t("sidebar.apiCount", { count: node.apiCount })}>
            {node.apiCount}
          </span>
        )}
        {/* WebDAV / Webhook 仍显示协议图标，Method 放行尾 */}
        {!isFolder && node.method && (node.protocol === "webdav" || node.protocol === "webhook") && (
          <span className={`node-method ${methodClass(node.method)}`}>{node.method}</span>
        )}
        {!isFolder && node.mockEnabled && <span className="mock-dot" title={t("sidebar.mockEnabled")} />}
        <span className="node-actions">
          {isFolder && (
            <button
              className="node-action"
              title={t("sidebar.newApiIn")}
              aria-label={t("sidebar.newApiIn")}
              onClick={(e) => {
                e.stopPropagation();
                actions.newApi(node.path);
              }}
            >
              <Icon name="plus" />
            </button>
          )}
          <button
            className="node-action"
            title={isFolder ? t("sidebar.editInfo") : t("sidebar.rename")}
            aria-label={isFolder ? t("sidebar.editInfo") : t("sidebar.rename")}
            onClick={(e) => {
              e.stopPropagation();
              if (isFolder) actions.editInfo(node);
              else actions.rename(node);
            }}
          >
            <Icon name="edit" />
          </button>
          <button
            className="node-action del"
            title={t("sidebar.delete")}
            aria-label={t("sidebar.delete")}
            onClick={(e) => {
              e.stopPropagation();
              actions.remove(node);
            }}
          >
            <Icon name="delete" />
          </button>
        </span>
      </div>
      {isFolder && open && node.children && (
        <div>
          {node.children.map((child) => (
            <NodeRow
              key={child.path}
              node={child}
              depth={depth + 1}
              selectedPath={within(selectedPath, child.path) ? selectedPath : null}
              openStore={openStore}
              actions={actions}
              filter={filter}
              filterInfo={filterInfo}
              depInherited={deprecated}
              dragSrc={dragSrc}
              dragOver={within(dragOver, child.path) ? dragOver : null}
            />
          ))}
        </div>
      )}
    </div>
  );
});

export function Sidebar(props: Props) {
  const t = useT();
  const { tree, loading, genLogsRecords, genLogsLoading, genLogsSelected, onGenLogsSelect, onGenLogsReload, onNewApi, onNewFolder, onRename, onCopy, onDelete, onToggleDeprecated, onEditInfo, onVersions, onStats, onViewMarkdown, onOpenSettings, onOpenGenLogs, view, onSwitchView, onImportPostman, onImportCurl, onImportOpenApi, onImportMarkdown, onImportApifox, onImportApipost, onImportRaml, onImportWadl, onImportHar, onImportYapi, onImportEolink, onImportInsomnia, onImportJmeter, onImportApiDoc, onImportExtra, onExport, onExportNode, onViewApiDoc, vcs, onVcsSync, onVcsCommitPush, enableVersion, settings } = props;
  const { favorites, onReorderFavorites, onToggleFavorite } = props;
  /** 已收藏接口 uuid 集合（右键菜单显示收藏/取消收藏用） */
  const favoriteUuids = useMemo(
    () => new Set(favorites.map((n) => n.uuid).filter((u): u is string => !!u)),
    [favorites]
  );
  const [importMenu, setImportMenu] = useState(false);
  /** 对象管理：底部导入（建表语句 / 建表文件） */
  const [objImportMenu, setObjImportMenu] = useState(false);
  const [objDdlOpen, setObjDdlOpen] = useState(false);
  const [objDdlText, setObjDdlText] = useState("");
  const objFileRef = useRef<HTMLInputElement | null>(null);

  /** 建表语句导入：每个 CREATE TABLE 生成一个对象（放未分组） */
  const doObjImportDdl = async (ddl: string) => {
    const text = ddl.trim();
    if (!text) {
      props.onObjectsToast(t("objects.importDdlEmpty"));
      return;
    }
    try {
      const res = await props.onObjectsImportDdl("", text);
      if (res.created.length) props.onObjectsToast(t("objects.importCreated", { n: res.created.length }));
      if (res.reused.length) props.onObjectsToast(t("objects.importReused", { n: res.reused.length }));
    } catch (e) {
      props.onObjectsToast(String(e));
    }
  };

  /** 建表文件导入：按文件名（去扩展名）创建分组，对象导入到该分组下 */
  const doObjImportFile = async (f: File) => {
    const text = (await f.text()).trim();
    if (!text) {
      props.onObjectsToast(t("objects.importDdlEmpty"));
      return;
    }
    const groupName = (f.name || "").replace(/\.[^.\\/]*$/, "").trim();
    let groupId = "";
    if (groupName) {
      const existing = props.objectsStore.groups.find((g) => g.id === groupName || g.name === groupName);
      if (existing) {
        groupId = existing.id;
      } else {
        await props.onObjectsSave({
          groups: [...props.objectsStore.groups, { id: groupName, name: groupName, deprecated: false }],
          objects: props.objectsStore.objects,
        });
        groupId = groupName;
      }
    }
    try {
      const res = await props.onObjectsImportDdl(groupId, text);
      if (res.created.length) props.onObjectsToast(t("objects.importCreated", { n: res.created.length }));
      if (res.reused.length) props.onObjectsToast(t("objects.importReused", { n: res.reused.length }));
    } catch (e) {
      props.onObjectsToast(String(e));
    }
  };

  // 快捷键触发的「导入」：信号变化时打开导入下拉菜单
  useEffect(() => {
    if (props.importMenuReq) setImportMenu(true);
  }, [props.importMenuReq]);

  // 导入菜单打开时按 ESC 关闭
  useEffect(() => {
    if (!importMenu) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setImportMenu(false);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [importMenu]);
  /** 文件夹展开状态（path → open），跨 loadAll/导入刷新保留；并持久化到目录 __info.json（collapsed） */
  const [openStore] = useState(createOpenStore);
  const openMap = useSyncExternalStore(openStore.subscribe, openStore.getMap);
  const toggleOpen = useCallback((path: string, open: boolean) => {
    openStore.set((m) => ({ ...m, [path]: open }));
    // 记录开闭状态，重开应用时按此状态显示
    void setFolderCollapsed(path, !open).catch(() => {});
  }, [openStore]);
  const [filter, setFilter] = useState("");
  /** 树过滤使用延迟值：输入框立即响应，整树过滤在空闲时再算 */
  const treeFilter = useDeferredValue(filter.trim().toLowerCase());
  /** 高级搜索：是否展开过滤面板 */
  const [advOpen, setAdvOpen] = useState(false);
  /** 高级搜索：按接口协议类型多选过滤（空数组 = 不过滤） */
  const [protocolFilters, setProtocolFilters] = useState<string[]>([]);
  /** 高级搜索：按接口 Method 多选过滤（空数组 = 不过滤） */
  const [methodFilters, setMethodFilters] = useState<string[]>([]);
  const [depFilter, setDepFilter] = useState<DepFilter>("all");
  const [menu, setMenu] = useState<CtxMenu | null>(null);
  const [bgMenu, setBgMenu] = useState<{ x: number; y: number } | null>(null);
  const [dragSrc, setDragSrc] = useState<string | null>(null);
  const [dragOver, setDragOver] = useState<string | null>(null);

  /** 全部分组 path → 默认展开状态（用于「一键收起 / 展开全部」判断当前状态） */
  const folderDefaults = useMemo(() => folderOpenDefaults(tree), [tree]);
  /** 是否所有分组当前都已收起（收起状态点击 = 展开全部） */
  const allCollapsed = useMemo(() => {
    const paths = Object.keys(folderDefaults);
    return paths.length > 0 && paths.every((p) => !(openMap[p] ?? folderDefaults[p]));
  }, [folderDefaults, openMap]);
  /** 一键收起 / 展开全部：只改内存展开状态，不逐目录写 __info.json（避免大量文件写入） */
  const toggleAllFolders = useCallback(() => {
    const expand = allCollapsed;
    openStore.set((m) => {
      const next = { ...m };
      for (const p of Object.keys(folderDefaults)) next[p] = expand;
      return next;
    });
  }, [allCollapsed, folderDefaults, openStore]);

  const handleDragStart = (path: string) => setDragSrc(path);
  const handleDragEnd = () => {
    setDragSrc(null);
    setDragOver(null);
  };
  const handleDragOverTarget = (dst: string) => setDragOver(dst);
  const handleDragLeaveTarget = (dst: string) =>
    setDragOver((prev) => (prev === dst ? null : prev));
  // 从树中取父分组下直接子节点的有序路径列表（不含 __info.json，树节点已过滤）
  const siblingPaths = (parentPath: string): string[] => {
    const find = (n: TreeNode | null): TreeNode | null => {
      if (!n) return null;
      if (n.path === parentPath) return n;
      for (const c of n.children ?? []) {
        const r = find(c);
        if (r) return r;
      }
      return null;
    };
    const parent = find(props.tree);
    return (parent?.children ?? []).map((c) => c.path);
  };

  const handleDropTarget = async (
    src: string,
    dst: string,
    dstIsFolder: boolean,
    dropPos: "top" | "bottom" | "inside" | null,
  ) => {
    setDragSrc(null);
    setDragOver(null);
    if (!validDrop(src, dst, dstIsFolder)) return; // 无效落点（自身/子目录/原地）：忽略
    if (dropPos === "top" || dropPos === "bottom") {
      // 排序插入：上/下虚线框 → 放到目标前/后
      const after = dropPos === "bottom";
      if (parentDir(src) === parentDir(dst)) {
        // 同级排序：从树取兄弟顺序，把 src 移到 dst 前/后，整体写回父分组 __info.json
        const parent = parentDir(src);
        const paths = siblingPaths(parent);
        const si = paths.indexOf(src);
        if (si < 0) return; // 树中找不到（异常）：跳过
        paths.splice(si, 1);
        let at = paths.indexOf(dst);
        if (at < 0) return;
        if (after) at += 1;
        paths.splice(at, 0, src);
        await props.onReorder(parent, paths);
      } else {
        // 跨目录：先移动到目标目录，再插入到目标元素前/后
        const newPath = await props.onMove(src, parentDir(dst));
        if (!newPath) return;
        const parent = parentDir(dst);
        const paths = siblingPaths(parent);
        let at = paths.indexOf(dst);
        if (at < 0) return;
        if (after) at += 1;
        paths.splice(at, 0, newPath);
        await props.onReorder(parent, paths);
      }
      return;
    }
    if (dropPos !== "inside") return; // 接口中间（无移入语义）：忽略
    // 移入分组：拖到分组中间 = 移动到该分组下
    await props.onMove(src, dst);
  };

  // 树节点回调：全部包成稳定引用，NodeRow（memo）只在自身数据变化时重渲染
  const evSelect = useEvent((node: TreeNode) => props.onSelect(node));
  const evNewApi = useEvent((parent: string) => onNewApi(parent));
  const evRename = useEvent((node: TreeNode) => onRename(node));
  const evDelete = useEvent((node: TreeNode) => onDelete(node));
  const evEditInfo = useEvent((node: TreeNode) => onEditInfo(node));
  const evContextMenu = useEvent((e: React.MouseEvent, node: TreeNode) => {
    hideHoverTip();
    openMenu(e, node);
  });
  const evDragStart = useEvent(handleDragStart);
  const evDragEnd = useEvent(handleDragEnd);
  const evDragOverTarget = useEvent(handleDragOverTarget);
  const evDragLeaveTarget = useEvent(handleDragLeaveTarget);
  const evDropTarget = useEvent(
    (src: string, dst: string, dstIsFolder: boolean, dropPos: "top" | "bottom" | "inside" | null) =>
      void handleDropTarget(src, dst, dstIsFolder, dropPos),
  );
  /** 整树过滤结果：依赖 tree 与各过滤条件，一次遍历算出（引用稳定，配合 NodeRow 的 memo） */
  const treeFilterInfo = useMemo(
    () => computeTreeFilter(tree, treeFilter, protocolFilters, methodFilters, depFilter),
    [tree, treeFilter, protocolFilters, methodFilters, depFilter],
  );
  /**
   * 搜索 / 协议 / Method 过滤 / 废弃筛选命中时，一次性展开包含命中项的分组（只改内存，不写 __info.json）。
   * 过滤条件不变、仅树刷新时，只展开新进入命中集合的分组，不把用户手动收起的分组重新展开。
   */
  const lastExpandRef = useRef<{ key: string; paths: Set<string> }>({ key: "", paths: new Set() });
  useEffect(() => {
    const key = JSON.stringify([treeFilter, protocolFilters, methodFilters, depFilter]);
    const prev = lastExpandRef.current;
    const paths = new Set(treeFilterInfo?.expand ?? []);
    lastExpandRef.current = { key, paths };
    const todo = [...paths].filter((p) => key !== prev.key || !prev.paths.has(p));
    if (todo.length === 0) return;
    openStore.set((m) => {
      let next: Record<string, boolean> | null = null;
      for (const p of todo) {
        if (m[p] === true) continue;
        if (!next) next = { ...m };
        next[p] = true;
      }
      return next ?? m;
    });
  }, [treeFilterInfo, treeFilter, protocolFilters, methodFilters, depFilter, openStore]);
  const rowActions = useMemo<RowActions>(
    () => ({
      toggleOpen,
      select: evSelect,
      newApi: evNewApi,
      rename: evRename,
      remove: evDelete,
      editInfo: evEditInfo,
      contextMenu: evContextMenu,
      dragStart: evDragStart,
      dragEnd: evDragEnd,
      dragOverTarget: evDragOverTarget,
      dragLeaveTarget: evDragLeaveTarget,
      dropTarget: evDropTarget,
    }),
    // useEvent 返回的引用恒定，这里只会创建一次
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [toggleOpen],
  );

  // 右键菜单：点击任意处 / Esc / 滚动时关闭
  useEffect(() => {
    if (!menu && !bgMenu) return;
    const close = () => {
      setMenu(null);
      setBgMenu(null);
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("click", close);
    window.addEventListener("scroll", close, true);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("keydown", onKey);
    };
  }, [menu, bgMenu]);

  const openMenu = (e: React.MouseEvent, node: TreeNode) => {
    setMenu({
      x: Math.min(e.clientX, window.innerWidth - 190),
      y: Math.min(e.clientY, window.innerHeight - 160),
      node,
    });
  };

  return (
    <div className="sidebar" style={{ width: props.width ?? 310 }}>
      <div className="sidebar-header">
        {view === "api" ? (
          <>
            <div className="sidebar-title-row">
              <span className="sidebar-title">{t("sidebar.api")}</span>
              {props.titleExtra}
            </div>
            <div className="sidebar-search-row">
            <div className="search-box">
              <Icon name="search" className="icon" />
              <input
                placeholder={t("sidebar.search")}
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                spellCheck={false}
              />
              {filter && (
                <button
                  className="search-clear"
                  onClick={() => setFilter("")}
                  title={t("common.clear")}
                  aria-label={t("common.clear")}
                >
                  <Icon name="closeSmall" />
                </button>
              )}
              <button
                className={`search-adv-toggle${advOpen ? " on" : ""}`}
                onClick={() => setAdvOpen((s) => !s)}
                title={t("sidebar.advSearch")}
                aria-label={t("sidebar.advSearch")}
              >
                <Icon name="chevronDown" />
              </button>
            </div>
            <select
              className="dep-filter"
              value={depFilter}
              onChange={(e) => setDepFilter(e.target.value as DepFilter)}
              title={t("sidebar.depFilterTip")}
            >
              <option value="all">{t("sidebar.depFilterAll")}</option>
              <option value="active">{t("sidebar.depFilterActive")}</option>
              <option value="deprecated">{t("sidebar.depFilterDeprecated")}</option>
            </select>
            <button
              className="collapse-all-btn"
              onClick={toggleAllFolders}
              disabled={Object.keys(folderDefaults).length === 0}
              title={allCollapsed ? t("sidebar.expandAll") : t("sidebar.collapseAll")}
              aria-label={allCollapsed ? t("sidebar.expandAll") : t("sidebar.collapseAll")}
            >
              {/* 全部收起时：点击展开全部；存在展开的分组时：点击收起全部 */}
              <Icon name={allCollapsed ? "expandAll" : "collapseAll"} />
            </button>
            <button
              className="sidebar-add-btn"
              title={`${t("sidebar.newApi")} / ${t("sidebar.newFolder")}`}
              aria-label={`${t("sidebar.newApi")} / ${t("sidebar.newFolder")}`}
              onClick={(e) => {
                // 复用空白处右键菜单：新增接口 / 新增分组（建在根目录）；
                // 阻止冒泡，避免 window 上的「点击关闭菜单」监听把刚打开的菜单立刻关掉
                e.stopPropagation();
                const r = e.currentTarget.getBoundingClientRect();
                setMenu(null);
                setBgMenu((m) => (m ? null : { x: Math.min(r.left, window.innerWidth - 190), y: r.bottom + 4 }));
              }}
            >
              <Icon name="plus" />
            </button>
          </div>
          {advOpen && (
            <div className="adv-search">
              <div className="adv-search-title">{t("sidebar.advProtocolType")}</div>
              <div className="adv-methods">
                {PROTOCOL_OPTIONS.map((p) => {
                  const on = protocolFilters.includes(p.id);
                  return (
                    <label key={p.id} className={`adv-method${on ? " on" : ""}`}>
                      <input
                        type="checkbox"
                        checked={on}
                        onChange={() =>
                          setProtocolFilters((prev) =>
                            on ? prev.filter((x) => x !== p.id) : [...prev, p.id]
                          )
                        }
                      />
                      {p.label}
                    </label>
                  );
                })}
              </div>
              <div className="adv-search-title">{t("sidebar.advMethodType")}</div>
              <div className="adv-methods">
                {METHOD_OPTIONS.map((m) => {
                  const on = methodFilters.includes(m);
                  return (
                    <label key={m} className={`adv-method${on ? " on" : ""}`}>
                      <input
                        type="checkbox"
                        checked={on}
                        onChange={() =>
                          setMethodFilters((prev) =>
                            on ? prev.filter((x) => x !== m) : [...prev, m]
                          )
                        }
                      />
                      {m}
                    </label>
                  );
                })}
              </div>
              <div className="adv-search-actions">
                <button
                  className="btn-link"
                  onClick={() => {
                    setProtocolFilters(PROTOCOL_OPTIONS.map((p) => p.id));
                    setMethodFilters([...METHOD_OPTIONS]);
                  }}
                >
                  {t("common.selectAll")}
                </button>
                <button
                  className="btn-link"
                  onClick={() => {
                    setProtocolFilters([]);
                    setMethodFilters([]);
                  }}
                >
                  {t("common.clear")}
                </button>
              </div>
            </div>
          )}
          </>
        ) : view === "genlogs" ? (
          <div className="history-side-header">
            <span className="history-side-title">
              <Icon name="doc" /> {t("sidebar.genLogs")}
            </span>
            <button
              className="icon-btn"
              onClick={() => onSwitchView("api")}
              title={t("history.back")}
              aria-label={t("history.back")}
            >
              <Icon name="code" />
            </button>
          </div>
        ) : view === "objects" ? (
          <div className="history-side-header">
            <span className="history-side-title">
              <Icon name="cube" /> {t("objects.title")}
            </span>
            <button
              className="icon-btn"
              onClick={() => onSwitchView("api")}
              title={t("history.back")}
              aria-label={t("history.back")}
            >
              <Icon name="code" />
            </button>
          </div>
        ) : view === "favorites" ? (
          <div className="history-side-header">
            <span className="history-side-title">
              <Icon name="star" /> {t("sidebar.favorites")}
            </span>
            <span className="history-side-count">{favorites.length}</span>
            <button
              className="icon-btn"
              onClick={() => onSwitchView("api")}
              title={t("history.back")}
              aria-label={t("history.back")}
            >
              <Icon name="code" />
            </button>
          </div>
        ) : (
          <div className="history-side-header">
            <span className="history-side-title">{t("history.title")}</span>
            <button
              className="icon-btn"
              onClick={() => onSwitchView("api")}
              title={t("history.back")}
              aria-label={t("history.back")}
            >
              <Icon name="code" />
            </button>
          </div>
        )}
      </div>
      <div
        className={`tree ${dragOver === "__root__" ? "drag-over-root" : ""}`}
        style={{ display: view === "api" ? undefined : "none" }}
        onScroll={hideHoverTip}
        onContextMenu={(e) => {
          // 空白处右键：新建接口 / 新建分组（节点行上的右键会 stopPropagation）
          e.preventDefault();
          setBgMenu({
            x: Math.min(e.clientX, window.innerWidth - 190),
            y: Math.min(e.clientY, window.innerHeight - 160),
          });
        }}
        onDragOver={(e) => {
          // 始终允许放置到根目录，避免禁止图标
          e.preventDefault();
          e.dataTransfer.dropEffect = "move";
          if (dragSrc && parentDir(dragSrc) !== "") setDragOver("__root__");
        }}
        onDragLeave={() => setDragOver((prev) => (prev === "__root__" ? null : prev))}
        onDrop={(e) => {
          e.preventDefault();
          const src = e.dataTransfer.getData("text/plain") || dragSrc;
          if (src) void props.onMove(src, "");
        }}
      >
        {tree && tree.children && (
          <div>
            {tree.children.map((child) => (
              <NodeRow
                key={child.path}
                node={child}
                depth={0}
                selectedPath={within(props.selectedPath, child.path) ? props.selectedPath : null}
                openStore={openStore}
                actions={rowActions}
                filter={treeFilter}
                filterInfo={treeFilterInfo}
                depInherited={false}
                dragSrc={dragSrc}
                dragOver={within(dragOver, child.path) ? dragOver : null}
              />
            ))}
          </div>
        )}
        {loading && tree && (
          <div className="tree-loading-inline">
            <span className="spinner" />
          </div>
        )}
        {loading && !tree && (
          <div className="tree-loading">
            <span className="spinner" />
            <span>{t("sidebar.loading")}</span>
          </div>
        )}
        {!loading && !tree && <div className="tree-root">{t("sidebar.emptyTree")}</div>}
      </div>
      {/* 局部 Suspense：分包加载期间只空出列表区，不触发 App 顶层的整页 fallback */}
      <Suspense fallback={null}>
      {view === "objects" && (
        <ObjectsTree
          store={props.objectsStore}
          usage={props.objectsUsage}
          onSave={props.onObjectsSave}
          onImport={props.onObjectsImport}
          onImportDdl={props.onObjectsImportDdl}
          onToast={props.onObjectsToast}
          selectedUuid={props.objectsSelectedUuid}
          onSelectObject={props.onObjectsSelect}
          newReq={props.objectsNewReq}
          importReq={props.objectsImportReq}
          defaultFolderState={settings?.defaultFolderState ?? "expanded"}
        />
      )}
      {view === "genlogs" && (
        <GenLogsList
          records={genLogsRecords}
          loading={genLogsLoading}
          selectedId={genLogsSelected}
          onSelect={onGenLogsSelect}
          onReload={onGenLogsReload}
        />
      )}
      {view === "favorites" && (
        <FavoritesList
          items={favorites}
          selectedPath={props.selectedPath}
          onSelect={props.onSelect}
          onReorder={onReorderFavorites}
          onContextMenu={openMenu}
          onUnfavorite={onToggleFavorite}
        />
      )}
      {view === "history" && (
        <HistoryList
          records={props.historyRecords}
          days={props.historyDays}
          loading={props.historyLoading}
          hasMore={props.historyHasMore}
          selectedId={props.historySelected}
          totalCount={props.historyTotal}
          onSelect={props.onHistorySelect}
          onLoadMore={props.onHistoryLoadMore}
          onReload={props.onHistoryReload}
          onClear={props.onHistoryClear}
          diffMode={props.historyDiffMode}
          diffIds={props.historyDiffIds}
          diffError={props.historyDiffError}
          onToggleDiffMode={props.onHistoryToggleDiffMode}
          onToggleDiffSelect={props.onHistoryToggleDiffSelect}
          onStartDiff={props.onHistoryStartDiff}
        />
      )}
      </Suspense>
      <div className="sidebar-footer" onContextMenu={(e) => e.preventDefault()}>
        <button
          className={`icon-btn ${view === "api" ? "active" : ""}`}
          onClick={() => onSwitchView("api")}
          title={t("sidebar.api")}
          aria-label={t("sidebar.api")}
        >
          <Icon name="api" />
        </button>
        <button
          className={`icon-btn ${view === "objects" ? "active" : ""}`}
          onClick={() => onSwitchView(view === "objects" ? "api" : "objects")}
          title={t("objects.title")}
          aria-label={t("objects.title")}
        >
          <Icon name="cube" />
        </button>
        <button
          className={`icon-btn ${view === "history" ? "active" : ""}`}
          onClick={() => onSwitchView(view === "history" ? "api" : "history")}
          title={view === "history" ? t("history.back") : t("history.title")}
          aria-label={t("history.title")}
        >
          <Icon name="history" />
        </button>
        {vcs && (
          <>
            <button
              className="icon-btn"
              onClick={onVcsSync}
              title={t("vcs.syncTip", { vcs: vcs === "git" ? "git pull" : "svn update" })}
              aria-label={t("vcs.sync")}
            >
              <Icon name="refresh" />
            </button>
            <button
              className="icon-btn"
              onClick={onVcsCommitPush}
              title={t("vcs.pushTip")}
              aria-label={t("vcs.push")}
            >
              <Icon name="upload" />
            </button>
          </>
        )}
        <button
          className={`icon-btn ${view === "genlogs" ? "active" : ""}`}
          onClick={onOpenGenLogs}
          title={t("sidebar.genLogs")}
          aria-label={t("sidebar.genLogs")}
        >
          <Icon name="doc" />
        </button>
        <button
          className={`icon-btn ${view === "favorites" ? "active" : ""}`}
          onClick={() => onSwitchView(view === "favorites" ? "api" : "favorites")}
          title={view === "favorites" ? t("history.back") : t("sidebar.favorites")}
          aria-label={t("sidebar.favorites")}
        >
          <Icon name="star" />
        </button>
        <button className="icon-btn" onClick={onOpenSettings} title={t("sidebar.settings")} aria-label={t("sidebar.settings")}>
          <Icon name="setting" />
        </button>
        {view === "objects" && (
          <button
            className="icon-btn objects-import-btn"
            onClick={() => setObjImportMenu(!objImportMenu)}
            title={t("objects.importFile")}
            aria-label={t("objects.importFile")}
          >
            <Icon name="download" />
          </button>
        )}
        {objImportMenu && (
          <>
            <div className="menu-mask" onClick={() => setObjImportMenu(false)} />
            <div className="import-menu objects-import-menu">
              <button
                onClick={() => {
                  setObjImportMenu(false);
                  setObjDdlText("");
                  setObjDdlOpen(true);
                }}
              >
                <span className="import-menu-icon">
                  <Icon name="notes" />
                </span>
                {t("objects.importDdlText")}
              </button>
              <button
                onClick={() => {
                  setObjImportMenu(false);
                  objFileRef.current?.click();
                }}
              >
                <span className="import-menu-icon">
                  <Icon name="file" />
                </span>
                {t("objects.importDdlFile")}
              </button>
            </div>
          </>
        )}
        <input
          ref={objFileRef}
          type="file"
          accept=".sql,text/plain"
          style={{ display: "none" }}
          onChange={async (e) => {
            const f = e.target.files?.[0];
            e.target.value = "";
            if (!f) return;
            try {
              await doObjImportFile(f);
            } catch (err) {
              props.onObjectsToast(String(err));
            }
          }}
        />
        {view === "api" && onExport && settings?.exportEnabled !== false && (
          <button className="icon-btn" onClick={onExport} title={t("sidebar.export")} aria-label={t("sidebar.export")}>
            <Icon name="export" />
          </button>
        )}
        {view === "api" && onImportPostman && settings?.importEnabled !== false && (
          <>
            <button
              className="icon-btn import-btn"
              onClick={() => setImportMenu(!importMenu)}
              title={t("sidebar.import")}
              aria-label={t("sidebar.import")}
            >
              <Icon name="download" />
            </button>
            {importMenu && (
              <>
                <div className="menu-mask" onClick={() => setImportMenu(false)} />
                <div className="import-menu">
                  {settings?.importTypes?.postman !== false && onImportPostman && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportPostman();
                      }}
                    >
                      <FormatIcon value="postman" className="import-menu-icon" />
                      Postman Collection
                    </button>
                  )}
                  {settings?.importTypes?.curl !== false && onImportCurl && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportCurl();
                      }}
                    >
                      <FormatIcon value="curl" className="import-menu-icon" />
                      {t("sidebar.importCurl")}
                    </button>
                  )}
                  {settings?.importTypes?.openapi !== false && onImportOpenApi && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportOpenApi();
                      }}
                    >
                      <FormatIcon value="openapi" className="import-menu-icon" />
                      OpenAPI / Swagger（JSON / YAML）
                    </button>
                  )}
                  {settings?.importTypes?.markdown !== false && onImportMarkdown && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportMarkdown();
                      }}
                    >
                      <FormatIcon value="markdown" className="import-menu-icon" />
                      Markdown {t("sidebar.markdown")}
                    </button>
                  )}
                  {settings?.importTypes?.apifox !== false && onImportApifox && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportApifox();
                      }}
                    >
                      <FormatIcon value="apifox" className="import-menu-icon" />
                      Apifox 项目（JSON）
                    </button>
                  )}
                  {settings?.importTypes?.apipost !== false && onImportApipost && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportApipost();
                      }}
                    >
                      <FormatIcon value="apipost" className="import-menu-icon" />
                      Apipost 项目（JSON）
                    </button>
                  )}
                  {settings?.importTypes?.raml !== false && onImportRaml && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportRaml();
                      }}
                    >
                      <FormatIcon value="raml" className="import-menu-icon" />
                      RAML 文档（YAML）
                    </button>
                  )}
                  {settings?.importTypes?.wadl !== false && onImportWadl && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportWadl();
                      }}
                    >
                      <FormatIcon value="wadl" className="import-menu-icon" />
                      WADL 文档（XML）
                    </button>
                  )}
                  {settings?.importTypes?.har !== false && onImportHar && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportHar();
                      }}
                    >
                      <FormatIcon value="har" className="import-menu-icon" />
                      HAR 抓包文件
                    </button>
                  )}
                  {settings?.importTypes?.yapi !== false && onImportYapi && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportYapi();
                      }}
                    >
                      <FormatIcon value="yapi" className="import-menu-icon" />
                      YApi 项目导出
                    </button>
                  )}
                  {settings?.importTypes?.eolink !== false && onImportEolink && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportEolink();
                      }}
                    >
                      <FormatIcon value="eolink" className="import-menu-icon" />
                      Eolink 项目
                    </button>
                  )}
                  {settings?.importTypes?.insomnia !== false && onImportInsomnia && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportInsomnia();
                      }}
                    >
                      <FormatIcon value="insomnia" className="import-menu-icon" />
                      Insomnia 集合
                    </button>
                  )}
                  {settings?.importTypes?.jmeter !== false && onImportJmeter && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportJmeter();
                      }}
                    >
                      <FormatIcon value="jmeter" className="import-menu-icon" />
                      JMeter 测试计划
                    </button>
                  )}
                  {settings?.importTypes?.apidoc !== false && onImportApiDoc && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportApiDoc();
                      }}
                    >
                      <FormatIcon value="apidoc" className="import-menu-icon" />
                      apiDoc 文档
                    </button>
                  )}
                  {settings?.importTypes?.apidog !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("apidog");
                      }}
                    >
                      <FormatIcon value="apidog" className="import-menu-icon" />
                      apiDog
                    </button>
                  )}
                  {settings?.importTypes?.bruno !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("bruno");
                      }}
                    >
                      <FormatIcon value="bruno" className="import-menu-icon" />
                      Bruno
                    </button>
                  )}
                  {settings?.importTypes?.apizza !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("apizza");
                      }}
                    >
                      <FormatIcon value="apizza" className="import-menu-icon" />
                      Apizza
                    </button>
                  )}
                  {settings?.importTypes?.nei !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("nei");
                      }}
                    >
                      <FormatIcon value="nei" className="import-menu-icon" />
                      NEI
                    </button>
                  )}
                  {settings?.importTypes?.doclever !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("doclever");
                      }}
                    >
                      <FormatIcon value="doclever" className="import-menu-icon" />
                      DOClever
                    </button>
                  )}
                  {settings?.importTypes?.["io-docs"] !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("io-docs");
                      }}
                    >
                      <FormatIcon value="io-docs" className="import-menu-icon" />
                      IO-Docs
                    </button>
                  )}
                  {settings?.importTypes?.easydoc !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("easydoc");
                      }}
                    >
                      <FormatIcon value="easydoc" className="import-menu-icon" />
                      EasyDoc
                    </button>
                  )}
                  {settings?.importTypes?.docway !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("docway");
                      }}
                    >
                      <FormatIcon value="docway" className="import-menu-icon" />
                      DocWay
                    </button>
                  )}
                  {settings?.importTypes?.hoppscotch !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("hoppscotch");
                      }}
                    >
                      <FormatIcon value="hoppscotch" className="import-menu-icon" />
                      Hoppscotch
                    </button>
                  )}
                  {settings?.importTypes?.metersphere !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("metersphere");
                      }}
                    >
                      <FormatIcon value="metersphere" className="import-menu-icon" />
                      MeterSphere
                    </button>
                  )}
                  {settings?.importTypes?.rap2 !== false && onImportExtra && (
                    <button
                      onClick={() => {
                        setImportMenu(false);
                        onImportExtra("rap2");
                      }}
                    >
                      <FormatIcon value="rap2" className="import-menu-icon" />
                      RAP2
                    </button>
                  )}
                </div>
              </>
            )}
          </>
        )}
      </div>

      {menu && (
        <div className="node-ctx-menu" style={{ left: menu.x, top: menu.y }}>
          {menu.node.kind === "folder" ? (
            <>
              <button
                onClick={() => {
                  onNewFolder(menu.node.path);
                  setMenu(null);
                }}
              >
                <Icon name="folderPlus" />
                {t("sidebar.newFolder")}
              </button>
              <button
                onClick={() => {
                  onNewApi(menu.node.path);
                  setMenu(null);
                }}
              >
                <Icon name="api" />
                {t("sidebar.newApi")}
              </button>
              <div className="node-ctx-sep" />
              <button
                onClick={() => {
                  onExportNode?.(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name="export" />
                {t("sidebar.exportNode")}
              </button>
              {onViewMarkdown && (
                <button
                  onClick={() => {
                    onViewMarkdown(menu.node);
                    setMenu(null);
                  }}
                >
                  <Icon name="notes" />
                  {t("sidebar.viewMarkdown")}
                </button>
              )}
              {onViewApiDoc && (
                <button
                  onClick={() => {
                    onViewApiDoc(menu.node);
                    setMenu(null);
                  }}
                >
                  <Icon name="doc" />
                  {t("sidebar.viewApiDoc")}
                </button>
              )}
              <button
                onClick={() => {
                  onCopy(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name="copy" />
                {t("sidebar.copy")}
              </button>
              <button
                onClick={() => {
                  onStats?.(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name="chart" />
                {t("sidebar.stats")}
              </button>
              <button
                onClick={() => {
                  onEditInfo(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name="editInfo" />
                {t("sidebar.editInfo")}
              </button>
              <div className="node-ctx-sep" />
              <button
                onClick={() => {
                  onToggleDeprecated(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name={menu.node.deprecated ? "success" : "forbid"} />
                {menu.node.deprecated
                  ? t("sidebar.unmarkDeprecated")
                  : t("sidebar.markDeprecated")}
              </button>
              <button
                className="danger"
                onClick={() => {
                  onDelete(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name="delete" />
                {t("sidebar.delete")}
              </button>
            </>
          ) : (
            <>
              <button
                onClick={() => {
                  onRename(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name="edit" />
                {t("sidebar.rename")}
              </button>
              <button
                onClick={() => {
                  onToggleFavorite(menu.node);
                  setMenu(null);
                }}
              >
                {menu.node.uuid && favoriteUuids.has(menu.node.uuid) ? (
                  <>
                    <Icon name="star" theme="filled" />
                    {t("sidebar.removeFavorite")}
                  </>
                ) : (
                  <>
                    <Icon name="star" />
                    {t("sidebar.addFavorite")}
                  </>
                )}
              </button>
              {enableVersion && (
                <button
                  onClick={() => {
                    onVersions(menu.node);
                    setMenu(null);
                  }}
                >
                  <Icon name="layers" />
                  {t("sidebar.versions")}
                </button>
              )}
              {onViewMarkdown && (
                <button
                  onClick={() => {
                    onViewMarkdown(menu.node);
                    setMenu(null);
                  }}
                >
                  <Icon name="notes" />
                  {t("sidebar.viewMarkdown")}
                </button>
              )}
              {onViewApiDoc && (
                <button
                  onClick={() => {
                    onViewApiDoc(menu.node);
                    setMenu(null);
                  }}
                >
                  <Icon name="doc" />
                  {t("sidebar.viewApiDoc")}
                </button>
              )}
              <button
                onClick={() => {
                  onExportNode?.(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name="export" />
                {t("sidebar.exportNode")}
              </button>
              <button
                onClick={() => {
                  onCopy(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name="copy" />
                {t("sidebar.copy")}
              </button>
              <div className="node-ctx-sep" />
              <button
                onClick={() => {
                  onToggleDeprecated(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name={menu.node.deprecated ? "success" : "forbid"} />
                {menu.node.deprecated
                  ? t("sidebar.unmarkDeprecated")
                  : t("sidebar.markDeprecated")}
              </button>
              <button
                className="danger"
                onClick={() => {
                  onDelete(menu.node);
                  setMenu(null);
                }}
              >
                <Icon name="delete" />
                {t("sidebar.delete")}
              </button>
            </>
          )}
        </div>
      )}

      {bgMenu && (
        <div className="node-ctx-menu" style={{ left: bgMenu.x, top: bgMenu.y }}>
          <button
            onClick={() => {
              onNewApi("");
              setBgMenu(null);
            }}
          >
            <Icon name="api" />
            {t("sidebar.newApi")}
          </button>
          <button
            onClick={() => {
              onNewFolder("");
              setBgMenu(null);
            }}
          >
            <Icon name="folderPlus" />
            {t("sidebar.newFolder")}
          </button>
          {tree && (
            <>
              <div className="node-ctx-sep" />
              <button
                onClick={() => {
                  // 空白处右键 → 统计整个工作区（根目录）
                  onStats?.(tree);
                  setBgMenu(null);
                }}
              >
                <Icon name="chart" />
                {t("sidebar.stats")}
              </button>
            </>
          )}
        </div>
      )}

      {/* 对象管理：从建表语句导入弹窗 */}
      {objDdlOpen && (
        <div className="objects-import-mask" onClick={() => setObjDdlOpen(false)}>
          <div className="objects-import-modal" onClick={(e) => e.stopPropagation()}>
            <div className="objects-import-title">{t("objects.importDdlLabel")}</div>
            <div className="objects-import-body">
              <textarea
                className="ddl-input"
                rows={10}
                value={objDdlText}
                onChange={(e) => setObjDdlText(e.target.value)}
                placeholder="CREATE TABLE user (&#10;  id BIGINT PRIMARY KEY,&#10;  name VARCHAR(64) NOT NULL&#10;);"
                spellCheck={false}
                autoFocus
              />
              <div className="objects-import-tip">{t("objects.importDdlTip")}</div>
            </div>
            <div className="objects-import-actions">
              <button className="btn" onClick={() => setObjDdlOpen(false)}>
                {t("common.cancel")}
              </button>
              <button
                className="btn primary"
                onClick={() => {
                  const d = objDdlText;
                  setObjDdlOpen(false);
                  setObjDdlText("");
                  void doObjImportDdl(d);
                }}
              >
                {t("common.confirm")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
