import { useCallback, useEffect, useRef, useState } from 'react';
import { enable as autostartEnable, disable as autostartDisable, isEnabled as autostartIsEnabled } from '@tauri-apps/plugin-autostart';
import { invoke } from '@tauri-apps/api/core';
import { recentOpLog, updateProxyGet, updateProxySet, unbindStatus, unbindRun, unbindReclaim, type OpLogRow, type UnbindReport } from '../api';
import { getDefaultPage, setDefaultPage, useNavStore, type DefaultPage, type UiLang } from '../stores/nav';
import { PageHeader } from '../common/components/PageHeader';
import { SlidingButtonGroup } from '../common/components/SlidingButtonGroup';
import {
  GLASS_OPACITY_DEFAULT,
  GLASS_OPACITY_MAX,
  GLASS_OPACITY_MIN,
  GLASS_OPACITY_STEP,
} from '../common/glass';
import { useThemeStore, type ThemeMode } from '../stores/theme';
import { toast } from '../stores/ui';

const CLOSE_TO_TRAY_KEY = 'agenthub.closeToTray';

const SET_CATEGORIES = [
  { id: 'appearance', icon: '◐', label: '外观与语言' },
  { id: 'startup', icon: '⌂', label: '启动与托盘' },
  { id: 'network', icon: '⇅', label: '更新与网络' },
  { id: 'maintenance', icon: '⛓', label: '数据与维护' },
  { id: 'oplog', icon: '↻', label: '操作日志' },
] as const;

/** M8 设置岛：左侧 5 类分类导航 + 右侧分组卡片；状态、IPC 与持久化保持原样 */
export function SettingsPage() {
  const { mode, resolved, setMode, glassOpacity, glassHighlight, setGlassOpacity, setGlassHighlight } =
    useThemeStore();
  const { lang, setLang } = useNavStore();
  const [autostart, setAutostart] = useState(true);
  const [closeToTray, setCloseToTray] = useState<boolean>(
    () => localStorage.getItem(CLOSE_TO_TRAY_KEY) !== '0',
  );
  const [ops, setOps] = useState<OpLogRow[]>([]);
  const [defaultPage, setDefaultPageState] = useState<DefaultPage>(() => getDefaultPage());
  const [proxyUrl, setProxyUrl] = useState('');
  const [proxySaved, setProxySaved] = useState('');
  const [savingProxy, setSavingProxy] = useState(false);
  // 解绑与卸载：状态探测 / 二次确认 / 执行中 / 报告
  const [unbound, setUnbound] = useState<boolean | null>(null);
  const [confirmUnbind, setConfirmUnbind] = useState(false);
  const [unbinding, setUnbinding] = useState(false);
  const [unbindReport, setUnbindReport] = useState<UnbindReport | null>(null);
  const [reclaiming, setReclaiming] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);
  const manualJumpRef = useRef<string | null>(null);
  const [activeCategory, setActiveCategory] = useState<string>('appearance');

  useEffect(() => {
    void recentOpLog(10)
      .then(setOps)
      .catch(() => {});
    void unbindStatus()
      .then(setUnbound)
      .catch(() => setUnbound(false));
    void updateProxyGet()
      .then((u) => {
        // 未配置时预填默认本地代理（默认 127.0.0.1:7897，可随意改；清空保存 = 恢复直连）
        setProxyUrl(u || 'http://127.0.0.1:7897');
        setProxySaved(u);
      })
      .catch(() => {});
    // 自启动：以系统实际状态为准（浏览器预览回退 localStorage）
    (async () => {
      try {
        setAutostart(await autostartIsEnabled());
      } catch {
        setAutostart(localStorage.getItem('agenthub.autostart') !== '0');
      }
    })();
  }, []);

  /** 右侧滚动跟随高亮当前分类 */
  useEffect(() => {
    const box = scrollRef.current;
    if (!box) return;
    const onScroll = () => {
      if (manualJumpRef.current) return;
      if (box.scrollTop + box.clientHeight >= box.scrollHeight - 4) {
        setActiveCategory(SET_CATEGORIES[SET_CATEGORIES.length - 1].id);
        return;
      }
      let current: string = SET_CATEGORIES[0].id;
      for (const c of SET_CATEGORIES) {
        const el = document.getElementById(`set-${c.id}`);
        if (el && el.offsetTop - box.scrollTop <= 42) current = c.id;
      }
      setActiveCategory(current);
    };
    box.addEventListener('scroll', onScroll, { passive: true });
    return () => box.removeEventListener('scroll', onScroll);
  }, []);

  const jumpTo = (id: string) => {
    manualJumpRef.current = id;
    setActiveCategory(id);
    const box = scrollRef.current;
    const el = document.getElementById(`set-${id}`);
    if (box && el) box.scrollTo({ top: Math.max(0, el.offsetTop - 6), behavior: 'smooth' });
    window.setTimeout(() => {
      if (manualJumpRef.current === id) manualJumpRef.current = null;
    }, 900);
  };

  const toggleAutostart = useCallback(async (on: boolean) => {
    setAutostart(on);
    localStorage.setItem('agenthub.autostart', on ? '1' : '0');
    try {
      if (on) await autostartEnable();
      else await autostartDisable();
      toast(on ? '已开启开机自启' : '已关闭开机自启');
    } catch {
      toast(on ? '自启动开启失败（需在应用内操作）' : '自启动关闭失败', 'err');
      setAutostart(!on);
    }
  }, []);

  const toggleCloseToTray = useCallback(async (on: boolean) => {
    setCloseToTray(on);
    localStorage.setItem(CLOSE_TO_TRAY_KEY, on ? '1' : '0');
    try {
      await invoke('set_close_to_tray', { enabled: on });
      toast(on ? '关闭将最小化到托盘' : '关闭将直接退出应用');
    } catch {
      toast('设置失败', 'err');
      setCloseToTray(!on);
    }
  }, []);

  const saveProxy = useCallback(async () => {
    setSavingProxy(true);
    try {
      await updateProxySet(proxyUrl.trim());
      setProxySaved(proxyUrl.trim());
      toast(proxyUrl.trim() ? '更新代理已保存，立即生效' : '已清除更新代理，恢复直连');
    } catch (e) {
      toast(String(e).replace(/^.*?"|".*$/g, '') || '保存失败', 'err');
    } finally {
      setSavingProxy(false);
    }
  }, [proxyUrl]);

  const modes: [ThemeMode, string][] = [
    ['system', '跟随系统'],
    ['light', '浅色'],
    ['dark', '深色'],
  ];

  /** 执行解绑（二次确认后）：恢复各 Agent 独立配置，移除指向 ~/.agenthub 的链接 */
  const doUnbind = useCallback(async () => {
    setUnbinding(true);
    try {
      const r = await unbindRun();
      setUnbindReport(r);
      setUnbound(true);
      setConfirmUnbind(false);
      toast(r.failed > 0 ? '解绑完成，但有失败项（详情见报告）' : '解绑完成，各 Agent 已恢复独立配置');
    } catch (e) {
      toast(String(e).replace(/^.*?"|".*$/g, '') || '解绑失败', 'err');
    } finally {
      setUnbinding(false);
    }
  }, []);

  /** 重新接管：清解绑标志 → skills 迁移 → MCP 同步 → 全局记忆统一（全部幂等） */
  const doReclaim = useCallback(async () => {
    setReclaiming(true);
    try {
      const steps = await unbindReclaim();
      setUnbound(false);
      setUnbindReport({
        steps,
        failed: 0,
        backup_dir: '',
        already_unbound: false,
      });
      toast('重新接管完成，链接已重建');
    } catch (e) {
      toast(String(e).replace(/^.*?"|".*$/g, '') || '重新接管失败', 'err');
    } finally {
      setReclaiming(false);
    }
  }, []);

  return (
    <div>
      <PageHeader
        title="Setting"
        sub="所有对目标配置文件的写入：先备份 → 原子写 → 校验 → 失败回滚 · 数据全部本地，不外发"
      />
      <div className="settings-layout">
        <aside className="set-nav">
          <div className="set-nav-title">设置分类</div>
          {SET_CATEGORIES.map((c) => (
            <button
              key={c.id}
              type="button"
              className={`set-nav-item${activeCategory === c.id ? ' on' : ''}`}
              onClick={() => jumpTo(c.id)}
            >
              <span className="ni">{c.icon}</span>
              {c.label}
            </button>
          ))}
        </aside>

        <div className="settings-scroll" ref={scrollRef}>
          <section className="set-group" id="set-appearance">
            <div className="set-group-head">
              <span className="sg-ic">◐</span>
              <h3>外观与语言</h3>
              <span className="sg-sub">主题、玻璃与界面偏好</span>
            </div>
            <div className="set-row">
              <div className="r-info">
                <div className="r-title">主题</div>
                <div className="r-desc">CSS variables 双主题 · 当前{resolved === 'dark' ? '深色' : '浅色'}</div>
              </div>
              <div className="r-ctrl">
                <SlidingButtonGroup
                  size="sm"
                  options={modes.map(([m, label]) => ({ value: m, label }))}
                  value={mode}
                  onChange={(m) => setMode(m as ThemeMode)}
                />
              </div>
            </div>
            <div className="set-row">
              <div className="r-info">
                <div className="r-title">玻璃透明度</div>
                <div className="r-desc">调节全站玻璃控件底色浓度（亮/暗双主题共用，自动持久化）</div>
              </div>
              <div className="r-ctrl">
                <input
                  className="range"
                  type="range"
                  min={GLASS_OPACITY_MIN}
                  max={GLASS_OPACITY_MAX}
                  step={GLASS_OPACITY_STEP}
                  value={glassOpacity}
                  onChange={(e) => setGlassOpacity(Number(e.target.value))}
                />
                <span style={{ width: 34, textAlign: 'right', fontSize: 11, fontFamily: 'Consolas, monospace', color: 'var(--color-text-2)' }}>
                  {Math.round(glassOpacity * 100)}%
                </span>
                <button
                  className="btn gh mem-mini-btn"
                  disabled={glassOpacity === GLASS_OPACITY_DEFAULT}
                  onClick={() => setGlassOpacity(GLASS_OPACITY_DEFAULT)}
                >
                  默认
                </button>
              </div>
            </div>
            <div className="set-row">
              <div className="r-info">
                <div className="r-title">玻璃高光带</div>
                <div className="r-desc">斜向高光渐变（关闭后仅留半透明底 + 描边 + 磨砂）</div>
              </div>
              <div className="r-ctrl">
                <span
                  className={`sw${glassHighlight ? ' on' : ''}`}
                  onClick={() => setGlassHighlight(!glassHighlight)}
                />
              </div>
            </div>
            <div className="set-row">
              <div className="r-info">
                <div className="r-title">侧边栏语言</div>
                <div className="r-desc">切换侧边栏八个功能岛的中英文显示（即时生效，本地持久化）</div>
              </div>
              <div className="r-ctrl">
                <SlidingButtonGroup
                  size="sm"
                  options={[
                    { value: 'en', label: 'English' },
                    { value: 'zh', label: '中文' },
                  ]}
                  value={lang}
                  onChange={(v) => {
                    setLang(v as UiLang);
                    toast(v === 'zh' ? '侧边栏已切换为中文' : 'Sidebar switched to English');
                  }}
                />
              </div>
            </div>
            <div className="set-row">
              <div className="r-info">
                <div className="r-title">默认打开页面</div>
                <div className="r-desc">
                  启动 AgentHub 时默认显示的岛（例外：首次安装默认打开顶栏 ❔「使用说明」页，方便快速上手）
                </div>
              </div>
              <div className="r-ctrl">
                <SlidingButtonGroup
                  size="sm"
                  options={[
                    { value: 'dashboard', label: 'Usage 用量', title: '下次启动默认打开 Usage 用量' },
                    { value: 'accounts', label: 'Account 账号', title: '下次启动默认打开 Account 账号' },
                  ]}
                  value={defaultPage}
                  onChange={(v) => {
                    setDefaultPageState(v as DefaultPage);
                    setDefaultPage(v as DefaultPage);
                    toast(`已设置：下次启动默认打开 ${v === 'dashboard' ? 'Usage 用量' : 'Account 账号'}`);
                  }}
                />
              </div>
            </div>
          </section>

          <section className="set-group" id="set-startup">
            <div className="set-group-head">
              <span className="sg-ic">⌂</span>
              <h3>启动与托盘</h3>
              <span className="sg-sub">Windows 启动与关闭行为</span>
            </div>
            <div className="set-row">
              <div className="r-info">
                <div className="r-title">开机自启</div>
                <div className="r-desc">登录 Windows 后自动启动 AgentHub（Tauri autostart 插件）</div>
              </div>
              <div className="r-ctrl">
                <span
                  className={`sw${autostart ? ' on' : ''}`}
                  onClick={() => void toggleAutostart(!autostart)}
                />
              </div>
            </div>
            <div className="set-row">
              <div className="r-info">
                <div className="r-title">关闭进入系统托盘</div>
                <div className="r-desc">点关闭不退出，最小化到托盘（托盘菜单可「打开面板 / 退出」）</div>
              </div>
              <div className="r-ctrl">
                <span
                  className={`sw${closeToTray ? ' on' : ''}`}
                  onClick={() => void toggleCloseToTray(!closeToTray)}
                />
              </div>
            </div>
          </section>

          <section className="set-group" id="set-network">
            <div className="set-group-head">
              <span className="sg-ic">⇅</span>
              <h3>更新与网络</h3>
              <span className="sg-sub">在线更新下载通道</span>
            </div>
            <div className="set-row col">
              <div className="r-head">
                <div className="r-info">
                  <div className="r-title">更新代理</div>
                  <div className="r-desc">
                    检查更新 / 下载安装包经此代理访问 GitHub（默认 127.0.0.1:7897；代理工具换地址/端口直接改这里，
                    支持 http / socks5，无需更新应用）；清空保存 = 恢复直连
                  </div>
                </div>
                <span className={`chip ${proxySaved ? 'ok' : 'off'}`}>
                  {proxySaved ? '走代理' : '直连'}
                </span>
              </div>
              <div className="set-field-row">
                <input
                  className="set-input"
                  placeholder="http://127.0.0.1:7897"
                  value={proxyUrl}
                  onChange={(e) => setProxyUrl(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' && proxyUrl.trim() !== proxySaved) void saveProxy();
                  }}
                />
                <button
                  className="btn gh"
                  disabled={savingProxy || proxyUrl.trim() === proxySaved}
                  onClick={() => void saveProxy()}
                >
                  保存
                </button>
              </div>
              <div className="set-hint">支持 http / socks5；清空输入框后保存 = 恢复直连</div>
            </div>
          </section>

          <section className="set-group" id="set-maintenance">
            <div className="set-group-head">
              <span className="sg-ic">⛓</span>
              <h3>数据与维护</h3>
              <span className="sg-sub">卸载前解除绑定 · 高风险操作二次确认</span>
            </div>
            <div className="set-row col">
              <div className="r-head">
                <div className="r-info">
                  <div className="r-title">
                    解除绑定 <span className="sub-chip">卸载 AgentHub 前使用</span>
                  </div>
                  <div className="r-desc">
                    把 Skills / 全局记忆还原为各 Agent 独立配置，移除指向 ~/.agenthub 的链接，卸载本应用后
                    WorkBuddy / ZCode / Claude Code 不会再出现技能、记忆异常；MCP / 模型配置自包含，保留现状仅停止同步。
                    ~/.agenthub 数据（用量历史、备份）全部保留。
                  </div>
                </div>
                <span className={`chip ${unbound ? 'ok' : 'off'}`}>
                  {unbound === null ? '…' : unbound ? '已解绑' : '已接管'}
                </span>
              </div>
              {confirmUnbind ? (
                <div className="set-confirm">
                  <b>确认解除绑定？</b> 解绑后各 Agent 将恢复独立配置；此操作会先快照当前状态到 backups/，可重新接管。
                  <div className="flex" style={{ gap: 8 }}>
                    <button className="btn danger-fill" disabled={unbinding} onClick={() => void doUnbind()}>
                      {unbinding ? '解绑中…（秒级，请勿关闭）' : '确认解绑：还原各 Agent 独立配置'}
                    </button>
                    <button className="btn gh" disabled={unbinding} onClick={() => setConfirmUnbind(false)}>
                      取消
                    </button>
                  </div>
                </div>
              ) : unbound ? (
                <div className="set-field-row">
                  <button className="btn gh" disabled={reclaiming} onClick={() => void doReclaim()}>
                    {reclaiming ? '接管中…' : '重新接管'}
                  </button>
                </div>
              ) : (
                <div className="set-field-row">
                  <button
                    className="btn gh danger-btn"
                    disabled={unbinding || unbound === null}
                    onClick={() => setConfirmUnbind(true)}
                  >
                    解除绑定
                  </button>
                </div>
              )}
              {unbindReport && (
                <div className="set-report">
                  {unbindReport.steps.map((s, i) => (
                    <div key={i}>{s}</div>
                  ))}
                  {unbindReport.backup_dir && (
                    <div style={{ color: 'var(--color-text-3)' }}>归档：{unbindReport.backup_dir}</div>
                  )}
                </div>
              )}
            </div>
          </section>

          <section className="set-group" id="set-oplog">
            <div className="set-group-head">
              <span className="sg-ic">↻</span>
              <h3>操作日志 op_log</h3>
              <span className="sg-badge">最近 10 条</span>
              <span className="sg-sub">只读 · 本地 SQLite</span>
            </div>
            {ops.length === 0 ? (
              <div style={{ padding: '12px 0', fontSize: 11.5, color: 'var(--color-text-3)' }}>
                暂无写操作记录
              </div>
            ) : (
              ops.map((o, i) => (
                <div className="oplog-row" key={`${o.created_at ?? ''}-${o.action}-${i}`}>
                  <span className="op-time">{o.created_at ?? ''}</span>
                  <span className="op-act">{o.action}</span>
                  <span className="op-target" title={o.target ?? ''}>
                    {o.target ?? ''}
                  </span>
                </div>
              ))
            )}
          </section>

          <div className="settings-foot">
            <span>· 所有对目标配置文件的写入：先备份 → 原子写 → 校验 → 失败回滚</span>
            <span className="dot" />
            <span>中央仓库 ~/.agenthub/</span>
            <span className="dot" />
            <span>数据全部本地，不外发</span>
          </div>
        </div>
      </div>
    </div>
  );
}
