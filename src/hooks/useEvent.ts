import { useCallback, useLayoutEffect, useRef } from "react";

/**
 * 返回引用永远不变、但调用时总是执行最新 fn 的回调。
 * 用于把父组件每次渲染都新建的回调传给 memo 子组件，避免子组件因回调引用变化而整体重渲染。
 * 注意：只能在事件处理 / effect 中调用，不能在渲染期间调用。
 */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function useEvent<T extends (...args: any[]) => any>(fn: T): T {
  const ref = useRef(fn);
  useLayoutEffect(() => {
    ref.current = fn;
  });
  return useCallback(((...args) => ref.current(...args)) as T, []);
}
