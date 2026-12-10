/** agent 健康卡（Usage 岛顶部）；accent 传入时以身份色强化（WorkBuddy=绿 / ZCode=蓝 / 其他=注册表色）
 *  selected 时用 accent 身份色画高亮描边；onClick 存在时整卡可点击（点击筛选该 agent 用量）。 */
export function AgentCard({
  name,
  sub,
  status,
  detail,
  ready,
  accent,
  selected,
  onClick,
}: {
  name: string;
  sub: string;
  status: 'ok' | 'warn' | 'off';
  detail: string;
  ready: boolean;
  /** 身份色 CSS 变量（src/agents.ts 注册表） */
  accent?: string;
  /** 是否选中（高亮描边，跟随身份色；明暗双主题通用） */
  selected?: boolean;
  /** 点击回调（传入即整卡可点击，保留 hover-zoom） */
  onClick?: () => void;
}) {
  const chip = status === 'ok' ? 'ok' : status === 'warn' ? 'warn' : 'off';
  const label = !ready ? '未接入' : status === 'ok' ? '● 配置正常' : '● 待处理';
  const ring = accent ?? 'var(--color-primary)';
  return (
    <div
      className="card hover-zoom"
      style={{
        padding: 14,
        cursor: onClick ? 'pointer' : undefined,
        ...(selected
          ? {
              borderColor: ring,
              // 外描边不挤占布局；与卡片原有阴影叠加，避免选中时卡片位移
              boxShadow: `0 0 0 1px ${ring}, var(--shadow)`,
              background: `color-mix(in srgb, ${ring} 8%, var(--color-surface))`,
            }
          : {}),
      }}
      onClick={onClick}
      onKeyDown={
        onClick
          ? (e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                onClick();
              }
            }
          : undefined
      }
      role={onClick ? 'button' : undefined}
      tabIndex={onClick ? 0 : undefined}
      aria-pressed={onClick ? !!selected : undefined}
      title={onClick ? '点击多选 Agent 用量（再次点击取消，全部取消 = 汇总）' : undefined}
    >
      <div className="flex items-center justify-between">
        <b style={{ fontSize: 13, display: 'inline-flex', alignItems: 'center', gap: 7 }}>
          {accent && <span style={{ width: 8, height: 8, borderRadius: 999, background: accent, flex: 'none' }} />}
          {name}
        </b>
        <span className={`chip ${chip}`}>{label}</span>
      </div>
      <div style={{ color: 'var(--color-text-3)', fontSize: 11, margin: '6px 0' }}>{sub}</div>
      <div className="bar">
        <i style={{ width: ready ? '100%' : '0%', background: accent }} />
      </div>
      <div style={{ fontSize: 10, color: 'var(--color-text-3)', marginTop: 4 }}>{detail}</div>
    </div>
  );
}
