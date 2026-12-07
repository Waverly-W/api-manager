import { useEffect, useMemo, useState } from "react";
import { Modal } from "../layout/Modal";
import { FormatSelect } from "../layout/FormatSelect";
import { NodeTypeIcon } from "../layout/NodeTypeIcon";
import { Icon } from "../../components/Icon";
import { AppSettings, TreeNode, isMqProtocol, isNetProtocol, supportsNetExport } from "../../types";
import { ExportFormat } from "../../commands";
import { useT } from "../../i18n";

interface Props {
  tree: TreeNode | null;
  /** 预选路径（如右键某个节点导出） */
  preselect?: string[];
  /** 默认导出格式（来自设置） */
  defaultFormat?: ExportFormat;
  /** 当前设置（用于导出格式开关过滤） */
  settings?: AppSettings;
  onExport: (paths: string[], format: ExportFormat) => Promise<void>;
  onClose: () => void;
}

/** 收集节点子树全部路径 */
function subtreePaths(node: TreeNode, out: string[] = []): string[] {
  out.push(node.path);
  for (const c of node.children || []) subtreePaths(c, out);
  return out;
}

/** 在树中查找指定路径的节点 */
function findNode(node: TreeNode, path: string): TreeNode | null {
  if (node.path === path) return node;
  for (const c of node.children || []) {
    const r = findNode(c, path);
    if (r) return r;
  }
  return null;
}

/** 导出弹窗：勾选接口/分组（勾选分组 = 整棵子树），选择格式后导出 */
export function ExportModal({ tree, preselect, defaultFormat, settings, onExport, onClose }: Props) {
  const t = useT();
  // 格式下拉选项：必选格式始终展示，其余按设置开关过滤
  const formatOptions = useMemo(
    () =>
      (
        [
          { value: "postman", label: t("export.postman") },
          { value: "openapi", label: t("export.openapi") },
          { value: "openapi-yaml", label: t("export.openapi-yaml") },
          { value: "apifox", label: t("export.apifox") },
          { value: "apipost", label: t("export.apipost") },
          { value: "raml", label: t("export.raml") },
          { value: "wadl", label: t("export.wadl") },
          { value: "yapi", label: t("export.yapi") },
          { value: "eolink", label: t("export.eolink") },
          { value: "insomnia", label: t("export.insomnia") },
          { value: "jmeter", label: t("export.jmeter") },
          { value: "apidoc", label: t("export.apidoc") },
          { value: "apidog", label: t("export.apidog") },
          { value: "bruno", label: t("export.bruno") },
          { value: "apizza", label: t("export.apizza") },
          { value: "nei", label: t("export.nei") },
          { value: "doclever", label: t("export.doclever") },
          { value: "io-docs", label: t("export.io-docs") },
          { value: "easydoc", label: t("export.easydoc") },
          { value: "docway", label: t("export.docway") },
          { value: "hoppscotch", label: t("export.hoppscotch") },
          { value: "metersphere", label: t("export.metersphere") },
          { value: "rap2-project", label: t("export.rap2-project") },
          { value: "docsify", label: t("export.docsify") },
          { value: "mkdocs", label: t("export.mkdocs") },
          { value: "markdown", label: t("export.markdown") },
          { value: "html", label: t("export.html") },
        ] as { value: ExportFormat; label: string }[]
      ).filter((o) => settings?.exportTypes?.[o.value] !== false),
    [settings, t]
  );
  const [selected, setSelected] = useState<Set<string>>(() => {
    const s = new Set<string>();
    if (preselect?.length && tree) {
      for (const p of preselect) {
        const n = findNode(tree, p);
        // 预选的是分组 → 整棵子树全部选中，与勾选行为一致
        if (n?.kind === "folder") {
          for (const q of subtreePaths(n)) s.add(q);
        } else {
          s.add(p);
        }
      }
    }
    return s;
  });
  const [format, setFormat] = useState<ExportFormat>(defaultFormat || "postman");
  // 默认格式若被设置开关隐藏，回退到第一个可用格式
  useEffect(() => {
    if (formatOptions.length && !formatOptions.some((o) => o.value === format)) {
      setFormat(formatOptions[0].value);
    }
  }, [formatOptions, format]);
  /** 当前格式是否支持 TCP / UDP 接口（仅 HTML / Markdown / MkDocs / Docsify） */
  const netOk = supportsNetExport(format);
  /**
   * 不可勾选的节点路径：非文档类格式下的 TCP / UDP 接口，
   * 以及只包含报文接口（与空分组）的分组——它们导出后没有任何内容。
   */
  const disabledPaths = useMemo(() => {
    const s = new Set<string>();
    if (netOk || !tree) return s;
    // 返回该子树是否存在可导出（非报文）接口，顺带标记不可导出的节点
    const walk = (node: TreeNode): boolean => {
      if (node.kind === "api") {
        if (isNetProtocol(node.protocol) || isMqProtocol(node.protocol)) {
          s.add(node.path);
          return false;
        }
        return true;
      }
      let any = false;
      for (const c of node.children || []) {
        if (walk(c)) any = true;
      }
      if (!any) s.add(node.path);
      return any;
    };
    walk(tree);
    return s;
  }, [tree, netOk]);
  // 切换格式后，把已选中但已不可选的接口/分组移除
  useEffect(() => {
    if (disabledPaths.size === 0) return;
    setSelected((prev) => {
      const next = new Set([...prev].filter((p) => !disabledPaths.has(p)));
      return next.size === prev.size ? prev : next;
    });
  }, [disabledPaths]);
  const [busy, setBusy] = useState(false);
  // 折叠状态：默认全部展开，点击箭头折叠/展开分组
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set());

  const allPaths = useMemo(() => (tree ? subtreePaths(tree) : []), [tree]);
  /** 可勾选的路径（排除不支持当前格式的 TCP / UDP 接口） */
  const selectablePaths = useMemo(
    () => allPaths.filter((p) => !disabledPaths.has(p)),
    [allPaths, disabledPaths]
  );

  const allSelected = selectablePaths.length > 0 && selectablePaths.every((p) => selected.has(p));

  const toggleNode = (node: TreeNode, on: boolean) => {
    setSelected((prev) => {
      const next = new Set(prev);
      for (const p of subtreePaths(node)) {
        if (on) {
          if (!disabledPaths.has(p)) next.add(p);
        } else next.delete(p);
      }
      return next;
    });
  };

  const toggleAll = () => {
    setSelected((prev) => {
      if (allSelected) {
        const next = new Set(prev);
        for (const p of allPaths) next.delete(p);
        return next;
      }
      return new Set(selectablePaths);
    });
  };

  const toggleFold = (path: string) => {
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  };

  const renderNode = (node: TreeNode, depth: number, inheritedDep?: boolean) => {
    const isFolder = node.kind === "folder";
    const checked = selected.has(node.path);
    const kids = node.children || [];
    const isCollapsed = collapsed.has(node.path);
    // 分组废弃会继承到其下所有接口/子分组（与侧栏行为一致）
    const isDeprecated = node.deprecated === true || inheritedDep === true;
    // 非文档类格式不支持 TCP / UDP 接口：接口（及只含报文接口的分组）置灰不可选
    const locked = disabledPaths.has(node.path);
    return (
      <div key={node.path}>
        <div
          className={`export-row${isDeprecated ? " deprecated" : ""}${locked ? " export-row-locked" : ""}`}
          style={{ paddingLeft: 8 + depth * 20 }}
          title={locked ? t("export.netUnsupported") : undefined}
          onClick={() => {
            if (locked) return;
            toggleNode(node, !checked);
          }}
        >
          {isFolder ? (
            <button
              className={`export-fold ${isCollapsed ? "collapsed" : ""}`}
              onClick={(e) => {
                e.stopPropagation();
                toggleFold(node.path);
              }}
              title={isCollapsed ? t("common.expand") : t("common.collapse")}
              aria-label={isCollapsed ? t("common.expand") : t("common.collapse")}
            >
              <Icon name="caretRight" />
            </button>
          ) : (
            <span className="export-fold export-fold-empty" />
          )}
          <input
            type="checkbox"
            checked={locked ? false : checked}
            disabled={locked}
            onChange={(e) => toggleNode(node, e.target.checked)}
            onClick={(e) => e.stopPropagation()}
          />
          <span className={`export-row-icon ${isFolder ? "folder" : ""}`}>
            {isFolder ? <Icon name="folder" /> : <NodeTypeIcon protocol={node.protocol} mqType={node.mqType} />}
          </span>
          <span className={`export-row-name${isDeprecated ? " deprecated" : ""}`}>
            {node.name}
            {!isFolder && node.method && <em className="export-row-method">{node.method}</em>}
          </span>
          {isDeprecated && <span className="export-dep-badge">{t("sidebar.deprecated")}</span>}
          {locked && (
            <span className="export-lock-badge" title={t("export.netUnsupported")}>
              <Icon name="lock" />
            </span>
          )}
          {isFolder && (
            <span className="export-row-count">
              {node.apiCount != null ? `${node.apiCount} ${t("export.apis")}` : ""}
            </span>
          )}
        </div>
        {isFolder &&
          !isCollapsed &&
          kids.map((c) => renderNode(c, depth + 1, isDeprecated))}
      </div>
    );
  };

  const doExport = async () => {
    if (busy || selected.size === 0) return;
    setBusy(true);
    try {
      // 只提交未被其他已选路径覆盖的顶层路径：勾选分组 = 整棵子树，
      // 嵌套分组/文件的路径由后端递归收集，避免同一接口重复导出
      const tops = [...selected].filter((p) => ![...selected].some((o) => o !== p && p.startsWith(o + "/")));
      await onExport(tops, format);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      title={t("export.title")}
      onClose={onClose}
      className="export-modal"
      footer={
        <>
          <span className="export-tip">{t("export.selected", { count: selected.size })}</span>
          <button className="btn" onClick={onClose}>
            {t("common.cancel")}
          </button>
          <button className="btn primary" disabled={busy || selected.size === 0} onClick={() => void doExport()}>
            {busy ? t("export.busy") : t("export.export")}
          </button>
        </>
      }
    >
      <div className="export-body" onContextMenu={(e) => e.preventDefault()}>
        <div className="export-format-row">
        <span className="export-format-label">{t("export.format")}</span>
        <FormatSelect
          className="export-format-select"
          value={format}
          options={formatOptions}
          onChange={(v) => setFormat(v)}
        />
      </div>
      <div className="export-tree-head">
        <label className="export-all">
          <input type="checkbox" checked={allSelected} onChange={toggleAll} />
          {t("common.selectAll")}
        </label>
        <button className="btn-link" onClick={() => setSelected(new Set())}>
          {t("common.clear")}
        </button>
      </div>
      {!netOk && disabledPaths.size > 0 && <div className="export-net-tip"><Icon name="lock" /> {t("export.netHint")}</div>}
      <div className="export-tree">{tree ? renderNode(tree, 0) : <div className="doc-empty">{t("export.noData")}</div>}</div>
      </div>
    </Modal>
  );
}
