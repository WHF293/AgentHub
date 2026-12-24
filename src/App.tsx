import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type RefObject } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { NAV_ITEMS, useNavStore } from './stores/nav';
import { useEnabledAgents } from './stores/plugins';
import { useToastStore } from './stores/ui';
import { TitleBar } from './common/components/TitleBar';
import { LogoMark } from './common/components/LogoMark';
import { DashboardPage } from './pages/Dashboard';
import { SkillsPage } from './pages/Skills';
import { McpPage } from './pages/Mcp';
import { ModelsPage } from './pages/Models';
import { AccountsPage } from './pages/Accounts';
import { MemoryPage } from './pages/Memory';
import { PluginsPage } from './pages/Plugins';
import { SettingsPage } from './pages/Settings';
import { ArchitecturePage } from './pages/Architecture';
import { HelpPage } from './pages/Help';

function ToastHost() {
  const toasts = useToastStore((s) => s.toasts);
  return (
    <div className="toast-host">
      {toasts.map((t) => (
        <div key={t.id} className={`toast-item${t.kind === 'err' ? ' err' : ''}`}>
          {t.text}
        </div>
      ))}
    </div>
  );
}

/**
 * 侧栏滑动玻璃气泡：量测 [data-nav-active="1"] 的 offset 几何写入 thumb 位移样式。
 * 独立组件承载几何 state，避免折叠动画期间 ResizeObserver 重测触发整页重渲染。
 */
function NavThumb({
  navRef,
  active,
  collapsed,
  lang,
  plugins,
}: {
  navRef: RefObject<HTMLElement | null>;
  active: string;
  collapsed: boolean;
  lang: string;
  plugins: string[] | null;
}) {
  const thumbRef = useRef<HTMLSpanElement>(null);
  const [thumbStyle, setThumbStyle] = useState<CSSProperties>({ opacity: 0 });
  const measuredOnce = useRef(false);
  const geomRef = useRef('');

  useLayoutEffect(() => {
    // 子组件的 layout effect 早于父级 navRef 挂载，优先从 thumb 自身父节点取 <nav>
    const nav = thumbRef.current?.parentElement ?? navRef.current;
    if (!nav) return;
    const measure = () => {
      const el = nav.querySelector<HTMLElement>('[data-nav-active="1"]');
      if (!el) return;
      const x = el.offsetLeft;
      const y = el.offsetTop;
      const width = el.offsetWidth;
      const height = el.offsetHeight;
      const key = `${x},${y},${width},${height}`;
      if (geomRef.current === key) return;
      geomRef.current = key;
      setThumbStyle({
        position: 'absolute',
        left: 0,
        top: 0,
        width,
        height,
        transform: `translate(${x}px, ${y}px)`,
        opacity: 1,
        // 首次落位禁过渡，防止气泡从 (0,0) 飞入
        transition: measuredOnce.current ? undefined : 'none',
      });
      measuredOnce.current = true;
    };
    measure();
    // 折叠动画 / 窗口缩放 / 字体加载后兜底重测
    const ro = new ResizeObserver(measure);
    ro.observe(nav);
    return () => ro.disconnect();
  }, [active, collapsed, lang, plugins, navRef]);

  return <span ref={thumbRef} className="ah-glass nav-thumb" style={thumbStyle} aria-hidden="true" />;
}

function CurrentPage() {
  const active = useNavStore((s) => s.active);
  switch (active) {
    case 'dashboard':
      return <DashboardPage />;
    case 'skills':
      return <SkillsPage />;
    case 'mcp':
      return <McpPage />;
    case 'models':
      return <ModelsPage />;
    case 'accounts':
      return <AccountsPage />;
    case 'memory':
      return <MemoryPage />;
    case 'plugins':
      return <PluginsPage />;
    case 'settings':
      return <SettingsPage />;
    case 'architecture':
      return <ArchitecturePage />;
    case 'help':
      return <HelpPage />;
  }
}

export default function App() {
  const { active, setActive, lang } = useNavStore();
  const plugins = useEnabledAgents();
  const navRef = useRef<HTMLElement>(null);
  // 侧栏收起态（持久化）：收起只显示 icon，hover 浮出文案
  const [collapsed, setCollapsed] = useState(
    () => localStorage.getItem('agenthub.sidebarCollapsed') === '1',
  );
  const toggleSidebar = () =>
    setCollapsed((c) => {
      localStorage.setItem('agenthub.sidebarCollapsed', c ? '0' : '1');
      return !c;
    });

  // 启动时恢复「关闭进托盘」偏好（Rust 侧默认开启）
  useEffect(() => {
    if (localStorage.getItem('agenthub.closeToTray') === '0') {
      void invoke('set_close_to_tray', { enabled: false }).catch(() => {});
    }
  }, []);

  return (
    <div className="relative flex h-full flex-col">
      <TitleBar />
      <ToastHost />

      <div className="relative z-1 flex min-h-0 flex-1">
        <aside className={`sidebar${collapsed ? ' collapsed' : ''}`}>
          {/* 品牌区点击进入使用说明页（首装默认打开；随时可从这回到快速上手） */}
          <div
            className="logo"
            style={{ color: 'var(--color-primary)', cursor: 'pointer' }}
            title="AgentHub · 使用说明"
            onClick={() => setActive('help')}
          >
            <LogoMark size={20} />
            <span className="logo-text" style={{ color: 'var(--color-text-1)' }}>
              AgentHub
            </span>
          </div>
          <nav ref={navRef}>
            <NavThumb
              navRef={navRef}
              active={active}
              collapsed={collapsed}
              lang={lang}
              plugins={plugins}
            />
            {NAV_ITEMS.map((item) => {
              const label = lang === 'zh' ? item.labelZh : item.label;
              return (
                <button
                  key={item.id}
                  type="button"
                  className={`nv${active === item.id ? ' on' : ''}`}
                  data-nav-active={active === item.id ? '1' : undefined}
                  data-label={label}
                  title={label}
                  onClick={() => setActive(item.id)}
                >
                  <span className="ico">{item.icon}</span>
                  <span className="nv-label">{label}</span>
                </button>
              );
            })}
          </nav>
          <div className="flex-1" />
          <button
            type="button"
            className="side-toggle"
            title={collapsed ? '展开侧栏' : '收起侧栏'}
            onClick={toggleSidebar}
          >
            {collapsed ? '»' : '«'}
          </button>
        </aside>

        <main className="min-w-0 flex-1 overflow-y-auto px-5 py-4">
          <CurrentPage />
        </main>
      </div>
    </div>
  );
}
