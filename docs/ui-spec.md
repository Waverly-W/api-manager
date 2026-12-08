# API Manager UI 规范

> 适用范围：`src/` 下全部前端界面（React + 纯 CSS）。
> 实现文件：令牌 `src/styles/tokens.css`、基础层 `src/styles/base.css`、组件层 `src/styles/components.css`、图标 `src/components/Icon.tsx`。
> 目标：**外观统一**（同类元素长得一样，深浅色主题都好看）与**性能优先**（少重绘、少重排、少打包体积）。

---

## 1. 设计原则

| 原则 | 含义 | 落地方式 |
| --- | --- | --- |
| 令牌唯一 | 颜色、字号、间距、圆角、阴影、层级、动效只能取自令牌 | 模块 CSS 里不写裸色值（`#xxx` / `rgba()`）和不在刻度表里的数值 |
| 组件复用 | 按钮、输入框、页签、菜单、弹窗外壳、徽标只定义一次 | 模块 CSS 只写布局与特例，不重新定义原语外观 |
| 图标统一 | 全部图标用 IconPark 线性 SVG，禁止 emoji 当图标 | `<Icon name="..." />` |
| 信息层级 | 主文字 / 次要 / 提示三级，强调色只给「当前」与「主操作」 | `--text` / `--text-dim` / `--text-faint`，`--accent` |
| 安静的界面 | 工具类应用以内容为主：弱边框、少阴影、少动画 | 阴影只用于浮层；动画只用于出现/消失与状态切换 |
| 性能优先 | 动画只动 `transform` / `opacity`；过渡只列具体属性 | 见第 7 节 |

---

## 2. 颜色

深色为默认主题，浅色主题在 `:root[data-theme="light"]` 中只覆盖颜色类令牌（字号、间距等不变）。

### 2.1 背景层级（由底到上）

| 令牌 | 用途 |
| --- | --- |
| `--bg-deep` | 落地页顶栏、侧栏底部工具条、内容区底栏等外框 |
| `--bg-sidebar` | 左侧栏 |
| `--bg` | 主工作区 |
| `--bg-panel` | 卡片、弹窗、面板、默认按钮 |
| `--bg-elevated` | 右键菜单、下拉浮层 |
| `--bg-input` | 输入框、下拉框、文本域 |
| `--bg-code` | 代码 / 只读预览块 |
| `--bg-hover` / `--bg-active` | 悬停 / 选中、按下 |
| `--bg-mask` | 弹窗遮罩 |

### 2.2 边框与文字

| 令牌 | 用途 |
| --- | --- |
| `--border-subtle` | 表格行分隔等弱分隔 |
| `--border` | 默认边框、分割线 |
| `--border-light` | 强调边框（悬停、浮层外框） |
| `--text` | 主文字 |
| `--text-dim` | 次要文字、表单标签、未选中页签 |
| `--text-faint` | 提示、占位符、说明 |
| `--text-disabled` | 禁用、空状态插图 |
| `--text-on-accent` | 强调色背景上的文字 |

### 2.3 强调色与状态色

| 令牌 | 用途 |
| --- | --- |
| `--accent` / `--accent-hover` / `--accent-active` | 主按钮、选中指示条、焦点边框（视觉参照 Apifox：紫色 `#9373ee`） |
| `--accent-text` | 链接、强调文字（比 `--accent` 亮，保证深色背景可读） |
| `--accent-soft` | 选中行 / 菜单悬停 / 激活图标按钮的浅底 |
| `--accent-border` | 强调描边（焦点轮廓、选中卡片） |
| `--bg-selected` | 树 / 列表选中行的实色底（中性灰紫，文字保持 `--text`） |
| `--focus-ring` | 输入框聚焦外发光（`box-shadow` 值） |
| `--ok` `--warn` `--err` `--info` | 状态实色：图标、文字、圆点 |
| `--ok-soft` `--warn-soft` `--err-soft` `--info-soft` | 状态浅底：徽标、提示条背景 |
| `--method-*` | HTTP 方法色（get/post/put/delete/patch/head/options） |
| `--syntax-*` | JSON / XML 高亮（key/string/number/boolean/null） |
| `--diff-*` | 版本对比（沿用旧语义：add=红，del=绿） |

### 2.4 旧值 → 令牌对照（重写模块 CSS 时使用）

| 旧写法 | 改为 |
| --- | --- |
| `#4f9cf9`、`#58a6ff` 一类亮蓝文字 | `var(--accent-text)` |
| `rgba(88,166,255,.06~.15)`、`rgba(46,89,167,.12~.15)`、`rgba(59,130,246,.12)` | `var(--accent-soft)` |
| `rgba(88,166,255,.25~.45)`、`rgba(79,156,249,.35)` 描边 | `var(--accent-border)` |
| `#fff` / `#ffffff`（强调底上的字） | `var(--text-on-accent)` |
| `#e5484d`、`#f85149`、`#e05d5d`、`#f44336`、`var(--danger, …)` | `var(--err)` |
| `rgba(242,109,109,.12)`、`rgba(224,93,93,.12)` | `var(--err-soft)` |
| `#37b26c`、`#2ea86f`、`#2e9e5b`、`#2ec27e` | `var(--ok)`；浅底 `var(--ok-soft)` |
| `#f59e0b`、`#e5a50a`、`#d9884a` | `var(--warn)`；浅底 `var(--warn-soft)` |
| `rgba(0,0,0,.45~.6)` 遮罩 | `var(--bg-mask)` |
| `rgba(128,128,128,.25~.35)` 分隔 / 弱底 | `var(--border)` 或 `var(--bg-active)` |
| `#1e1e1e`、代码块背景 | `var(--bg-code)` |
| `#3c3f45`（滚动条 / 开关底） | `var(--scrollbar)` / `var(--border-light)` |
| `var(--mono)` | `var(--font-mono)` |
| `var(--danger)` / `var(--fg)` / `var(--text-secondary)` / `var(--bg-card)` / `var(--font-base)` | `var(--err)` / `var(--text)` / `var(--text-dim)` / `var(--bg-panel)` / `var(--font-ui)` |

例外：品牌色（第三方 Logo、语言图标、徽章）、彩蛋（含 `easteregg.ts` 的 🐸 文字）、Diff 色板可保留原色值，但需注释说明。

---

## 3. 字体与排版

| 令牌 | 值 | 用途 |
| --- | --- | --- |
| `--fs-2xs` | 10px | 方法标签、徽标、计数 |
| `--fs-xs` | 11px | 辅助说明、表头、小按钮 |
| `--fs-sm` | 12px | 控件、表格、菜单、次要正文 |
| `--fs-base` | 13px | 正文（body 默认）、弹窗输入框 |
| `--fs-md` | 14px | 弹窗标题、分区标题 |
| `--fs-lg` | 16px | 页面标题 |
| `--fs-xl` | 20px | 统计大数字、欢迎页副标题 |
| `--fs-2xl` | 28px | 落地页主标题 |

旧值换算：`9px/10px/10.5px → --fs-2xs`，`11px/11.5px → --fs-xs`，`12px/12.5px → --fs-sm`，`13px/13.5px → --fs-base`，`14px/15px → --fs-md`，`16px/17px → --fs-lg`，`20~24px → --fs-xl`，`26px 以上 → --fs-2xl`（超大装饰数字可保留具体值）。

- 字体：界面 `--font-ui`，代码 / URL / 路径 / 字段名 `--font-mono`。
- 行高：`--lh-tight`（1.25，标题/单行控件）、`--lh`（1.5，正文）、`--lh-relaxed`（1.7，长文本/文档）。
- 字重：`--fw-regular` 400 正文，`--fw-medium` 500 控件/页签，`--fw-semibold` 600 标题/选中/主按钮，`--fw-bold` 700 仅 Logo 与大数字。
- 数字列（耗时、大小、计数）加 `font-variant-numeric: tabular-nums`。

---

## 4. 间距、圆角、尺寸

### 4.1 间距（4px 栅格）

| 令牌 | 值 | 典型用途 |
| --- | --- | --- |
| `--sp-0` | 2px | 极紧凑（徽标内边距、图标与角标） |
| `--sp-1` | 4px | 图标与文字、行内小间隙 |
| `--sp-2` | 6px | 按钮内图标间距、标签与输入框 |
| `--sp-3` | 8px | 控件之间、菜单项内边距 |
| `--sp-4` | 12px | 面板内边距、按钮水平内边距 |
| `--sp-5` | 16px | 区块间距、弹窗内容上下 |
| `--sp-6` | 20px | 弹窗左右内边距 |
| `--sp-7` | 24px | 大区块 |
| `--sp-8` | 32px | 空状态、落地页 |
| `--sp-9` | 48px | 落地页大留白 |

旧值就近取整：`3px→--sp-0/--sp-1`，`5px→--sp-1`，`7px→--sp-2`，`9~10px→--sp-3`，`14px→--sp-4`，`18px→--sp-5`。布局固定尺寸（侧栏宽、列宽、图标宽高）不属于间距，可写具体值。

### 4.2 圆角

| 令牌 | 值 | 用途 |
| --- | --- | --- |
| `--radius-xs` | 3px | 徽标、方法标签、kbd 内部 |
| `--radius-sm` | 4px | 小按钮、表格内输入框、菜单项 |
| `--radius` | 6px | 按钮、输入框（默认） |
| `--radius-lg` | 8px | 卡片、菜单、面板、下拉浮层 |
| `--radius-xl` | 12px | 弹窗 |
| `--radius-full` | 999px | 胶囊、开关、圆点、计数 |

旧值：`1~3px→--radius-xs`，`4~5px→--radius-sm`，`6px→--radius`，`8~10px→--radius-lg`，`12~14px→--radius-xl`，`20px/999px/9px 胶囊→--radius-full`，`50%` 圆形保留。

### 4.3 控件高度与图标尺寸

| 令牌 | 值 | 用途 |
| --- | --- | --- |
| `--control-h-sm` | 24px | 小按钮、表格行内控件 |
| `--control-h` | 30px | 默认按钮、输入框、下拉 |
| `--control-h-lg` | 34px | 弹窗输入框、URL 栏、发送按钮 |
| `--icon-xs` / `--icon-sm` / `--icon-md` / `--icon-lg` / `--icon-xl` | 12 / 14 / 16 / 20 / 40px | 行内小图标 / 按钮内 / 工具栏 / 标题 / 空状态 |

同一行内的按钮、输入框、下拉高度必须一致（都用 `--control-h` 或都用 `--control-h-lg`）。

---

## 5. 阴影、层级、动效

### 5.1 阴影
只有「浮在页面上方」的东西才有阴影：`--shadow-sm`（开关滑块等微小凸起）、`--shadow-md`（菜单、下拉、气泡、Toast）、`--shadow-lg`（弹窗）。面板、卡片、按钮不加阴影，用边框分层。

### 5.2 层级（z-index）

| 令牌 | 值 | 用途 |
| --- | --- | --- |
| `--z-sticky` | 5 | 吸顶表头、拖拽分隔条 |
| `--z-dropdown` | 60 | 页面内下拉（最近目录等） |
| `--z-modal` | 100 | 弹窗遮罩 |
| `--z-modal-nested` | 150 | 弹窗上再弹出的弹窗 / 遮罩（导入对象、导出 loading、`.modal-mask-top`） |
| `--z-menu` | 200 | 右键菜单、弹出菜单、自定义下拉浮层（需盖住弹窗） |
| `--z-toast` | 1000 | Toast、通知气泡 |
| `--z-overlay` | 99998 | 全屏转场 |

1~3 这类组件内部的局部层级可保留数字。

### 5.3 动效

| 令牌 | 值 | 用途 |
| --- | --- | --- |
| `--dur-fast` | 120ms | 悬停颜色变化 |
| `--dur` | 160ms | 弹窗/菜单出现、开关、页签指示条 |
| `--dur-slow` | 240ms | 大面积淡入淡出、转场 |
| `--ease` | 标准曲线 | 颜色过渡 |
| `--ease-out` | 减速曲线 | 位移 / 缩放进入 |

---

## 6. 组件

全部定义在 `src/styles/components.css`，模块中直接使用类名，**不要在模块 CSS 里重新定义它们的外观**（可以在特定容器下调整布局，如 `margin-left: auto`）。

| 组件 | 类名 | 说明 |
| --- | --- | --- |
| 按钮 | `.btn` + `.primary` / `.danger` / `.ghost` / `.small`（或 `.btn-sm`）/ `.icon-only` | 每个视图最多一个 `.primary`；危险操作 `.danger`；图标 + 文字用 `<Icon/>` 放在文字前 |
| 链接按钮 | `.btn-link` | 文字型次要操作 |
| 图标按钮 | `.icon-btn`（`.active` / `.danger`） | 28×28，必须有 `title` 与 `aria-label` |
| 输入 | `.input` / `.select` / `.textarea`（`.mono`） | 聚焦：强调色边框 + `--focus-ring`；弹窗 `.modal-body` 内的原生输入框自动套用 |
| 开关 | `.switch`（`.on`） | 32×18 |
| 页签 | `.tabs` > `.tab`（`.active`），计数用 `.count` | 下划线指示条用 `transform: scaleX` 动画 |
| 计数 / 圆点 | `.count`、`.dot` | `.dot` 替代 `●` 字符，颜色由 `color` 决定 |
| 徽标 | `.badge`（`.ok` / `.warn` / `.err` / `.info` / `.accent`） | 状态标签 |
| 快捷键 | `.kbd` | |
| 菜单 | `.node-ctx-menu` > `button`（`.danger`）、`.node-ctx-sep`、`.menu-mask` | 菜单项 = `<Icon/>` + 文字；危险项放最后并用分隔线隔开 |
| 弹窗 | `<Modal title icon onClose footer>` → `.modal-mask` / `.modal` / `.modal-head` / `.modal-body` / `.modal-foot` | 标题图标用 `icon` 属性，**不要**把 emoji/图标拼进 `title` 字符串；底部按钮右对齐，主按钮在最右 |
| 空状态 | `.empty-state`（或旧的 `.big` 容器内放 `<Icon size={40}/>`） | 图标 `--icon-xl` + `--text-disabled`，一句说明 |
| 加载 | `.spinner` 或 `<Icon name="loading" spin />` | |

### 6.1 交互状态

| 状态 | 表现 |
| --- | --- |
| 悬停 | 背景 `--bg-hover`，边框 `--border-light`，文字提升一级（faint→dim→text） |
| 按下 / 选中 | 背景 `--bg-active` 或 `--accent-soft`；列表选中项可加 2px 强调色左边条 |
| 聚焦（键盘） | `:focus-visible` 轮廓 `--accent-border`；输入框为边框 + `--focus-ring` |
| 禁用 | `opacity: .45` + `cursor: not-allowed`，不再响应悬停 |
| 错误 | 边框 / 文字 `--err`，提示条 `--err-soft` 底 |

---

## 7. 性能规则

1. **过渡只列具体属性**：`transition: background-color …, color …`；禁止 `transition: all`。
2. **动画只动合成层属性**：`transform`、`opacity`。不对 `width/height/top/left/box-shadow/filter` 做动画（进度条宽度等确有必要者除外，需注释）。
3. **不用 `backdrop-filter`、大面积 `filter: blur`**：遮罩用半透明纯色 `--bg-mask`。
4. **无限循环动画**只允许出现在小元素（加载圈、更新角标）上，且只动 `transform/opacity`。
5. **长列表行**（接口树、历史、对象树）不加阴影、不加渐变；悬停只改背景色。
6. **选择器保持扁平**：两到三层类选择器为宜，不用通配后代（`.x *`）与 `:has()` 做大范围匹配。
7. **图标按需打包**：`Icon.tsx` 逐个深路径引入 `@icon-park/react/es/icons/Xxx`，禁止 `import { Xxx } from "@icon-park/react"`（入口包含 2600+ 图标，开发期预构建与类型检查都会变慢）。
8. **内联样式**只用于动态值（宽度、位置、颜色变量），静态外观写进 CSS。
9. **非首屏视图按需加载**：弹窗、对象管理、请求历史、生成记录等用 `React.lazy` 分包；懒加载组件必须包在**就近的** `<Suspense fallback={null}>` 里，避免触发 `App` 顶层的整页 fallback。
10. **分包缓存**：`vite.config.ts` 的 `manualChunks` 把 IconPark 单独打成 `icons` 块，增删图标不影响 `react-vendor` 的缓存。

---

## 8. 图标

- 来源：[IconPark](https://github.com/bytedance/IconPark)（`@icon-park/react`），线性风格（outline），线宽 3.5（48 网格），端点圆角。
- 用法：`import { Icon } from "src/components/Icon"` → `<Icon name="delete" />`。尺寸默认 `1em`（随字号），需要时 `size={14|16|20|40}`；颜色继承 `currentColor`；`theme="filled"` 用于「已收藏」等强调态；`spin` 用于加载中。
- 语义名：业务里只写语义名（`delete`、`folder`、`save`…），映射集中在 `Icon.tsx` 的 `ICONS` 表，换图标只改一处。新增图标先查 IconPark 官网确认名称，再加到表里。
- 纯装饰图标保持 `aria-hidden`；只有图标没有文字的按钮必须有 `title` + `aria-label`。
- 不属于「图标」、保持原样的：第三方品牌 Logo（协议 / MQ / 导入来源 / 代码语言 PNG）、文本中的箭头 `→`、省略号 `…`、快捷键标签 `↑ ↓ ← →`。

### 8.1 emoji → 图标对照表

| emoji / 符号 | `name` | 场景 |
| --- | --- | --- |
| 📁 | `folder` | 分组、工作目录、新建分组用 `folderPlus` |
| 📂 | `folderOpen` | 打开目录、选择目录 |
| 📄 📑 | `doc` / `layers` | 文档、接口文档 / 版本信息 |
| 📝 | `notes` | Markdown |
| 📋 | `copy`（复制）/ `paste`（粘贴） | |
| 🗑 | `delete` | |
| 💾 | `save` | |
| ✕ × | `close` | 关闭、移除 |
| ✎ ✏ | `edit`（编辑/重命名）/ `editInfo`（编辑信息） | |
| 🌐 | `api`（新建接口）/ `earth`（URL、HTTP）/ `translate`（语言） | |
| ✓ ✔ | `check` | |
| ✅ | `success` | 成功、取消废弃 |
| ❌ | `error` | 失败 |
| ▶（运行） | `play` | 测试运行 |
| ▶ ▸（折叠箭头） | `caretRight`（配合旋转 90° 表示展开） | 树节点 |
| ▾ | `chevronDown` | 下拉箭头 |
| ⚠ | `warning` | |
| 💡 | `tips` | 提示 |
| 📊 | `chart` | 统计 |
| 🚫 | `forbid` | 废弃 |
| ⭐ ★ ☆ | `star`（已收藏用 `theme="filled"`） | |
| ⬇ | `download` | 应用示例、导出全部 |
| 📤 📥 | `export` / `download` | 导出 / 导入 |
| 🔄 🔁 | `refresh` / `redo` | 刷新 / 重新生成 |
| ↺ | `undo` | 恢复默认 |
| ↑ ↓（按钮） | `arrowUp` / `arrowDown` | 上移 / 下移 |
| ↗ | `external` | 外部链接 |
| 🧪 | `experiment` | Mock 测试、示例空状态 |
| ⏳ | `loading`（`spin`） | 进行中 |
| 📡 | `send` | 响应面板空状态 |
| ⚡ | `lightning` | 即时生效、快速生成 |
| ⚙ | `magic` | 生成数据 |
| 🔍 | `search` | |
| 🗂 ▦ 🧩 | `cube` / `table` / `puzzle` | 对象管理 / 对象 / 对象引用 |
| 🗄 | `database` | DDL |
| 👁 | `preview` | 预览 |
| ⇄ | `diff` | 版本对比 |
| 🔒 | `lock` | |
| 🕘 | `history` | 最近打开 |
| 🌙 ☀ 🖥 | `moon` / `sun` / `computer` | 显示模式 |
| 🎨 📦 🛡 💻 🧾 ⌨ | `palette` / `layers` / `shield` / `code` / `list` / `keyboard` | 设置导航 |
| 🐛 🛠 | `bug` / `tool` | 关于页 |
| 🎉 ✨ 🎊 等 | `fireworks` / `gift` / `rocket` / `star` / `like` | 更新提示、彩蛋 |
| ● | `.dot` 元素 | 状态点 |

---

## 9. 布局约定

| 区域 | 规范 |
| --- | --- |
| 顶栏 | 仅落地页有（高 44px，`--bg-deep`，Logo + 标语）；打开工作区后**无顶栏**：项目切换在侧栏标题右侧，环境 / 刷新在标签页行最右，Mock 开关与新版本角标在右下角底栏 |
| 侧栏 | `--bg-sidebar`；顶部「接口管理」标题（右侧 `.ws-switcher` 项目切换，只显示项目名，下拉切换最近项目 / 打开其他目录）+ 搜索行（最右紫色实心「+」）；树节点行高 30px、字号 `--fs-md`；HTTP 接口 Method 缩写前置（固定 40px 宽，方法色粗体，无底色），其他协议用图标；分组计数为名称后的灰色「(n)」；选中行 `--bg-selected` 底；底部工具条 `--bg-deep`，`.icon-btn` 排列 |
| 多标签页 | 编辑区顶部 `.open-tabs`，高 40px：Method 缩写 + 接口名（最宽 220px 省略），活动标签正文色 + 底部 2px 紫色条；未保存显示紫色圆点，悬停换成关闭按钮；右键「关闭 / 关闭其他 / 关闭右侧 / 关闭全部」，中键关闭，可拖动排序；按工作区存 localStorage；行最右 `.env-bar`（环境下拉 / 环境变量 / 环境管理 / 刷新），没有标签时整行仍显示 |
| 内容区底栏 | `.app-footer`，与侧栏底部工具条同高（37px）同色、连成一条；右下角新版本角标 + Mock 开关（`.switch.small`）、状态、复制地址；两者都不显示时不渲染 |
| 编辑区 | `--bg`；Method 下拉与 URL 合成一个 `.url-bar` 输入框（高 `--control-h-lg`，Method 用方法色）；页签 `.tabs` 字号 `--fs-md`，选中为紫色文字 + 下划线；Body 类型为胶囊，选中紫色实心；内容区内边距 `--sp-4 --sp-5` |
| 响应区 | 头部高 40px：左侧 Body / Header 页签，右侧状态码 `.status-badge`、耗时、大小；格式切换用 `.view-seg` 分段按钮；正文代码块 `--bg-code` + `--font-mono` |
| 弹窗 | 宽度 460（默认）/ 640（中）/ 980（宽）/ 90vw（设置）；内边距 `--sp-5 --sp-6`；底部按钮右对齐 |
| 表格 | 表头 `--fs-xs` + `--text-faint`，行高 ≥ 32px，行分隔 `--border-subtle`，悬停 `--bg-hover` |

---

## 10. 提交前检查清单

- [ ] 新增 / 修改的 CSS 中没有裸色值（品牌色、彩蛋、Diff 除外并已注释）。
- [ ] 字号、间距、圆角、阴影、层级、动效都来自令牌。
- [ ] 没有重新定义 `.btn` / `.icon-btn` / `.tab` / `.modal-*` / `.node-ctx-menu` 等原语外观。
- [ ] 没有 emoji 图标；新图标已加入 `Icon.tsx` 映射。
- [ ] 只有图标的按钮有 `title` 与 `aria-label`。
- [ ] 没有 `transition: all`、`backdrop-filter`，动画只动 `transform/opacity`。
- [ ] 深色、浅色两种主题都检查过。
- [ ] `npm run build` 通过。
