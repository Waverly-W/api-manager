import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { TreeNode } from "../types";

/**
 * 编辑区顶部的多标签页（Apifox 风格）：记录打开过的接口。
 *
 * - 只存 path + uuid：接口改名 / 移动 / IDE 同步后路径变了，按 uuid 找回新路径；节点不存在时自动关闭
 * - 按工作区存 localStorage（纯前端状态，不写工作区文件）
 * - 选中接口（侧栏点击、新建、跳转）时自动打开对应标签，插在当前标签右侧
 */
export interface OpenTab {
  path: string;
  uuid?: string;
}

const STORAGE_PREFIX = "apim.openTabs:";
/** 标签过多时丢弃最早打开的，避免无限增长 */
const MAX_TABS = 30;

function load(workspace: string): OpenTab[] {
  try {
    const raw = localStorage.getItem(STORAGE_PREFIX + workspace);
    const arr = raw ? (JSON.parse(raw) as OpenTab[]) : [];
    return Array.isArray(arr) ? arr.filter((t) => t && typeof t.path === "string") : [];
  } catch {
    return [];
  }
}

function save(workspace: string, tabs: OpenTab[]) {
  try {
    localStorage.setItem(STORAGE_PREFIX + workspace, JSON.stringify(tabs));
  } catch {
    /* 存储满 / 不可用：忽略，标签只是不跨会话保留 */
  }
}

export function useOpenTabs(workspace: string | null, tree: TreeNode | null, selectedPath: string | null) {
  const [tabs, setTabs] = useState<OpenTab[]>([]);
  /** 当前 tabs 属于哪个工作区（切换工作区时先读入，读入前不写回，避免把空列表覆盖进新工作区） */
  const loadedFor = useRef<string | null>(null);

  // 接口节点索引：path → 节点；uuid → path
  const { byPath, pathByUuid } = useMemo(() => {
    const byPath = new Map<string, TreeNode>();
    const pathByUuid = new Map<string, string>();
    const walk = (n: TreeNode) => {
      if (n.kind === "api") {
        byPath.set(n.path, n);
        if (n.uuid) pathByUuid.set(n.uuid, n.path);
      }
      n.children?.forEach(walk);
    };
    if (tree) walk(tree);
    return { byPath, pathByUuid };
  }, [tree]);

  // 树与当前工作区一致（根节点路径 = 工作区路径）时，才可据此校正标签，避免切换工作区瞬间拿旧树误删
  const treeReady = !!tree && !!workspace && tree.path === workspace;

  // 切换工作区：读入该工作区的标签
  useEffect(() => {
    if (!workspace) {
      loadedFor.current = null;
      setTabs([]);
      return;
    }
    if (loadedFor.current === workspace) return;
    loadedFor.current = workspace;
    setTabs(load(workspace));
  }, [workspace]);

  // 树变化（重命名 / 移动 / 删除 / 同步）：按 uuid 校正路径，去掉已不存在的接口
  useEffect(() => {
    if (!treeReady) return;
    setTabs((prev) => {
      const seen = new Set<string>();
      let changed = false;
      const next: OpenTab[] = [];
      for (const tab of prev) {
        let path = tab.path;
        if (!byPath.has(path)) {
          const moved = tab.uuid ? pathByUuid.get(tab.uuid) : undefined;
          if (!moved) {
            changed = true;
            continue;
          }
          path = moved;
          changed = true;
        }
        if (seen.has(path)) {
          changed = true;
          continue;
        }
        seen.add(path);
        const uuid = byPath.get(path)?.uuid ?? tab.uuid;
        if (path !== tab.path || uuid !== tab.uuid) changed = true;
        next.push(path === tab.path && uuid === tab.uuid ? tab : { path, uuid });
      }
      return changed ? next : prev;
    });
  }, [treeReady, byPath, pathByUuid]);

  // 选中接口：没有对应标签就打开一个，插在上一个活动标签右侧
  const lastActive = useRef<string | null>(null);
  useEffect(() => {
    if (!selectedPath || !treeReady) return;
    const node = byPath.get(selectedPath);
    if (!node) return;
    setTabs((prev) => {
      if (prev.some((t) => t.path === selectedPath)) return prev;
      const at = lastActive.current ? prev.findIndex((t) => t.path === lastActive.current) : -1;
      const next = [...prev];
      next.splice(at >= 0 ? at + 1 : next.length, 0, { path: selectedPath, uuid: node.uuid });
      // 超出上限：从最左侧开始丢弃非当前的标签
      while (next.length > MAX_TABS) {
        const i = next.findIndex((t) => t.path !== selectedPath);
        if (i < 0) break;
        next.splice(i, 1);
      }
      return next;
    });
    lastActive.current = selectedPath;
  }, [selectedPath, treeReady, byPath]);

  // 写回 localStorage（仅在已读入当前工作区之后）
  useEffect(() => {
    if (workspace && loadedFor.current === workspace) save(workspace, tabs);
  }, [workspace, tabs]);

  /** 关闭若干标签（切到哪个标签由调用方决定） */
  const close = useCallback((paths: string[]) => {
    const drop = new Set(paths);
    setTabs((prev) => prev.filter((t) => !drop.has(t.path)));
  }, []);

  /** 拖动排序：把 from 移到 to 的位置 */
  const move = useCallback((from: string, to: string) => {
    setTabs((prev) => {
      const i = prev.findIndex((t) => t.path === from);
      const j = prev.findIndex((t) => t.path === to);
      if (i < 0 || j < 0 || i === j) return prev;
      const next = [...prev];
      const [item] = next.splice(i, 1);
      next.splice(j, 0, item);
      return next;
    });
  }, []);

  /** 标签对应的树节点（找不到的暂时跳过，等树校正） */
  const nodes = useMemo(
    () => tabs.map((t) => byPath.get(t.path)).filter((n): n is TreeNode => !!n),
    [tabs, byPath],
  );

  const nodeOf = useCallback((p: string) => byPath.get(p) ?? null, [byPath]);

  return { tabs, nodes, close, move, nodeOf };
}
