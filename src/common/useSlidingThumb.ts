import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type RefObject } from 'react';

/** 滑动气泡默认匹配的项元素选择器（容器的直接子 button） */
const DEFAULT_ITEM_SELECTOR = ':scope > button';

/** 与 whf-stock-board sliding-thumb.constants.ts 同一套动画规格 */
export const SLIDING_THUMB_TRAVEL_MS = 340;
export const SLIDING_THUMB_EASE_TRAVEL = 'cubic-bezier(0.16, 1, 0.3, 1)';
export const SLIDING_THUMB_TRAVEL_SCALE = 0.8;
export const SLIDING_THUMB_TRAVEL_OPACITY = '0.55';
export const SLIDING_THUMB_RESTORE_DELAY_MS = 160;
export const SLIDING_THUMB_RESTORE_MS = 220;
export const SLIDING_THUMB_EASE_RESTORE = 'cubic-bezier(0.3, 1.35, 0.6, 1)';
export const SLIDING_THUMB_REDUCED_MOTION_QUERY = '(prefers-reduced-motion: reduce)';

/** 气泡几何（内容坐标，相对定位容器；等宽槽位与不等宽项统一用 offset 系列量取） */
interface ThumbGeometry {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** 动画阶段：落位（无过渡，首帧 / 重测 / 减少动态效果）/ 行程（缩小变透明）/ 回弹恢复 */
type ThumbPhase = 'settle' | 'travel' | 'restore';

export interface UseSlidingThumbOptions {
  /** 定位容器元素（需 position:relative，作为气泡的 offsetParent） */
  containerRef: RefObject<HTMLElement | null>;
  /** 激活项序号（负数或越界 = 气泡隐藏） */
  activeIndex: number;
  /** 容器内项元素选择器（默认 ':scope > button'） */
  itemSelector?: string;
}

export interface UseSlidingThumbResult {
  /** 气泡内联样式（null = 暂无有效激活项，thumb 应不渲染） */
  thumbStyle: CSSProperties | null;
  /** 手动重量取气泡几何（项集变化 / 字体加载后调用；内部已覆盖容器尺寸变化） */
  measure: () => void;
}

const prefersReducedMotion = (): boolean =>
  typeof window.matchMedia === 'function' &&
  window.matchMedia(SLIDING_THUMB_REDUCED_MOTION_QUERY).matches;

/**
 * 分段按钮组滑动气泡：组内共享一块玻璃气泡，切换时行程 340ms 缩小变透明 →
 * 160ms 后 220ms 回弹落定。几何用 offsetLeft/offsetTop/offsetWidth/offsetHeight
 * 量取（内容坐标），兼容 flex-wrap 二维定位与横向滚动；容器尺寸由 ResizeObserver 兜底。
 */
export function useSlidingThumb({
  containerRef,
  activeIndex,
  itemSelector = DEFAULT_ITEM_SELECTOR,
}: UseSlidingThumbOptions): UseSlidingThumbResult {
  const [geometry, setGeometry] = useState<ThumbGeometry | null>(null);
  const [phase, setPhase] = useState<ThumbPhase>('settle');
  const geometryRef = useRef<ThumbGeometry | null>(null);
  const activeIndexRef = useRef(activeIndex);
  const prevIndexRef = useRef<number | null>(null);
  const restoreTimer = useRef<number | undefined>(undefined);
  activeIndexRef.current = activeIndex;

  const measure = useCallback(() => {
    const root = containerRef.current;
    if (!root) {
      geometryRef.current = null;
      setGeometry(null);
      return;
    }
    const items = root.querySelectorAll<HTMLElement>(itemSelector);
    const index = activeIndexRef.current;
    const el = index >= 0 && index < items.length ? items[index] : null;
    const next: ThumbGeometry | null = el
      ? { x: el.offsetLeft, y: el.offsetTop, width: el.offsetWidth, height: el.offsetHeight }
      : null;
    geometryRef.current = next;
    setGeometry(next);
  }, [containerRef, itemSelector]);

  // 容器挂载 / 替换：重挂 RO 并重测；字体后加载只改项内文字宽度时兜底一次
  useLayoutEffect(() => {
    const root = containerRef.current;
    if (!root) return;
    measure();
    const ro = new ResizeObserver(() => measure());
    ro.observe(root);
    let cancelled = false;
    void document.fonts?.ready.then(() => {
      if (!cancelled) measure();
    });
    return () => {
      cancelled = true;
      ro.disconnect();
    };
  }, [containerRef, measure]);

  // 切换激活项：首次挂载 / 重挂只落位，不从 0,0 飞入；快速连点清 restoreTimer
  useLayoutEffect(() => {
    const prev = prevIndexRef.current;
    prevIndexRef.current = activeIndex;
    const hadGeometry = geometryRef.current !== null;
    measure();
    window.clearTimeout(restoreTimer.current);
    if (prev === null || prev === activeIndex || !geometryRef.current || !hadGeometry || prefersReducedMotion()) {
      setPhase('settle');
      return;
    }
    setPhase('travel');
    restoreTimer.current = window.setTimeout(() => {
      setPhase('restore');
    }, SLIDING_THUMB_RESTORE_DELAY_MS);
  }, [activeIndex, measure]);

  useEffect(() => () => window.clearTimeout(restoreTimer.current), []);

  const thumbStyle = useMemo<CSSProperties | null>(() => {
    if (!geometry) return null;
    // .ah-glass 自带 position:relative，必须内联 position/left/top 覆盖，否则气泡掉回文档流
    const placement = { position: 'absolute' as const, left: '0px', top: '0px' };
    const size = { width: `${geometry.width}px`, height: `${geometry.height}px` };
    if (phase === 'settle') {
      return {
        ...placement,
        transform: `translate(${geometry.x}px, ${geometry.y}px) scale(1)`,
        ...size,
        transition: 'none',
        opacity: '1',
      };
    }
    const isTravel = phase === 'travel';
    const ease = isTravel ? SLIDING_THUMB_EASE_TRAVEL : SLIDING_THUMB_EASE_RESTORE;
    const ms = isTravel ? SLIDING_THUMB_TRAVEL_MS : SLIDING_THUMB_RESTORE_MS;
    return {
      ...placement,
      transform: `translate(${geometry.x}px, ${geometry.y}px) scale(${isTravel ? SLIDING_THUMB_TRAVEL_SCALE : 1})`,
      ...size,
      transition: `transform ${ms}ms ${ease}, width ${ms}ms ${ease}, opacity ${ms}ms ease`,
      opacity: isTravel ? SLIDING_THUMB_TRAVEL_OPACITY : '1',
    };
  }, [geometry, phase]);

  return { thumbStyle, measure };
}
