/**
 * 高光玻璃透明度常量与归一化（对齐 whf-stock-board glass-opacity.constants.ts）。
 * 消费链路：设置页滑杆 → theme store（localStorage 持久化）→ 写 <html> 内联
 * --glass-alpha 与 data-glass-band → theme.css .ah-glass 体系读变量生效。
 */

/** 玻璃底色默认透明度（亮色 .24，暗色在同值上 +0.2 补偿） */
export const GLASS_OPACITY_DEFAULT = 0.24;

/** 玻璃透明度下限（再低描边+光带撑不起按钮形状） */
export const GLASS_OPACITY_MIN = 0.06;

/** 玻璃透明度上限（超过后接近发白档，失去透出意义） */
export const GLASS_OPACITY_MAX = 0.6;

/** 滑杆步进 */
export const GLASS_OPACITY_STEP = 0.02;

/** 下发到 <html> 的 CSS 变量名（theme.css :root 定义默认值） */
export const GLASS_OPACITY_CSS_VAR = '--glass-alpha';

/** 玻璃高光带默认开关 */
export const GLASS_HIGHLIGHT_DEFAULT = true;

/** 高光带开关落到 <html> 的 data 属性名（theme.css 据此隐藏 ::after 光带） */
export const GLASS_HIGHLIGHT_DATA_ATTR = 'data-glass-band';

/** 归一化玻璃透明度：非法 / 越界值收敛到 [MIN, MAX]，坏持久化数据共用 */
export function normalizeGlassOpacity(value: unknown): number {
  const num = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(num)) return GLASS_OPACITY_DEFAULT;
  return Math.min(GLASS_OPACITY_MAX, Math.max(GLASS_OPACITY_MIN, Math.round(num * 100) / 100));
}
