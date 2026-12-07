/**
 * JSON 格式化与高亮（不走 JSON.parse）。
 *
 * - 逐字符扫描，数字保留原文（字符串里的 \uXXXX 等转义按 JSON.stringify 的规则展开），因此超过 2^53 的长整数
 *   （如 Java Long 型 ID）不会被改写；
 * - 输出与 `JSON.stringify(JSON.parse(text), null, indent)` 结构一致；
 * - 高亮对已格式化文本做一遍扫描生成 HTML；
 * - 大文本做体积保护：超过 JSON_HIGHLIGHT_MAX_CHARS 只格式化不高亮，
 *   超过 JSON_FORMAT_MAX_CHARS 连格式化也跳过。
 */

/** 超过该长度（字符数，约等于字节数）时不生成高亮 HTML，退回纯文本渲染 */
export const JSON_HIGHLIGHT_MAX_CHARS = 1024 * 1024;
/** 超过该长度时跳过格式化，直接显示原文 */
export const JSON_FORMAT_MAX_CHARS = 5 * 1024 * 1024;

const NUMBER_RE = /-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?/y;

function isWs(c: number): boolean {
  // 空格 / \t / \n / \r（与 JSON 规范一致）
  return c === 32 || c === 9 || c === 10 || c === 13;
}

function isHex(c: number): boolean {
  return (c >= 48 && c <= 57) || (c >= 65 && c <= 70) || (c >= 97 && c <= 102);
}

/**
 * 从 text[start]（必须是 `"`）开始扫描字符串，返回闭合引号之后的位置；非法时返回 -1。
 * 与 JSON.parse 一致：拒绝未转义的控制字符和非法转义。
 */
function scanString(text: string, start: number): number {
  const n = text.length;
  let i = start + 1;
  while (i < n) {
    const c = text.charCodeAt(i);
    if (c === 34) return i + 1; // "
    if (c === 92) {
      // \
      const e = text.charCodeAt(i + 1);
      if (e === 117) {
        // \uXXXX
        if (
          !isHex(text.charCodeAt(i + 2)) ||
          !isHex(text.charCodeAt(i + 3)) ||
          !isHex(text.charCodeAt(i + 4)) ||
          !isHex(text.charCodeAt(i + 5))
        )
          return -1;
        i += 6;
        continue;
      }
      // " \ / b f n r t
      if (e === 34 || e === 92 || e === 47 || e === 98 || e === 102 || e === 110 || e === 114 || e === 116) {
        i += 2;
        continue;
      }
      return -1;
    }
    if (c < 32) return -1;
    i++;
  }
  return -1;
}

/**
 * 字符串 token 的显示规范化：与旧实现（JSON.stringify(JSON.parse(x))）一致，
 * 把 \uXXXX（非控制字符）等转义展开成可读字符（如 \u4e2d → 中），\/ → /。
 * 只对单个字符串 token 做 JSON.parse，不涉及数字，不会丢精度；无反斜杠时原样返回。
 */
function normalizeStringToken(tok: string): string {
  if (tok.indexOf("\\") < 0) return tok;
  try {
    return JSON.stringify(JSON.parse(tok));
  } catch {
    return tok;
  }
}

/** 扫描值的原子 token（字符串 / 数字 / 字面量），返回结束位置；非原子或非法时返回 -1 */
function scanAtom(text: string, i: number): number {
  const c = text.charCodeAt(i);
  if (c === 34) return scanString(text, i);
  if (c === 45 || (c >= 48 && c <= 57)) {
    NUMBER_RE.lastIndex = i;
    if (!NUMBER_RE.test(text)) return -1;
    return NUMBER_RE.lastIndex;
  }
  if (c === 116 && text.startsWith("true", i)) return i + 4;
  if (c === 102 && text.startsWith("false", i)) return i + 5;
  if (c === 110 && text.startsWith("null", i)) return i + 4;
  return -1;
}

/**
 * 格式化 JSON 文本：结构同 `JSON.stringify(JSON.parse(text), null, indent)`，
 * 但数字、字符串保留原文。输入不是合法 JSON 时返回 null。
 */
export function formatJson(text: string, indent = 2): string | null {
  const n = text.length;
  const unit = " ".repeat(Math.max(0, indent));
  const pads: string[] = [unit ? "\n" : ""];
  const pad = (d: number) => {
    while (pads.length <= d) pads.push(pads[pads.length - 1] + unit);
    return pads[d];
  };
  const sep = unit ? ": " : ":";

  const out: string[] = [];
  // 容器栈：true = 对象，false = 数组
  const stack: boolean[] = [];
  /**
   * 期望状态：
   * 0 = 期望值；1 = 刚进入对象（期望键或 `}`）；2 = 刚进入数组（期望值或 `]`）；
   * 3 = 期望键（逗号之后）；4 = 期望冒号；5 = 值之后（期望 `,` / 闭合 / 结束）
   */
  let state = 0;
  let i = 0;

  while (true) {
    while (i < n && isWs(text.charCodeAt(i))) i++;
    if (i >= n) break;
    const c = text.charCodeAt(i);
    const depth = stack.length;

    switch (state) {
      case 0:
      case 2: {
        if (state === 2 && c === 93) {
          // ]
          stack.pop();
          out.push("]");
          i++;
          state = 5;
          break;
        }
        if (state === 2) out.push(pad(depth));
        if (c === 123 || c === 91) {
          // { [
          // 空容器时紧接着输出闭括号，得到 {} / []；非空时首个成员前再换行
          const isObj = c === 123;
          stack.push(isObj);
          out.push(isObj ? "{" : "[");
          i++;
          state = isObj ? 1 : 2;
          break;
        }
        const end = scanAtom(text, i);
        if (end < 0) return null;
        out.push(c === 34 ? normalizeStringToken(text.slice(i, end)) : text.slice(i, end));
        i = end;
        state = 5;
        break;
      }
      case 1:
      case 3: {
        if (state === 1 && c === 125) {
          // }
          stack.pop();
          out.push("}");
          i++;
          state = 5;
          break;
        }
        if (c !== 34) return null;
        const end = scanString(text, i);
        if (end < 0) return null;
        out.push(pad(depth), normalizeStringToken(text.slice(i, end)));
        i = end;
        state = 4;
        break;
      }
      case 4: {
        if (c !== 58) return null; // :
        out.push(sep);
        i++;
        state = 0;
        break;
      }
      case 5: {
        if (depth === 0) return null; // 顶层值之后还有内容
        const isObj = stack[depth - 1];
        if (c === 44) {
          // ,
          out.push(",");
          i++;
          state = isObj ? 3 : 0;
          if (!isObj) out.push(pad(depth));
          break;
        }
        if ((isObj && c === 125) || (!isObj && c === 93)) {
          stack.pop();
          out.push(pad(depth - 1), isObj ? "}" : "]");
          i++;
          state = 5;
          break;
        }
        return null;
      }
    }
  }

  if (state !== 5 || stack.length !== 0) return null;
  return out.join("");
}

function escapeHtmlInto(out: string[], s: string) {
  if (!/[&<>]/.test(s)) {
    out.push(s);
    return;
  }
  out.push(s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;"));
}

/** HTML 转义（& < >） */
export function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * 对（已格式化的）JSON 文本一遍扫描生成高亮 HTML。
 * class 名：json-key / json-string / json-number / json-boolean / json-null。
 * 键的 span 包含紧随其后的冒号（与旧实现一致）。
 */
export function highlightJsonHtml(text: string): string {
  const n = text.length;
  const out: string[] = [];
  let plainStart = 0; // 尚未输出的普通文本起点
  let i = 0;
  const flushPlain = (to: number) => {
    if (to > plainStart) escapeHtmlInto(out, text.slice(plainStart, to));
  };
  while (i < n) {
    const c = text.charCodeAt(i);
    if (c === 34) {
      // 字符串：容错扫描（未闭合时吃到末尾）
      let j = i + 1;
      while (j < n) {
        const d = text.charCodeAt(j);
        if (d === 92) j += 2;
        else if (d === 34) {
          j++;
          break;
        } else j++;
      }
      if (j > n) j = n;
      // 向后看是否为键
      let k = j;
      while (k < n && isWs(text.charCodeAt(k))) k++;
      flushPlain(i);
      if (k < n && text.charCodeAt(k) === 58) {
        out.push('<span class="json-key">');
        escapeHtmlInto(out, text.slice(i, k + 1));
        out.push("</span>");
        i = k + 1;
      } else {
        out.push('<span class="json-string">');
        escapeHtmlInto(out, text.slice(i, j));
        out.push("</span>");
        i = j;
      }
      plainStart = i;
      continue;
    }
    if (c === 45 || (c >= 48 && c <= 57)) {
      let j = i + 1;
      while (j < n) {
        const d = text.charCodeAt(j);
        if ((d >= 48 && d <= 57) || d === 46 || d === 101 || d === 69 || d === 43 || d === 45) j++;
        else break;
      }
      flushPlain(i);
      out.push('<span class="json-number">', text.slice(i, j), "</span>");
      i = j;
      plainStart = i;
      continue;
    }
    if (c === 116 && text.startsWith("true", i)) {
      flushPlain(i);
      out.push('<span class="json-boolean">true</span>');
      i += 4;
      plainStart = i;
      continue;
    }
    if (c === 102 && text.startsWith("false", i)) {
      flushPlain(i);
      out.push('<span class="json-boolean">false</span>');
      i += 5;
      plainStart = i;
      continue;
    }
    if (c === 110 && text.startsWith("null", i)) {
      flushPlain(i);
      out.push('<span class="json-null">null</span>');
      i += 4;
      plainStart = i;
      continue;
    }
    i++;
  }
  flushPlain(n);
  return out.join("");
}

export interface JsonDisplay {
  /** 展示 / 复制用文本：格式化成功时为格式化结果，否则为原文 */
  text: string;
  /** 高亮 HTML；为 null 时应按纯文本渲染（非 JSON、超过高亮阈值） */
  html: string | null;
  /** 是否成功格式化 */
  formatted: boolean;
}

/**
 * 展示用：按体积阈值决定格式化 / 高亮。
 * - > JSON_FORMAT_MAX_CHARS：原文，不高亮
 * - 非法 JSON：原文，不高亮
 * - > JSON_HIGHLIGHT_MAX_CHARS（以格式化结果计）：格式化文本，不高亮
 */
export function prepareJsonDisplay(raw: string, indent = 2): JsonDisplay {
  if (raw.length > JSON_FORMAT_MAX_CHARS) return { text: raw, html: null, formatted: false };
  const f = formatJson(raw, indent);
  if (f === null) return { text: raw, html: null, formatted: false };
  if (f.length > JSON_HIGHLIGHT_MAX_CHARS) return { text: f, html: null, formatted: true };
  return { text: f, html: highlightJsonHtml(f), formatted: true };
}

/** 格式化失败时返回原文；超过 JSON_FORMAT_MAX_CHARS 时不格式化 */
export function formatJsonOrRaw(raw: string, indent = 2): string {
  if (raw.length > JSON_FORMAT_MAX_CHARS) return raw;
  return formatJson(raw, indent) ?? raw;
}
