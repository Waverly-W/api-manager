/**
 * 全局单例悬浮提示：直接操作 DOM，不触发任何 React 渲染。
 * 用于接口树 / 收藏列表悬停时显示接口路径（行内不再常驻显示路径）。
 */
let tipEl: HTMLDivElement | null = null;
let timer: number | undefined;

function ensureEl(): HTMLDivElement {
  if (tipEl) return tipEl;
  tipEl = document.createElement("div");
  tipEl.className = "hover-tip";
  tipEl.setAttribute("role", "tooltip");
  document.body.appendChild(tipEl);
  return tipEl;
}

export interface HoverTipContent {
  /** 前缀标签（Method / 协议名），可为空 */
  label?: string;
  /** 正文（接口路径） */
  text: string;
  /** 附加说明（如「已废弃」），显示在第二行 */
  note?: string;
}

/** 悬停 delay 毫秒后，在锚点元素右侧显示提示 */
export function showHoverTip(anchor: HTMLElement, content: HoverTipContent, delay = 250): void {
  window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    if (!anchor.isConnected) return;
    const el = ensureEl();
    el.replaceChildren();
    // 行内名称被省略号截断时，先显示完整名称
    const nameEl = anchor.querySelector<HTMLElement>(".node-name");
    if (nameEl && nameEl.scrollWidth > nameEl.clientWidth) {
      const nm = document.createElement("div");
      nm.className = "hover-tip-name";
      nm.textContent = nameEl.textContent;
      el.appendChild(nm);
    }
    const line = document.createElement("div");
    line.className = "hover-tip-line";
    if (content.label) {
      const lb = document.createElement("span");
      lb.className = "hover-tip-label";
      lb.textContent = content.label;
      line.appendChild(lb);
    }
    const tx = document.createElement("span");
    tx.className = "hover-tip-text";
    tx.textContent = content.text;
    line.appendChild(tx);
    el.appendChild(line);
    if (content.note) {
      const nt = document.createElement("div");
      nt.className = "hover-tip-note";
      nt.textContent = content.note;
      el.appendChild(nt);
    }
    const r = anchor.getBoundingClientRect();
    el.style.left = `${Math.round(r.right + 8)}px`;
    el.style.top = `${Math.round(r.top + r.height / 2)}px`;
    el.classList.add("show");
    // 右侧放不下时改放到锚点下方，靠左对齐
    const w = el.offsetWidth;
    if (r.right + 8 + w > window.innerWidth - 8) {
      el.style.left = `${Math.round(Math.max(8, r.left + 24))}px`;
      el.style.top = `${Math.round(r.bottom + 4)}px`;
      el.classList.add("below");
    } else {
      el.classList.remove("below");
    }
  }, delay);
}

export function hideHoverTip(): void {
  window.clearTimeout(timer);
  tipEl?.classList.remove("show");
}
