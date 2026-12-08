import { TreeNode } from "../types";

/** p 是否为 base 自身或位于 base 之下（兼容 / 与 \ 分隔符） */
export function within(p: string | null | undefined, base: string): boolean {
  if (!p || !p.startsWith(base)) return false;
  const c = p.charAt(base.length);
  return c === "" || c === "/" || c === "\\";
}

/**
 * 不可变地修改树中 path 对应节点的字段：只复制从根到目标的祖先链，其余子树保持原引用；
 * 字段值没有变化时原样返回整棵树。保证树节点引用稳定，左侧 memo 节点不会被整树刷新。
 */
export function patchTreeNode(node: TreeNode, path: string, patch: Partial<TreeNode>): TreeNode {
  if (node.path === path) {
    const changed = (Object.keys(patch) as (keyof TreeNode)[]).some((k) => node[k] !== patch[k]);
    return changed ? { ...node, ...patch } : node;
  }
  if (!node.children || !within(path, node.path)) return node;
  let changed = false;
  const children = node.children.map((c) => {
    const n = patchTreeNode(c, path, patch);
    if (n !== c) changed = true;
    return n;
  });
  return changed ? { ...node, children } : node;
}

/** 树里前置显示的 Method 缩写（Apifox 风格：DELETE → DEL，OPTIONS → OPT） */
export function shortMethod(method?: string): string {
  const m = (method || "GET").toUpperCase();
  if (m === "DELETE") return "DEL";
  if (m === "OPTIONS") return "OPT";
  return m;
}
