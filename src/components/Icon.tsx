/**
 * 统一图标组件（IconPark 线性图标，https://github.com/bytedance/IconPark）。
 *
 * 规范见 docs/ui-spec.md「图标」一节：
 * - 业务代码只用 <Icon name="..." />，不直接引用 @icon-park/react，也不再使用 emoji 作图标；
 * - 按语义命名（delete / save / folder ...），换图标只改这里的映射；
 * - 逐个深路径引入，只打包用到的图标（@icon-park/react 入口会引入全部 2600+ 图标）；
 * - 颜色随 currentColor，尺寸默认 1em（跟随字号），可用 size 覆盖。
 */
import { memo, type CSSProperties } from "react";
import FolderClose from "@icon-park/react/es/icons/FolderClose";
import FolderOpen from "@icon-park/react/es/icons/FolderOpen";
import FolderPlus from "@icon-park/react/es/icons/FolderPlus";
import DocDetail from "@icon-park/react/es/icons/DocDetail";
import FileText from "@icon-park/react/es/icons/FileText";
import FileCode from "@icon-park/react/es/icons/FileCode";
import Notes from "@icon-park/react/es/icons/Notes";
import Copy from "@icon-park/react/es/icons/Copy";
import Clipboard from "@icon-park/react/es/icons/Clipboard";
import Delete from "@icon-park/react/es/icons/Delete";
import Save from "@icon-park/react/es/icons/Save";
import Close from "@icon-park/react/es/icons/Close";
import CloseSmall from "@icon-park/react/es/icons/CloseSmall";
import Edit from "@icon-park/react/es/icons/Edit";
import EditTwo from "@icon-park/react/es/icons/EditTwo";
import Api from "@icon-park/react/es/icons/Api";
import Earth from "@icon-park/react/es/icons/Earth";
import Translate from "@icon-park/react/es/icons/Translate";
import Check from "@icon-park/react/es/icons/Check";
import CheckOne from "@icon-park/react/es/icons/CheckOne";
import CloseOne from "@icon-park/react/es/icons/CloseOne";
import PlayOne from "@icon-park/react/es/icons/PlayOne";
import Right from "@icon-park/react/es/icons/Right";
import Down from "@icon-park/react/es/icons/Down";
import Up from "@icon-park/react/es/icons/Up";
import Left from "@icon-park/react/es/icons/Left";
import RightOne from "@icon-park/react/es/icons/RightOne";
import DownOne from "@icon-park/react/es/icons/DownOne";
import Attention from "@icon-park/react/es/icons/Attention";
import Info from "@icon-park/react/es/icons/Info";
import Help from "@icon-park/react/es/icons/Help";
import Tips from "@icon-park/react/es/icons/Tips";
import ChartHistogram from "@icon-park/react/es/icons/ChartHistogram";
import Forbid from "@icon-park/react/es/icons/Forbid";
import Star from "@icon-park/react/es/icons/Star";
import Download from "@icon-park/react/es/icons/Download";
import Upload from "@icon-park/react/es/icons/Upload";
import Export from "@icon-park/react/es/icons/Export";
import Refresh from "@icon-park/react/es/icons/Refresh";
import Redo from "@icon-park/react/es/icons/Redo";
import Undo from "@icon-park/react/es/icons/Undo";
import Experiment from "@icon-park/react/es/icons/Experiment";
import Hourglass from "@icon-park/react/es/icons/Hourglass";
import LoadingFour from "@icon-park/react/es/icons/LoadingFour";
import Layers from "@icon-park/react/es/icons/Layers";
import History from "@icon-park/react/es/icons/History";
import Time from "@icon-park/react/es/icons/Time";
import Lightning from "@icon-park/react/es/icons/Lightning";
import Moon from "@icon-park/react/es/icons/Moon";
import Sun from "@icon-park/react/es/icons/Sun";
import Computer from "@icon-park/react/es/icons/Computer";
import Search from "@icon-park/react/es/icons/Search";
import Filter from "@icon-park/react/es/icons/Filter";
import Cube from "@icon-park/react/es/icons/Cube";
import Data from "@icon-park/react/es/icons/Data";
import MagicWand from "@icon-park/react/es/icons/MagicWand";
import Setting from "@icon-park/react/es/icons/Setting";
import Lock from "@icon-park/react/es/icons/Lock";
import Transfer from "@icon-park/react/es/icons/Transfer";
import PreviewOpen from "@icon-park/react/es/icons/PreviewOpen";
import Puzzle from "@icon-park/react/es/icons/Puzzle";
import Github from "@icon-park/react/es/icons/Github";
import Bug from "@icon-park/react/es/icons/Bug";
import Tool from "@icon-park/react/es/icons/Tool";
import Platte from "@icon-park/react/es/icons/Platte";
import Shield from "@icon-park/react/es/icons/Shield";
import Code from "@icon-park/react/es/icons/Code";
import ListTwo from "@icon-park/react/es/icons/ListTwo";
import Keyboard from "@icon-park/react/es/icons/Keyboard";
import Send from "@icon-park/react/es/icons/Send";
import ArrowUp from "@icon-park/react/es/icons/ArrowUp";
import ArrowDown from "@icon-park/react/es/icons/ArrowDown";
import Share from "@icon-park/react/es/icons/Share";
import Plus from "@icon-park/react/es/icons/Plus";
import Minus from "@icon-park/react/es/icons/Minus";
import More from "@icon-park/react/es/icons/More";
import Link from "@icon-park/react/es/icons/Link";
import Drag from "@icon-park/react/es/icons/Drag";
import ExpandDownOne from "@icon-park/react/es/icons/ExpandDownOne";
import FoldUpOne from "@icon-park/react/es/icons/FoldUpOne";
import Fireworks from "@icon-park/react/es/icons/Fireworks";
import Gift from "@icon-park/react/es/icons/Gift";
import Like from "@icon-park/react/es/icons/Like";
import Rocket from "@icon-park/react/es/icons/Rocket";
import Remind from "@icon-park/react/es/icons/Remind";
import Inbox from "@icon-park/react/es/icons/Inbox";
import TableFile from "@icon-park/react/es/icons/TableFile";
import BranchOne from "@icon-park/react/es/icons/BranchOne";
import Connection from "@icon-park/react/es/icons/Connection";

const ICONS = {
  folder: FolderClose,
  folderOpen: FolderOpen,
  folderPlus: FolderPlus,
  doc: DocDetail,
  file: FileText,
  fileCode: FileCode,
  notes: Notes,
  copy: Copy,
  paste: Clipboard,
  delete: Delete,
  save: Save,
  close: Close,
  closeSmall: CloseSmall,
  edit: Edit,
  editInfo: EditTwo,
  api: Api,
  earth: Earth,
  translate: Translate,
  check: Check,
  success: CheckOne,
  error: CloseOne,
  play: PlayOne,
  chevronRight: Right,
  chevronDown: Down,
  chevronUp: Up,
  chevronLeft: Left,
  caretRight: RightOne,
  caretDown: DownOne,
  warning: Attention,
  info: Info,
  help: Help,
  tips: Tips,
  chart: ChartHistogram,
  forbid: Forbid,
  star: Star,
  download: Download,
  upload: Upload,
  export: Export,
  refresh: Refresh,
  redo: Redo,
  undo: Undo,
  experiment: Experiment,
  hourglass: Hourglass,
  loading: LoadingFour,
  layers: Layers,
  history: History,
  time: Time,
  lightning: Lightning,
  moon: Moon,
  sun: Sun,
  computer: Computer,
  search: Search,
  filter: Filter,
  cube: Cube,
  database: Data,
  magic: MagicWand,
  setting: Setting,
  lock: Lock,
  diff: Transfer,
  preview: PreviewOpen,
  puzzle: Puzzle,
  github: Github,
  bug: Bug,
  tool: Tool,
  palette: Platte,
  shield: Shield,
  code: Code,
  list: ListTwo,
  keyboard: Keyboard,
  send: Send,
  arrowUp: ArrowUp,
  arrowDown: ArrowDown,
  external: Share,
  plus: Plus,
  minus: Minus,
  more: More,
  link: Link,
  drag: Drag,
  expandAll: ExpandDownOne,
  collapseAll: FoldUpOne,
  fireworks: Fireworks,
  gift: Gift,
  like: Like,
  rocket: Rocket,
  remind: Remind,
  inbox: Inbox,
  table: TableFile,
  branch: BranchOne,
  connection: Connection,
} as const;

export type IconName = keyof typeof ICONS;

export interface IconProps {
  name: IconName;
  /** 尺寸（px 或 CSS 长度），默认 1em 跟随字号；常用 12 / 14 / 16 / 20 */
  size?: number | string;
  /** outline 线性（默认） / filled 实心（已收藏、选中等强调态） */
  theme?: "outline" | "filled";
  /** 线宽，默认 3.5（48 网格），小于 14px 的图标可用 4 保证清晰 */
  strokeWidth?: number;
  /** 旋转动画（加载中） */
  spin?: boolean;
  className?: string;
  style?: CSSProperties;
  /** 有 title 时作为可读图标（role=img），否则 aria-hidden */
  title?: string;
}

/** memo：图标 props 基本都是原始值，父组件重渲染时可直接跳过（树、表格里图标数量很多） */
export const Icon = memo(function Icon({ name, size = "1em", theme = "outline", strokeWidth = 3.5, spin, className, style, title }: IconProps) {
  const C = ICONS[name];
  return (
    <C
      size={size}
      theme={theme}
      strokeWidth={strokeWidth}
      spin={spin}
      className={className}
      style={style}
      title={title}
      role={title ? "img" : undefined}
      aria-hidden={title ? undefined : true}
    />
  );
});
