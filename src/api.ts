import { invoke } from '@tauri-apps/api/core';

// ─── 与 Rust serde 结构一一对应（字段名保持 snake_case） ───

export interface AgentCaps {
  skills: boolean;
  mcp: boolean;
}

/** 单 agent 探测状态（app_status.agents 元素；含停用插件） */
export interface AgentStatus {
  agent: string;
  display_name: string;
  desc: string;
  /** 插件启用态（Plugin 岛配置） */
  plugin_enabled: boolean;
  installed: boolean;
  caps: AgentCaps;
  skills_dir: string;
  skills_dir_is_link: boolean;
  skills_dir_target: string | null;
  skills_count: number;
  /** 登录态文件探测（无此概念的端恒 false） */
  auth_found: boolean;
}

export interface AppStatus {
  hub_initialized: boolean;
  central_skills_count: number;
  link_mode: 'symlink' | 'junction' | 'copy';
  /** 全部已注册适配器（前端按 plugin_enabled 过滤展示） */
  agents: AgentStatus[];
}

export interface ImportedSkill {
  name: string;
  from: string;
  took: string;
}

export interface AgentMigrateReport {
  agent: string;
  display_name: string;
  /** 整端动作（逐项链 n/m 或整链动作描述） */
  action: string;
  relinked: string[];
  kept: string[];
  failed: string[];
}

export interface MigrateReport {
  central_dir: string;
  link_mode: string;
  imported: ImportedSkill[];
  skipped_existing: number;
  import_warnings: string[];
  /** 各启用插件端的结果（注册表顺序） */
  agents: AgentMigrateReport[];
  warnings: string[];
}

export type LinkStatus = 'linked' | 'diverged' | 'broken' | 'missing';

export interface SkillAgentState {
  agent: string;
  display_name: string;
  status: LinkStatus;
  /** 该端处于整目录链模式（单 skill 状态恒为 linked） */
  whole_link: boolean;
}

export interface SkillOverviewItem {
  name: string;
  description: string | null;
  source: string;
  source_ref: string | null;
  enabled: boolean;
  /** AgentHub 内置 skill（编译期内置清单） */
  builtin: boolean;
  /** 各启用插件端的状态（注册表顺序） */
  agents: SkillAgentState[];
  /** WB 端「允许模型自动调用」实测（null = WB 存储未收录；WB 专属特性） */
  wb_auto: boolean | null;
}

export interface OpLogRow {
  id: number;
  action: string;
  target: string | null;
  detail_json: string | null;
  created_at: string | null;
}

// ─── invoke 封装 ───

export const getAppStatus = () => invoke<AppStatus>('app_status');

export const runSkillsMigration = (mode?: string) =>
  invoke<MigrateReport>('run_skills_migration', { mode });

export const skillsOverview = () => invoke<SkillOverviewItem[]>('skills_overview');

export const relinkSkill = (name: string, agent: string) =>
  invoke<string>('relink_skill', { name, agent });

/** 启停：DB 状态 + 写穿 WB「允许模型自动调用」，返回同步结果消息 */
export const setSkillEnabled = (name: string, enabled: boolean) =>
  invoke<string>('set_skill_enabled', { name, enabled });

export const skillDelete = (name: string) => invoke<void>('skill_delete', { name });

/** 导出 skill 为 zip（含全部子目录），返回 zip 完整路径（~/.agenthub/exports/） */
export const skillExportZip = (name: string) => invoke<string>('skill_export_zip', { name });

/** agent 原生体系自带 skill（不经中央仓库分发，只读展示） */
export interface NativeSkillItem {
  name: string;
  description: string | null;
  /** 来源短标签（如「本机 skills 目录」「插件 workbuddy-pptx（workbuddy-builtin）v1.0」） */
  origin: string;
}

export interface NativeSkillGroup {
  agent: string;
  display_name: string;
  skills: NativeSkillItem[];
}

/** 各 agent 原生自带技能分组（仅返回非空组） */
export const nativeSkillsOverview = () => invoke<NativeSkillGroup[]>('native_skills_overview');

export const recentOpLog = (limit = 20) => invoke<OpLogRow[]>('recent_op_log', { limit });

// ─── Plugin 岛（可插拔适配器） ───

export interface PluginInfo {
  agent: string;
  display_name: string;
  desc: string;
  /** 用户配置的启用/停用（卸载联动停用） */
  enabled: boolean;
  /** 安装态（默认全装；卸载 = 0 全岛隐藏 + 门控全关，数据保留可重装） */
  installed: boolean;
  /** 本机安装探测（仅提示，与安装态无关） */
  installed_probe: boolean;
  caps: AgentCaps;
  /** 状态来源：auto = 首次运行按安装探测；manual = 用户手动设置 */
  source: string;
}

export const pluginList = () =>
  invoke<{ items: PluginInfo[] }>('plugin_list');

export const pluginToggle = (agent: string, enabled: boolean) =>
  invoke<void>('plugin_toggle', { agent, enabled });

export const pluginInstall = (agent: string) =>
  invoke<void>('plugin_install', { agent });

export const pluginUninstall = (agent: string) =>
  invoke<void>('plugin_uninstall', { agent });

// ─── M3 MCP ───

export interface McpAgentState {
  agent: string;
  display_name: string;
  enabled: boolean;
  status: 'ok' | 'disabled' | 'missing' | 'drifted' | 'unsupported';
}

export interface McpOverviewItem {
  name: string;
  type: string;
  command: string | null;
  url: string | null;
  /** 各启用插件端的实测（注册表顺序） */
  agents: McpAgentState[];
}

export interface McpAgentDrift {
  agent: string;
  display_name: string;
  only: string[];
}

export interface McpDrift {
  agents: McpAgentDrift[];
}

export interface McpOverviewPayload {
  items: McpOverviewItem[];
  drift: McpDrift;
}

export interface McpServerInput {
  name: string;
  type: string;
  command: string | null;
  args: string[];
  url: string | null;
  env: Record<string, string>;
  headers?: Record<string, string>;
  /** 按 agent 的启用态（agent id → enabled） */
  enabled: Record<string, boolean>;
}

/** 单 server 连接测试结果（真实 initialize 握手） */
export interface McpTestResult {
  ok: boolean;
  message: string;
  latency_ms: number;
}

export const mcpOverview = () => invoke<McpOverviewPayload>('mcp_overview');
export const mcpTestConnection = (name: string) =>
  invoke<McpTestResult>('mcp_test_connection', { name });
export const mcpAdopt = (overwrite: boolean) =>
  invoke<number>('mcp_adopt', { overwrite });
export const mcpSave = (server: McpServerInput) =>
  invoke<void>('mcp_save', { server });
export const mcpToggle = (name: string, agent: string, enabled: boolean) =>
  invoke<void>('mcp_toggle', { name, agent, enabled });
export const mcpDelete = (name: string) => invoke<void>('mcp_delete', { name });
export const mcpValidate = () => invoke<McpOverviewPayload>('mcp_validate');

// ─── M4 模型 ───

export interface ZcodeProviderLive {
  id: string;
  name: string;
  kind: 'anthropic' | 'openai-compatible' | string;
  base_url: string;
  has_api_key: boolean;
  models: string[];
  builtin: boolean;
  /** 已写穿到 WB models.json 的本 provider 模型（DB 托管清单 ∩ 文件现存 id） */
  wb_models: string[];
}

export interface ProvidersOverview {
  providers: ZcodeProviderLive[];
  selected_keys: Record<string, string>;
}

export interface FetchTrace {
  url: string;
  status: number | null;
  ms: number;
  ok: boolean;
  note: string;
}

export interface FetchResult {
  models: string[];
  traces: FetchTrace[];
  /** 全部候选失败时来自内置推荐列表（部分网关不提供 /v1/models） */
  suggested: boolean;
}

export const providersOverview = () => invoke<ProvidersOverview>('providers_overview');

export const providerFetchModels = (input: {
  id: string;
  kind: string;
  base_url: string;
  api_key?: string;
  models_url?: string;
}) => invoke<FetchResult>('provider_fetch_models', { input });

export const providerSave = (input: {
  id: string;
  name: string;
  kind: string;
  base_url: string;
  api_key?: string;
  models?: string[];
  /** 分发到 ZCode（不勾 = 从 v2/config.json 移除，列表不再显示） */
  dispatch_zcode: boolean;
  /** 分发到 WorkBuddy（openai-compatible 才写穿；不勾 = 摘除托管条目） */
  dispatch_wb: boolean;
}) => invoke<string>('provider_save', { input });

export const providerDelete = (id: string) => invoke<string>('provider_delete', { id });

export const providerSetDefault = (family: string, key: string) =>
  invoke<void>('provider_set_default', { family, key });

// ─── Claude Code 模型托管（settings.json env 块，单档直写） ───

export interface ClaudeProviderLive {
  base_url: string;
  has_api_key: boolean;
  model: string;
  small_fast_model: string;
  /** ~/.claude.json 是否已跳过首次引导 */
  onboarding_done: boolean;
  /** settings.json 是否已有 env 块 */
  configured: boolean;
  /** 可选模型清单（拉取列表后存 settings.json modelOptions，卡片切换器数据源） */
  model_options: string[];
}

export const claudeProvidersOverview = () =>
  invoke<ClaudeProviderLive>('claude_providers_overview');

/** 从已有 Provider 单选厂商 → 自动写 ~/.claude/settings.json env（key 在 Rust 层回读） */
export const claudeProviderApply = (input: { provider_id: string; model?: string }) =>
  invoke<string>('claude_provider_apply', { input });

/** 厂商内切换模型：只写 ANTHROPIC_MODEL / SMALL_FAST_MODEL（key/base_url 掩码保留） */
export const claudeProviderSwitchModel = (input: {
  base_url: string;
  model: string;
  small_fast_model: string;
}) => invoke<string>('claude_provider_save', { input });

// ─── M5 WB 账号 ───

export interface AccountMeta {
  uid: string;
  uin: string;
  nickname: string;
}

export interface WbSlot {
  id: string;
  label: string;
  uid: string;
  uin: string;
  saved_at: string;
  file_ok: boolean;
}

export interface WbOverview {
  auth_found: boolean;
  current: AccountMeta;
  process_running: boolean;
  wb_installed: boolean;
  slots: WbSlot[];
}

export interface SwitchReport {
  ok: boolean;
  steps: string[];
  error: string | null;
  /** 勾选「复制会话」时的逐会话结果（复制失败不阻塞切号） */
  sessions?: SessionCopyResult[];
}

/** WB 会话（当前账号，切号复制选择用） */
export interface WbSessionInfo {
  id: string;
  title: string;
  custom_title: string | null;
  cwd: string;
  project: string;
  status: string;
  model: string | null;
  updated_at: number;
  jsonl_ok: boolean;
  claw: boolean;
  linked: boolean;
}

export interface SessionCopyResult {
  source_id: string;
  new_id: string;
  title: string;
  /** copied / skipped / failed */
  status: string;
  detail: string;
}

export const wbOverview = () => invoke<WbOverview>('wb_overview');
export const wbSaveSlot = (label: string) => invoke<WbSlot>('wb_save_slot', { label });
export const wbSwitch = (slotId: string, confirmKill: boolean, copySessionIds: string[] = []) =>
  invoke<SwitchReport>('wb_switch', {
    input: { slot_id: slotId, confirm_kill: confirmKill, copy_session_ids: copySessionIds },
  });
export const wbSessionList = (uid: string) => invoke<WbSessionInfo[]>('wb_session_list', { uid });

/** 独立复制：一次把会话复制给多个 WB 账号 */
export interface TargetCopyGroup {
  target_uid: string;
  results: SessionCopyResult[];
}
export interface SessionCopyReport {
  ok: boolean;
  /** WB 运行中且未勾选强杀 → 前端显示勾选项后重试 */
  need_kill: boolean;
  killed: boolean;
  restarted: boolean;
  targets: TargetCopyGroup[];
  error: string | null;
}
export const wbSessionCopy = (sessionIds: string[], targetUids: string[], confirmKill: boolean) =>
  invoke<SessionCopyReport>('wb_session_copy', {
    input: { session_ids: sessionIds, target_uids: targetUids, confirm_kill: confirmKill },
  });
export const wbImportLegacy = () => invoke<number>('wb_import_legacy');
export const wbDeleteSlot = (slotId: string) => invoke<void>('wb_delete_slot', { slot: slotId });
export const wbRenameSlot = (slotId: string, label: string) =>
  invoke<void>('wb_rename_slot', { input: { slot_id: slotId, label } });

// ─── ZCode 账号槽位 + 额度 ───

export interface ZcodeSlot {
  id: string;
  label: string;
  saved_at: string;
  file_ok: boolean;
  /** 当前生效账号（以 DB 激活标记为准；老库回退快照比对） */
  active: boolean;
  /** 快照与当前凭据逐字节一致；凭据加密格式升级后会漂移，仅作提示 */
  snapshot_match: boolean;
}

export interface ZcodeAccountOverview {
  installed: boolean;
  cred_found: boolean;
  /** ZCode.exe 是否正在运行 */
  running: boolean;
  /** 当前 ZCode 配置里额度 Key 所属 provider id（账号标识，不含 Key） */
  quota_account: string;
  slots: ZcodeSlot[];
}

export interface ZcodeSwitchReport {
  ok: boolean;
  steps: string[];
  error: string | null;
}

export const zcodeOverview = () => invoke<ZcodeAccountOverview>('zcode_overview');
export const zcodeSaveSlot = (label: string) => invoke<ZcodeSlot>('zcode_save_slot', { label });
export const zcodeSwitch = (slotId: string) =>
  invoke<ZcodeSwitchReport>('zcode_switch', { input: { slot_id: slotId } });
export const zcodeDeleteSlot = (slotId: string) =>
  invoke<void>('zcode_delete_slot', { slot: slotId });
export const zcodeRenameSlot = (slotId: string, label: string) =>
  invoke<void>('zcode_rename_slot', { input: { slot_id: slotId, label } });
export const zcodeLaunch = () => invoke<void>('zcode_launch');

// ─── CLI 账号槽位（CodeBuddy CLI / ZCode CLI，按环境变量隔离配置目录） ───

export type CliId = 'codebuddy' | 'zcodecli';

export interface CliSlot {
  id: string;
  cli: string;
  label: string;
  slot_dir: string;
  saved_at: string;
  /** 当前激活账号 */
  active: boolean;
  /** 槽位配置目录是否仍在 */
  dir_ok: boolean;
  /** 槽位内是否已有登录态文件 */
  auth_found: boolean;
}

export interface CliOverview {
  cli: string;
  display_name: string;
  /** 隔离环境变量名（CODEBUDDY_CONFIG_DIR / ZCODE_DATA_BASE_DIR） */
  env_var: string;
  live_auth_found: boolean;
  installed: boolean;
  launcher: string;
  slots: CliSlot[];
}

export interface CliSwitchReport {
  ok: boolean;
  steps: string[];
  error: string | null;
}

export const cliAccountsOverview = (cli: CliId) =>
  invoke<CliOverview>('cli_accounts_overview', { input: { cli } });
/** copyLive=true：文件级复制当前登录态；false：新建空目录后用「登录」按钮完成认证 */
export const cliAccountAdd = (cli: CliId, label: string, copyLive: boolean) =>
  invoke<CliSlot>('cli_account_add', { input: { cli, label, copy_live: copyLive } });
export const cliAccountSwitch = (cli: CliId, slotId: string, launch: boolean) =>
  invoke<CliSwitchReport>('cli_account_switch', {
    input: { cli, slot_id: slotId, launch },
  });
export const cliAccountLaunch = (cli: CliId) =>
  invoke<void>('cli_account_launch', { input: { cli } });
export const cliAccountRename = (cli: CliId, slotId: string, label: string) =>
  invoke<void>('cli_account_rename', { input: { cli, slot_id: slotId, label } });
export const cliAccountDelete = (cli: CliId, slotId: string) =>
  invoke<void>('cli_account_delete', { input: { cli, slot_id: slotId } });

export interface QuotaWindow {
  used_pct: number;
  used: number;
  total: number;
  remaining: number;
  reset_at: string;
}

export interface ZcodeQuota {
  plan_level: string;
  /** 额度 Key 来自 config.json 的 provider id（账号标识，不含 Key） */
  account: string;
  h5: QuotaWindow;
  week: QuotaWindow;
}

/** 官方接口实时额度（读 ZCode 配置中的 Coding Plan Key，不展示不落库） */
export const zcodeQuota = () => invoke<ZcodeQuota>('zcode_quota');

export interface WbCreditSummary {
  month_used: number;
  monthly_total: number;
  remaining: number;
}

export const wbCreditSummary = () => invoke<WbCreditSummary>('wb_credit_summary');
export const wbCreditSetTotal = (total: number) =>
  invoke<void>('wb_credit_set_total', { input: { total } });

/** 按账户（uid）的 WB 积分用量（槽位卡片展示用） */
export interface WbAccountCredit {
  uid: string;
  today_used: number;
  month_used: number;
  remaining: number;
  /** 用户为本账户单独设置的当前积分快照（未设置 = null） */
  balance: number | null;
  /** 余额设置时间 */
  balance_set_at: string;
  /** 设置后的已用（剩余 = balance − used_since_set） */
  used_since_set: number;
}
export const wbCreditByAccount = () => invoke<WbAccountCredit[]>('wb_credit_by_account');

/** 每账户当前积分设置（0 或负数 = 清除） */
export const wbCreditSetBalance = (uid: string, balance: number) =>
  invoke<void>('wb_credit_set_balance', { input: { uid, balance } });

// ─── WB 每日签到领积分 ───

export interface WbCheckinStatus {
  uid: string;
  /** 今日是否已领取（null = 查询失败/未知） */
  today_claimed: boolean | null;
  /** 本地记录的最近领取日期与积分 */
  last_date: string;
  last_credit: number;
  /** 凭据来源（当前登录态 / 槽位 xxx） */
  source: string;
  error: string | null;
}

export interface WbCheckinResult {
  uid: string;
  ok: boolean;
  /** claimed=本次领取 / already=今日已领 / failed=失败 */
  status: 'claimed' | 'already' | 'failed' | string;
  credit: number;
  msg: string;
}

export const wbCheckinStatus = () => invoke<WbCheckinStatus[]>('wb_checkin_status');
export const wbCheckinClaim = (uid: string) =>
  invoke<WbCheckinResult>('wb_checkin_claim', { input: { uid } });
export const wbCheckinAutoGet = () => invoke<boolean>('wb_checkin_auto_get');
export const wbCheckinAutoSet = (enabled: boolean) =>
  invoke<void>('wb_checkin_auto_set', { input: { enabled } });

export interface WbCheckinScheduleStatus {
  /** Windows 计划任务是否已注册 */
  exists: boolean;
  /** 已配置的每日触发时间（HH:MM） */
  time: string;
}

export const wbCheckinScheduleStatus = () =>
  invoke<WbCheckinScheduleStatus>('wb_checkin_schedule_status');
export const wbCheckinScheduleSet = (enabled: boolean, time: string) =>
  invoke<string[]>('wb_checkin_schedule_set', { input: { enabled, time } });

// ─── M9 用量 ───

export interface AgentTotal {
  agent: string;
  /** 账号 uid（'' = ZCode 单账号/未归属） */
  account: string;
  calls: number;
  input_tokens: number;
  output_tokens: number;
  cache_read_tokens: number;
  /** 官方逐请求积分（WB rawUsage.credit 与账单同源；ZCode 恒为 0） */
  credit: number;
}

export interface ModelBreakdown {
  agent: string;
  account: string;
  model: string;
  calls: number;
  tokens: number;
}

export interface CurvePoint {
  bucket: number;
  agent: string;
  account: string;
  tokens: number;
}

export interface HeatCell {
  date: string;
  agent: string;
  account: string;
  tokens: number;
  calls: number;
}

export interface UsageOverview {
  range: string;
  totals: AgentTotal[];
  models: ModelBreakdown[];
  curve: CurvePoint[];
  heatmap: HeatCell[];
  /** 日历视图窗口（YYYY-MM-DD 或 YYYY-MM） */
  cal_start: string;
  cal_end: string;
  today: string;
}

export interface MatrixCell {
  date: string;
  agent: string;
  /** 账号 uid（'' = ZCode 单账号/未归属） */
  account: string;
  model: string;
  tokens: number;
  calls: number;
}

export interface UsageAccount {
  agent: string;
  /** 账号 uid（'' = ZCode 单账号/未归属） */
  account: string;
  calls: number;
  tokens: number;
}

export const usageCollect = () =>
  invoke<[number, number, number]>('usage_collect');

export const usageOverview = (range: string) =>
  invoke<UsageOverview>('usage_overview', { range });

export const usageMatrix = () => invoke<MatrixCell[]>('usage_matrix');

export const usageAccounts = () => invoke<UsageAccount[]>('usage_accounts');

// ─── cc-switch 备份导入（另一台电脑的用量并账） ───

/** 导入报告（Rust ImportReport 镜像；token 单位均为 tokens） */
export interface CcsImportReport {
  /** 明细表总行数 / 本次新插入事件数 */
  detail_total: number;
  detail_new: number;
  /** 日汇总有效行数 / 合成事件数（30 天前的老数据只有汇总） */
  rollup_total: number;
  rollup_new: number;
  /** 两段数据的本地时间范围（无数据为 null） */
  detail_range: [string | null, string | null];
  rollup_range: [string | null, string | null];
  /** 按 agent 汇总本次新导入的 token */
  by_agent: {
    agent: string;
    events: number;
    input_tokens: number;
    output_tokens: number;
    cache_read_tokens: number;
  }[];
}

export const usageImportCcswitch = (path: string) =>
  invoke<CcsImportReport>('usage_import_ccswitch', { path });

// ─── 在线更新 ───

export interface UpdateCheckInfo {
  current: string;
  latest: string;
  has_update: boolean;
  tag: string;
  asset_name: string;
  asset_url: string;
  release_url: string;
}

export const updateCheck = () => invoke<UpdateCheckInfo>('update_check');

export const updateInstall = (info: { tag: string; asset_name: string; asset_url: string }) =>
  invoke<void>('update_install', { input: info });

/** 更新代理（设置岛）：检测与下载共用，空 = 直连 */
export const updateProxyGet = () => invoke<string>('update_proxy_get');
export const updateProxySet = (url: string) => invoke<void>('update_proxy_set', { url });

// ─── M7 Skill 市场 ───

export interface MarketSkill {
  name: string;
  description: string;
  source: string;
  source_name: string;
  installed: boolean;
}

export interface MarketCatalog {
  skills: MarketSkill[];
  warnings: string[];
}

export const marketRefresh = () => invoke<MarketCatalog>('market_refresh');

export const marketInstall = (name: string) =>
  invoke<MarketCatalog>('market_install', { name });

// ─── M6 Memory ───

export interface MemoryFile {
  id: string;
  label: string;
  path: string;
  agent: string;
  readonly_default: boolean;
  size: number;
  updated: string;
}

/** 已注册项目（v2.6 精简版：init/sync/蒸馏移交 memory-bridge skill，仅浏览管理） */
export interface ProjectBrief {
  path: string;
  name: string;
  /** .ai/MEMORY.md 是否就绪 */
  ai_ready: boolean;
}

export interface MemoryListItem {
  name: string;
  path: string;
  size: number;
  updated: string;
}

export const memoryGlobalList = () => invoke<MemoryFile[]>('memory_global_list');
export const memoryRead = (path: string) => invoke<string>('memory_read', { path });
/** 用资源管理器打开本地路径（文件 → 定位选中；目录 → 直接打开） */
export const revealPath = (path: string) => invoke<void>('reveal_path', { path });
/** 导入项目（用户手动选择目录；v2.5 起项目注册表为纯手动制） */
export const projectImport = (path: string) => invoke<string[]>('project_import', { path });
/** 列出项目 .ai/memory/ 下的记忆文件 */
export const memoryFilesList = (project: string) =>
  invoke<MemoryListItem[]>('memory_files_list', { project });
/** 删除记忆文件（先备份到 backups/memory/） */
export const memoryFileDelete = (path: string) => invoke<string>('memory_file_delete', { path });
/** 重命名记忆文件（自动补 .md 后缀；重名拒绝） */
export const memoryFileRename = (path: string, name: string) =>
  invoke<string>('memory_file_rename', { path, name });
export const memoryWrite = (path: string, content: string, allowZcodeAgents: boolean) =>
  invoke<void>('memory_write', { input: { path, content, allow_zcode_agents: allowZcodeAgents } });
export const memoryGlobalUnify = () => invoke<string[]>('memory_global_unify');
export const projectsList = () => invoke<ProjectBrief[]>('projects_list');

// ─── 知识层（全局记忆双层之二：KNOWLEDGE.md + knowledge/<主题>.md，不注入按需检索） ───

/** 知识层文件列表（KNOWLEDGE.md 索引置顶 + knowledge/<主题>.md；缺失骨架幂等补齐） */
export const knowledgeList = () => invoke<MemoryListItem[]>('knowledge_list');
/** 新建知识主题文件（knowledge/<主题>.md，自动补 .md 后缀；返回新路径） */
export const knowledgeCreate = (name: string) => invoke<string>('knowledge_create', { name });
/** 删除知识主题文件（先备份到 backups/memory/；KNOWLEDGE.md 索引不可删） */
export const knowledgeFileDelete = (path: string) => invoke<string>('knowledge_file_delete', { path });
/** 重命名知识主题文件（自动补 .md 后缀；重名拒绝；KNOWLEDGE.md 索引不可改名） */
export const knowledgeFileRename = (path: string, name: string) =>
  invoke<string>('knowledge_file_rename', { path, name });

// ─── 会话检索（vault 引擎：FTS5 跨 agent 全文索引，默认关；正文只进独立索引库） ───

export interface VaultAgentStat {
  agent: string;
  sessions: number;
  messages: number;
}

export interface VaultStatus {
  enabled: boolean;
  agents: VaultAgentStat[];
  total_sessions: number;
  total_messages: number;
  db_bytes: number;
  db_path: string;
}

export interface VaultSearchHit {
  agent: string;
  session_id: string;
  title: string;
  cwd: string | null;
  updated_at: string | null;
  message_count: number;
  file_path: string;
  presence: 'present' | 'missing';
  snippet: string;
  role: string;
  ts: string | null;
}

export interface VaultAgentScanReport {
  agent: string;
  sessions_touched: number;
  messages_indexed: number;
  rescanned: boolean;
  error: string | null;
}

export interface VaultReindexReport {
  agents: VaultAgentScanReport[];
  sessions_indexed: number;
  messages_indexed: number;
  elapsed_ms: number;
}

export const vaultStatus = () => invoke<VaultStatus>('vault_status');
export const vaultSetEnabled = (enabled: boolean) =>
  invoke<VaultStatus>('vault_set_enabled', { enabled });
export const vaultSearch = (query: string, agent?: string, limit?: number) =>
  invoke<VaultSearchHit[]>('vault_search', {
    input: { query, agent: agent ?? null, limit: limit ?? 30 },
  });
export const vaultReindex = () => invoke<VaultReindexReport>('vault_reindex');
export const vaultPurge = () => invoke<string>('vault_purge');

// ─── 跨 agent 会话交接（handoff：摘要 + 任务状态 + 接续指引 → .ai/handoff/） ───

export interface VaultHandoffReport {
  doc_path: string;
  agent: string;
  session_id: string;
  title: string;
  cwd: string | null;
  message_count: number;
  resume_hint: string | null;
  written_to: 'project' | 'exports';
}

export const vaultHandoff = (sessionId: string, agent?: string, to?: string) =>
  invoke<VaultHandoffReport>('vault_handoff', {
    input: { session_id: sessionId, agent: agent ?? null, to: to ?? null },
  });

// ─── 解绑域（Setting 岛「解绑与卸载」卡片） ───

export interface UnbindReport {
  steps: string[];
  failed: number;
  backup_dir: string;
  /** 已处于解绑状态（幂等跳过） */
  already_unbound: boolean;
}

export const unbindStatus = () => invoke<boolean>('unbind_status');
export const unbindRun = () => invoke<UnbindReport>('unbind_run');
/** 重新接管：清解绑标志 → skills 迁移 → MCP 同步 → 全局记忆统一 */
export const unbindReclaim = () => invoke<string[]>('unbind_reclaim');
