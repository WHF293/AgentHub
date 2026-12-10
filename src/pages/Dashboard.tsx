import { lazy, Suspense, useCallback, useEffect, useState } from 'react';
import { getAppStatus, type AppStatus } from '../api';
import { agentMeta } from '../agents';
import { AgentCard } from '../common/components/AgentCard';
import type { Scope } from './Usage';

// 用量分析（含 ECharts）懒加载：echarts 独立 chunk，不进首屏关键路径
// 注意：Scope 仅做 type-only 导入（编译期擦除），不会把 Usage/echarts 拉进首屏 chunk
const UsagePage = lazy(() => import('./Usage').then((m) => ({ default: m.UsagePage })));

/** Usage 岛：已启用插件的健康卡 + 用量分析（概览信息已并入 Setting 岛，页头行已删除） */
export function DashboardPage() {
  const [status, setStatus] = useState<AppStatus | null>(null);
  // 范围筛选提升到 Usage 岛：点顶部 agent 卡片多选 agent，全部取消回到汇总
  const [scope, setScope] = useState<Scope>({ agent: [], account: [] });

  const toggleAgent = useCallback((agent: string) => {
    setScope((prev) => ({
      ...prev,
      agent: prev.agent.includes(agent) ? prev.agent.filter((x) => x !== agent) : [...prev.agent, agent],
      // 切换 agent 选择时清掉账户选择（账户列表会随之切换）
      account: [],
    }));
  }, []);

  const refresh = useCallback(async () => {
    try {
      setStatus(await getAppStatus());
    } catch {
      /* IPC 未就绪（浏览器预览）时保持空态 */
    }
  }, []);

  useEffect(() => {
    void refresh();
    // 30s 降频 + 可见性感知：窗口隐藏（关到托盘）暂停轮询，避免后台积压、恢复前台齐发
    const tick = () => {
      if (!document.hidden) void refresh();
    };
    const t = setInterval(tick, 30_000);
    document.addEventListener('visibilitychange', tick);
    return () => {
      clearInterval(t);
      document.removeEventListener('visibilitychange', tick);
    };
  }, [refresh]);

  // 只展示已启用插件（停用的适配器对用户不可见，Plugin 岛可再开启）
  const shown = (status?.agents ?? []).filter((a) => a.plugin_enabled);

  return (
    <div>
      {/* 已启用插件健康卡 */}
      <div
        className="mb-3 grid gap-2.5"
        style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(300px, 1fr))' }}
      >
        {shown.map((a) => {
          const meta = agentMeta(a.agent);
          const wbAuth = a.agent === 'workbuddy' ? ` · 登录态${a.auth_found ? '已找到' : '未找到'}` : '';
          return (
            <AgentCard
              key={a.agent}
              name={a.display_name}
              accent={meta.accentVar}
              sub={`~/.${a.agent} · 已启用插件`}
              status={a.installed && a.skills_count > 0 ? 'ok' : a.installed ? 'warn' : 'off'}
              detail={
                a.installed
                  ? `skills 目录${a.skills_dir_is_link ? '（软链）' : ''} · ${a.skills_count} 项${wbAuth}`
                  : `未检测到 ~/.${a.agent}（Plugin 岛可停用该插件）`
              }
              ready={a.installed}
              selected={scope.agent.includes(a.agent)}
              onClick={() => toggleAgent(a.agent)}
            />
          );
        })}
        {shown.length === 0 && (
          <div className="card" style={{ padding: 14, color: 'var(--color-text-3)', fontSize: 12 }}>
            尚未启用任何 agent 插件 —— 到 Plugin 岛开启。
          </div>
        )}
      </div>

      {/* 用量分析（懒加载：首屏先出健康卡，ECharts chunk 并行拉取） */}
      <Suspense
        fallback={
          <div className="card" style={{ padding: 14, color: 'var(--color-text-3)', fontSize: 12 }}>
            用量分析加载中…
          </div>
        }
      >
        <UsagePage scope={scope} onScopeChange={setScope} />
      </Suspense>
    </div>
  );
}
