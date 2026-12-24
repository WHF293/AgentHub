import { useRef } from 'react';
import { useSlidingThumb } from '../useSlidingThumb';

export interface SlidingOption {
  value: string;
  label: string;
  title?: string;
}

export interface SlidingButtonGroupProps {
  options: readonly SlidingOption[];
  value: string;
  onChange: (value: string) => void;
  /** 选中文字色对应的身份色（默认 primary） */
  accent?: 'primary' | 'zcode' | 'wb';
  size?: 'sm' | 'md';
  /** 允许换行（二维定位，如架构目录 / 供应商预设） */
  wrap?: boolean;
}

/**
 * 单选分段 / 页签按钮组：凹槽轨道 + 共享高光玻璃气泡（选中态由 thumb 承载，
 * 按钮自身仅切换文字色）。多选独立开关 chip 不适用本组件。
 */
export function SlidingButtonGroup({
  options,
  value,
  onChange,
  accent = 'primary',
  size = 'md',
  wrap = false,
}: SlidingButtonGroupProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const activeIndex = options.findIndex((option) => option.value === value);
  const { thumbStyle } = useSlidingThumb({ containerRef, activeIndex });

  const classes = [
    'seg-group',
    `seg-group--${size}`,
    accent !== 'primary' ? `seg-group--${accent}` : '',
    wrap ? 'seg-group--wrap' : '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <div ref={containerRef} className={classes} role="tablist">
      {thumbStyle && <span className="ah-glass seg-thumb" style={thumbStyle} aria-hidden="true" />}
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          role="tab"
          aria-selected={value === option.value}
          title={option.title}
          className={`seg-item${value === option.value ? ' on' : ''}`}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}
