# AGENTS.md — AI 编码代理项目说明

面向 AI 编码代理（ZCode / WorkBuddy 等）的项目指南。修改代码前请先读完本文。

## 项目概述

**AgentHub**（v0.7.5）— AI Agent 统一管理工具（Tauri 2 Windows 桌面应用）：**monorepo 插件化
架构**（Cargo workspace：packages/core 共享内核 + packages/{workbuddy,zcode,claude,codex,trae,gemini,dsh}
插件包 + src-tauri 壳；社区可按 AgentAdapter 接口新增 packages/<id> 插件包），提供
Skills / MCP / 第三方模型 / 多账号 / Memory / 用量分析一站式管理台，替代已卸载的 cc-switch。
中央仓库一份配置、分发到各已启用插件端。

- 技术栈：**Tauri v2 + React 19 + TypeScript + Zustand + UnoCSS + ECharts 6（按需导入）+
  SQLite（rusqlite bundled）+ reqwest 0.12（blocking + rustls-tls）+ pnpm；
  Rust 侧 Cargo workspace（根 Cargo.toml + packages/* + src-tauri，.cargo/config.toml 钉
  target-dir=src-tauri/target 保持 CI/产物路径不变）**
- 中央存储：`~/.agenthub/`（agenthub.db 单一事实源 + skills/ 中央仓库 + backups/ 时间戳备份
  + market-cache/ + updates/ 在线更新下载区）
- UI：Islands 布局 + 侧栏 8 岛（**Usage / Account / Skill / MCP / Model / Memory / Plugin /
  Setting**，单数文案定版）+ 明暗双主题（CSS variables，明/暗/跟随系统三态）
- 外壳：自绘标题栏（decorations:false）+ 托盘（打开面板/退出，默认关到托盘）+ 单实例插件
  （二次启动唤起已有窗口）+ 开机自启（tauri-plugin-autostart）
- 里程碑：M0-M9 全部落地；在线更新已上线；数据侧已对齐双 Agent 官方口径
  （ZCode 累计 19 亿 / WB 请求级 24.5 亿）

## AI 记忆统一存放（硬性）

本项目记忆统一走 `.ai/`：主题层（`开发方案/`）+ 记忆层（`memory/` 按主题归档）。
`.ai/` 与 `local_docs/` 已 gitignore，仅本地保存。各 agent 会话结束时把做了什么/为什么记入
`.ai/memory/YYYY-MM-DD-memoryTitle.md`（如 `2026-11-26-antd组件库踩坑记录.md`，同一主题追加进
已有文件），每条记录标注记录人与时间（`- [YYYY-MM-DD HH:MM @agent名] ...`）。
这是 AgentHub 自身桥接机制的第一个样板项目。

<!-- agent-hub:start -->
本项目所有 AI agent 共享记忆位于 `.ai/`：
- 开始任务前，先读 `.ai/MEMORY.md` 和 `.ai/memory/` 下与任务相关的记忆文件
- 完成实质工作后，记入 `.ai/memory/`（按主题归档，同一主题追加进已有文件，不要按日期重复建文件）：
  - 文件名规范：`YYYY-MM-DD-memoryTitle.md`，如 `2026-11-26-antd组件库踩坑记录.md`
  - 同一文件可能被多个 agent 先后补充，每条记录必须标注记录人与时间：
    格式 `- [YYYY-MM-DD HH:MM @agent名] 记录内容`，如 `- [2026-11-26 14:30 @claude] ...`
- 稳定的项目约定写入 `.ai/PROJECT.md`
<!-- agent-hub:end -->

## 常用命令

```bash
pnpm install          # 安装依赖
pnpm tauri:dev        # Tauri 桌面开发（Rust + 前端热更）
pnpm dev              # 仅前端（浏览器预览，默认按桌面外壳渲染，?desktopTitlebar=0 关闭模拟）
pnpm build            # tsc --noEmit + vite build（提交前必须通过）
pnpm build:exe        # 打包：tauri build —— Windows amd64 exe + NSIS 安装包（安装版定版）
```

无头验收命令（不启 GUI，打印 JSON / 文本报告）：

```bash
agenthub.exe --migrate [--link-mode symlink|junction|copy]   # M1 skills 迁移
agenthub.exe --sync-mcp [--adopt]                            # MCP 收编 + 双端同步
agenthub.exe --fetch-models <provider-id>                    # /v1/models 候选链
agenthub.exe --wb-status / --wb-save-slot <label>            # 账号岛探测/存槽位
agenthub.exe --wb-sessions                                   # 列当前账号会话（sessions.rs）
agenthub.exe --wb-copy-test <session-id> <target-uid>...    # 会话复制演练，支持多目标（配 USERPROFILE 重定向沙盒）
agenthub.exe --usage-collect [range]                         # 用量采集（插件钩子分发）+ 聚合
agenthub.exe --plugin-list / --plugin-set <id> <install|uninstall|enable|disable>
                                                             # 插件生命周期（列表 / 安装卸载启停）
agenthub.exe --claude-setup --base-url <url> --api-key <key> [--model <m>] [--small-model <m>]
                                                             # Claude Code 模型托管一步到位（settings.json env + 跳过引导）
agenthub.exe --import-ccswitch <备份文件路径>                 # cc-switch SQL 备份用量导入（明细+30天前日汇总，ccs: 前缀幂等）
agenthub.exe --market-refresh                                # Skill 市场目录刷新
agenthub.exe --export-skill <skill名>                        # skill 打包为 zip（分发无 AgentHub 用户）
agenthub.exe --unify-memory                                  # 全局记忆统一：真身 ~/.agenthub/MEMORY.md + 双端建链
agenthub.exe --vault-reindex / --vault-search <词> [--agent <id>] [--limit <n>]
                                                             # 会话检索索引（增量）/ 跨 agent 会话正文全文检索
agenthub.exe --vault-status / --vault-enable on|off / --vault-purge
                                                             # 索引状态 / 开关（默认关，正文只进独立索引库）/ 一键销毁
agenthub.exe --checkin                                       # WB 全账号每日签到领积分（幂等；由 Windows 计划任务
                                                             # AgentHubWorkBuddyCheckin 定时触发 —— Account 岛
                                                             # 「定时领取」开关管理注册/时间，AgentHub 无需运行，错过补跑）
agenthub.exe --vault-handoff <session-id> [--agent <id>] [--to <agent>]
                                                             # 跨 agent 会话交接：摘要+任务状态+接续指引
                                                             # → <项目>/.ai/handoff/（无 cwd 兜底 exports/handoff/）
```

## 目录结构

```
packages/core/          agenthub-core 共享内核
  src/adapters/mod.rs   AgentAdapter trait（caps / skills 域 / MCP 域 / collect_usage 采集钩子 /
                        Memory 域 5 钩子 / skills 联动 2 钩子 / auth_found）+ OnceLock 注册表
                        （registry_init 一次性收编，组装层启动首行调用）
  src/store.rs          SQLite 单一事实源 + 增量迁移（v1.x ~ v2.1：plugin_state.installed 安装态）
  src/plugins.rs        插件生命周期管理器：installed（默认全装，卸载联动停用，数据保留可重装）+
                        enabled 启停 + active_ids/active_adapters 门控（installed && enabled）+
                        require_enabled（文案区分已卸载/已停用）
  src/{mcp,migrate}.rs  引擎（注册表驱动，零 agent 知识；MCP 合并式写入 / M1 并集导入建链）
  src/usage.rs          用量引擎：互斥/进度事件/游标读写/聚合概览矩阵；采集经
                        AgentAdapter::collect_usage 钩子分发各插件包，引擎不感知具体 agent
  src/{modelfetch,market,update,memory,commands,fsutil}.rs
                        通用域：模型候选链 / Skill 市场 / 在线更新 / Memory（注册表驱动全局
                        记忆 + 知识层知识库 KNOWLEDGE.md + knowledge/ + .ai/ 文件浏览管理；
                        v2.6 起项目桥接 init/sync/蒸馏移交 memory-bridge skill）/
                        IPC 命令 / 软链三级策略 + 原子写 + 备份 + fnv1a
  src/{vault,handoff}.rs
                        会话检索（FTS5 跨 agent 全文索引，默认关，正文只进独立索引库）+
                        跨 agent 会话交接（摘要+任务状态+接续指引 → .ai/handoff/）；
                        会话源经 AgentAdapter::session_sources 钩子分发
  src/skillpack.rs      内置 skill 编译期嵌入（builtin-skills/）启动落盘 + 版本化升级
                        （BUILTIN_VERSIONS 版本号比对，老安装/低版本 → 备份到 backups/skillpack-<ts>/
                        后覆盖，版本记 app_settings skillpack.<name>.version）+ skill 导出 zip
                        （~/.agenthub/exports/，GUI 按钮 + --export-skill）
builtin-skills/         内置 skill 源（memory-bridge），skillpack 编译期 include_str 嵌入
packages/workbuddy/     agenthub-plugin-workbuddy：adapter.rs（逐项链 + mcp.json disabled）+
                        account/sessions/checkin + quota_wb（积分）+ usage_wb（projects jsonl
                        请求级采集 + 快照兜底 + 账号回填）+ provider_wb（models.json 写穿）
packages/zcode/         agenthub-plugin-zcode：adapter.rs（整目录链 + cli config enabled）+
                        zaccount + quota_zcode（Coding Plan 官方额度）+ usage_zcode（db.sqlite
                        model_usage 全量账本）+ provider_zcode（v2 直写 + fetch/default 命令）+
                        skills（插件自带技能展示）
packages/claude/        agenthub-plugin-claude：adapter.rs（整目录链 + claude.json mcpServers
                        在场即启用）+ usage_claude（projects jsonl 采集）+ provider_claude
                        （settings.json env 模型托管）+ ccsimport（cc-switch 备份导入）
packages/codex/         agenthub-plugin-codex：adapter.rs（~/.codex/skills 整目录链 +
                        AGENTS.md 记忆；MCP TOML / 用量待接）
packages/trae/          agenthub-plugin-trae：adapter.rs（~/.trae/skills 逐项链 +
                        %APPDATA%\Trae\User\mcp.json MCP，候选 Trae CN / TRAE SOLO CN；用量待接）
packages/gemini/        agenthub-plugin-gemini：adapter.rs（~/.gemini/skills 整目录链 +
                        experimental.skills 自动开 + settings.json mcpServers（httpUrl/url 映射）
                        + GEMINI.md 记忆）
packages/dsh/           agenthub-plugin-dsh：adapter.rs（DeepSeek Harness；$DSH_HOME 默认 ~/.dsh，
                        skills 整目录链 + ~/.dsh/mcp.json mcpServers（stdio/streamableHttp）
                        + ~/.dsh/AGENTS.md 记忆）
packages/codebuddy/     agenthub-plugin-codebuddy：adapter.rs（CodeBuddy Code CLI；skills 整目录链
                        ~/.codebuddy/skills → ~/.agenthub/skills；MCP/记忆/用量待接）
src-tauri/              agenthub 壳：tauri 窗口/托盘/单实例/自启 + PLUGINS 注册（init_plugins
                        首行必调）+ generate_handler 跨 crate 命令装配 + bridge.rs（providers 域
                        ZCode×WB 跨插件编排桥；Key 只在 Rust 层流转）
  src/main.rs           无头模式入口（--migrate 等；首行 init_plugins）
.github/workflows/release.yml   tag v* 或手动触发 → Windows amd64 NSIS 安装包 → GitHub Release
（.cargo/config.toml 钉 target-dir=src-tauri/target：CI 产物路径与本地脚本零改动）

### 插件接入指南（新增 agent = 一样的写法）

1. 新建 packages/<id>/ crate：实现 AgentAdapter（caps 按需裁剪 + collect_usage 采集 +
   Memory/Skills 可选钩子）+ 专属功能域与 #[tauri::command]；pub static 暴露适配器单例。
2. src-tauri：PLUGINS 数组加一项（registry_init 收编）+ generate_handler! 加命令路径 +
   Cargo.toml 依赖一行。
3. 前端 src/agents.ts 补身份（名称/默认色）+ theme.css 加 --color-agent-<id> 双主题变量。
   参考样板：packages/claude（最新、最小完整示例）。
```

## 关键约定（改代码必读）

1. **打包为 NSIS 安装版**：`bundle.targets: ["nsis"]` + `pnpm build:exe`（tauri build，产出
   `bundle/nsis/AgentHub_{version}_x64-setup.exe`）；NSIS 走默认 currentUser 免管理员提权（同
   whf-stock-board）。2026-10-31 起定版：旧「exe-only（targets:[] + --no-bundle）」方案已废弃
   （历史坑：本版本 CLI 不接受 `--bundles none` / `"none"`，exe-only 曾用空数组 + `--no-bundle` 实现）。
2. **Tauri IPC 多单词参数**一律收进单个 `input` 结构体（serde 自控），禁止散参 ——
   本版本 IPC 对 snake/camel 大小写映射不稳（踩过 `missing required key base_url`）。
3. **写目标文件三步**：备份到 `~/.agenthub/backups/<域>-<时间戳>/` → 原子写（tmp+rename）→
   JSON 可解析校验；失败回滚。MCP 是合并式写入（只覆盖托管字段，timeout/headers 等非托管字段保留）。
4. **隐私红线**：WB auth 文件只做文件级复制永不读内容 —— **唯一例外**：checkin.rs 每日签到
   需在内存中解密 accessToken（atRestSecretKey 经 ELECTRON_RUN_AS_NODE 调 WB 自身取回，
   AES-256-GCM + 固定 AAD；token/密钥只存内存，永不落库/写盘/写日志/回传前端）；
   usage 日志只取 usage/元数据字段，request.messages / response.text 正文永不入库；
   API Key 只存 ZCode 目标文件、不落 AgentHub 库。
5. **用量数据源（实测定版，勿回退）**：
   - ZCode：`~/.zcode/cli/db/db.sqlite` 的 `model_usage` 表（SUM(input)=18.87 亿 ≈
     官方 18.9 亿；request_id = 主键 id 幂等去重）。**行数游标快检**（append-only 账本，
     `usage_cursor` 记行数，行数不变零成本跳过，变化才全表重扫）。rollout jsonl 已废弃，
     历史事件已一次性清除
   - WB：`~/.workbuddy/projects/**/*.jsonl` 的 `providerData.rawUsage/usage`（请求级真实 usage；
     rawUsage.credit = 官方积分，与账单同源；prompt_tokens 含缓存命中 → input = prompt − 命中）
   - 字节偏移增量解析（append-only 续扫；仅文件变短/轮转才从 0 重扫，INSERT OR IGNORE 幂等兜底）
     + request_id 去重。注意：旧「mtime 变化从 0 重扫」方案已废弃（WB 活跃会话大文件整读整解析，
     采集动辄 20s+，2026-11-24 性能定版）
6. **采集不卡 UI**：usage 命令全部 async + 分批短锁（400 条/批）+ `usage-collect-progress`
   事件推前端进度条（emit_progress 节流：百分比变化且间隔 ≥300ms 才发）+ COLLECTING 原子互斥防重入；
   应用启动即后台常驻线程独立 WAL 连接采集（启动全量一次，之后每 60s 增量巡检，不依赖页面
   打开；**后台巡检传 app=None 静默** —— 进度事件只对手动「刷新」出现，否则每 60s 弹进度条
   纯打扰）；历史永久留存 `~/.agenthub/agenthub.db`，卸载双 Agent 后仍可查
6.5. **IPC 命令一律 async（硬性）**：sync 命令在主线程执行，内部任何阻塞 IO/子进程
   （tasklist / 文件扫描 / DB）都会冻结窗口消息泵 →「未响应」假死。全部 `#[tauri::command]`
   用 `pub async fn`（非 Result 返回也要包 Result）；长阻塞（usage_collect / checkin / 网络）
   一律 `spawn_blocking`；Store::open 已设 busy_timeout=5s（WAL 多连接并发写必需）。
   process_running() 有 3s 缓存，勿在命令里裸跑 tasklist。
6.6. **Usage 性能三件套（2026-11-24 定版）**：① `usage_daily` 预聚合表（日×agent×account×model，
   采集有新增时重建；matrix/日历只读预聚合，勿回退全表 GROUP BY）；② 前端 Usage 数据
   localStorage 持久化（key `agenthub.usageCache.v1`，先渲染后更新；采集由后台线程负责，
   前端只查库，手动「刷新」按钮才触发 usage_collect）；③ 所有页面轮询 30s + visibilitychange
   感知（窗口隐藏暂停、恢复可见立即刷），防后台定时器积压导致切回前台齐发卡顿
7. **软链策略（适配器声明）**：ZCode 整目录链 → `~/.agenthub/skills`；WB 逐项链 —— 由
   AgentAdapter::skills_link() 声明，引擎不硬编码；symlink 探测失败降级 junction；
   所有替换先备份实目录。注意 WB 是「活端」会自发重写 skills 目录打掉软链（云同步/CDN 下载），
   ZCode 是「静端」—— WB 侧 diverged 巡检是已知待办
8. **Skill 市场安装语义**：一律先进中央仓库再分发；「未添加 ≠ 禁用」——单端独有 server 不铺到另一端
8.5. **可插拔插件语义（2026-11-03 monorepo 定版）**：每个插件 = 一个独立包（packages/<id>，内置随应用分发）。**默认全部安装**（plugin_state.installed=1）；**卸载** = installed=0 联动停用，全岛隐藏 + 门控全关，数据保留可重装；重装恢复启用。共享引擎门控统一走 active_ids/active_adapters（installed && enabled）。首次运行新适配器自动补行（installed=1，enabled 按本机安装探测）。IPC 与 DB 中的 agent 一律用稳定 id 字符串（"workbuddy"/"zcode"/"claude"/社区自定义），前端经 src/agents.ts 渲染身份色。
9. **在线更新链路（NSIS 安装版，仓库已公开全匿名）**：update_check 检测双通道（302 重定向主通道，
   免匿名 API 限流 → 公开 API 兜底，资产 `AgentHub_v*_x64-setup.exe`）→ update_install reqwest
   直连下载安装包到 `~/.agenthub/updates/`（真实进度事件 `update-download-progress`）→ NSIS
   `/S /D={原目录}` 静默装回 + start 重启；版本徽标在标题栏（gh CLI 通道随私有仓库时代于
   2026-10-31 移除）
10. **新增 Rust 依赖**（如有）：注意用户机器 rustc 1.98 / cargo 邻域源（rsproxy），锁小版本防漂移
11. `pnpm build`（tsc 严格模式）与 `cargo check` 双绿才算编译通过；UI 文案中文为主

## 发布流程

1. 提交遵循 conventional commits（feat: / fix: / refactor: …）——Release 描述由提交主题自动生成。
2. 本地 `pnpm build:exe` 点验通过后，打 tag 推送（版本号以 `src-tauri/tauri.conf.json` 为准，
   与 package.json 保持同步）：`git tag v0.2.0 && git push origin v0.2.0`。
3. GitHub Actions（`.github/workflows/release.yml`）：tag 触发（或 workflow_dispatch 手动触发补传）；
   守卫 tag 必须在 main 分支历史上；windows-latest 构建 amd64 NSIS 安装包 → 生成带编号变更列表 →
   创建 Release 并上传 `AgentHub_v*_x64-setup.exe`（Release 说明含 SmartScreen 无签名提示话术）。

## 踩坑备忘（摘要，详见 .ai/memory/2026-10-31-AgentHub启动与迁移.md）

- rusqlite `last_insert_rowid()` 在 ON CONFLICT UPDATE 路径不可靠 → upsert 后显式 SELECT。
- SELECT 列与 `row.get` 索引一一对应（加列后全体 +1）。
- `bundle.targets` 不接受 "none"；旧 exe-only 方案 = 空数组 + `--no-bundle`（2026-10-31 起改 NSIS 安装版）。
- NSIS 静默更新：`/S /D=<dir>` 中 `/D=` 必须是最后一个参数且不加引号（NSIS 取到行尾）；cmd 链
  整条命令必须 `CommandExt::raw_arg` 原样传（普通 arg 会转义出 `\"`，cmd 不认）；spawn 后延迟
  500ms 再 `app.exit(0)`，别把 cmd 链一并带走（复用 whf-stock-board 实证参数）。
- 打包前必须 `taskkill agenthub.exe`（运行中的 exe 拒绝替换，os error 5）。
- sed 改过的文件必须重新 Read 再 Edit。
- Tauri dev 端口 1420 被残留 vite 占用时 netstat 定位 taskkill。
- `CommandExt::creation_flags` 必须每个文件单独 `use std::os::windows::process::CommandExt`。
- `chrono` 时间戳转换需 `use chrono::TimeZone` trait；子串搜索用 `str::contains` 而非 slice。
- ECharts 条件渲染下图表容器要用 callback ref（[] 依赖时普通 ref 为 null）。
