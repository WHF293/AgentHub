# 项目记忆工作流：init / sync / consolidate

> 执行三个项目级动作前必读（概要与动作词解析见 SKILL.md「调用参数」）。
> 注入桥接块前另必读 `bridge-blocks.md`；接管自带记忆前另必读 `takeover-native-memory.md`。
> 所有写操作备份先行：改 `AGENTS.md` / `CLAUDE.md` / `MEMORY.md` 前备份到 `.ai/backups/`。

## init —— 项目接入记忆桥接

1. 检查项目根是否已有 `.ai/`（有则跳过创建，幂等）。
2. 创建 `.ai/` 结构（各目录已存在则跳过，幂等）：
   - `.ai/PROJECT.md` —— 模板：`# PROJECT\n\n（技术栈 / 目录结构 / 常用命令 / 规范 —— 稳定事实写这里）`
   - `.ai/MEMORY.md` —— 按 references/memory-index-spec.md 的模板创建（示例行不落盘）
   - `.ai/memory/` 目录（记忆文件由首次记录时按主题创建，不预建；归档索引
     `.ai/memory/_index/archive.md` 在索引首次溢出 20 条时创建，不预建）
   - 文档与资产目录：**先探测项目既有约定**——已有则沿用既有名称与分类，不新建重复目录；
     无约定（全新项目）→ 按 project-docs 默认创建 `.ai/dev-plans/` `.ai/requirements/`
     `.ai/ui-drafts/` `.ai/resources/` `.ai/test-cases/` `.ai/tmp/`（用户另有偏好则按用户命名）
   - `.ai/backups/` 目录（写前备份区）
3. 向指令文件注入桥接块：**注入前必读 references/bridge-blocks.md**（原文 + 幂等规则 + 旧版判定）。
4. **将 `.ai/` 追加进项目 `.gitignore`**（幂等：不存在该行才追加；无 `.gitignore` 则创建）。
5. **接管本端自带记忆**：**执行前必读 references/takeover-native-memory.md**（Claude Code 接管细则）。
   概要：仅当本机存在该端记忆目录时执行——先按闸门搬存量（`~/.claude/projects/<slug>/memory/`）
   → 项目级 `.claude/settings.local.json` 写 `autoMemoryEnabled: false` 关闭自带记忆 → 征得同意后向
   `~/.claude/CLAUDE.md` 注入全局桥接块；想保留其自动记忆的用 `autoMemoryDirectory` 改道到
   `.ai/claude/`。其他端无官方开关，靠桥接块约束 + consolidate 收编。
6. 输出步骤清单。

## sync —— 漂移检测与恢复

1. **桥接块**：对项目内每个指令文件——标记块缺失 / 残缺 → 补回；内容是旧版 → 标记内整块替换为新版；
   用户级指令文件里的全局桥接块（用户同意过才存在）缺失 / 旧版 → 同样补回。
   幂等规则与旧版判定见 references/bridge-blocks.md；改前备份到 `.ai/backups/`。
2. **索引完整性（孤儿检测）**：列出 `.ai/memory/` 下全部 `.md`，逐个确认文件路径出现在
   `.ai/MEMORY.md` 或 `memory/_index/*.md`（含归档索引 `memory/_index/archive.md`；`memory/_index/`
   与 `memory/README.md` 类目录说明不检测）。缺失的读文件内容后补索引行；索引行指向的文件已不存在
   则删该行。改 `MEMORY.md` / 归档索引前备份到 `.ai/backups/`。
3. **索引滚动归档（20 条上限）**：核对 `.ai/MEMORY.md` 的「## 索引」区，只保留最近更新的 20 条
   （旧→新，最近增改在末尾）；超出的按原样从最上面迁出到 `memory/_index/archive.md` 的「## 索引（归档）」
   末尾，并确保 `MEMORY.md` 索引区末尾有固定归档入口行（不计入 20 条）。首次溢出时按
   references/memory-index-spec.md 创建归档文件。改前同时备份 `MEMORY.md` 与归档文件到 `.ai/backups/`。
4. **自带记忆回写检查**（Claude Code）：init 后 `~/.claude/projects/<slug>/memory/` 又有新增 / 修改
   → 开关失效或被 `/memory` 切回：按 consolidate 蒸入 `.ai/`，补回 `autoMemoryEnabled: false`，
   提示用户重开会话验证。
5. 输出：补回 / 替换的桥接块，补上 / 删除的索引行，滚动归档的条目，自带记忆的回写情况。

## consolidate —— 蒸馏自动沉淀 → `.ai/MEMORY.md`（含 Dreaming 深度整理）

1. 收集蒸馏源（多端，存在才读）：`.workbuddy/memory/*.md`（WorkBuddy 按日日志）、
   `~/.claude/projects/<项目路径slug>/memory/*.md`（Claude Code 自动记忆）、
   项目内其他 agent 自动沉淀目录（发现即纳入）。
2. 行级去重：与 `.ai/MEMORY.md` 现有行对比（trim 后精确匹配），跳过标题行与长度 ≤8 的行。
3. **有效性闸门**：候选行逐条过「有效记忆判定」（见 SKILL.md「记忆规范」），无效行不蒸入；
   排障类只保留根因与结论行。
4. bullet 归一：源行不是 `- ` 开头则加前缀；能提炼出场景的写成 `- **场景 / 关键词**：结论`。
5. 按来源分段追加，段头标注日期与来源：`## 蒸馏 · YYYY-MM-DD · 来源: <agent>`；来源是独立文件
   且保留不删的，改为索引行（`→ `memory/文件.md`：结论`）。
6. 写 `.ai/MEMORY.md`（及归档索引）前先备份到 `.ai/backups/`；写入 / 增改索引行后执行
   references/memory-index-spec.md 的「滚动保留：20 条 + 归档索引」（新增或改动的索引行放末尾，
   超 20 条把最旧的按原样滚入 `memory/_index/archive.md`，并保留固定归档入口行）。
7. **Dreaming 深度整理**（蒸馏后顺势执行；改 `.ai/MEMORY.md` 或主题文件前同样先备份）：
   - **矛盾检测**：新结论与既有条目冲突时**不删旧条目**——标注 `（已被「<新结论>」取代，YYYY-MM-DD）`；
     两说并存无法判定时留给用户裁决，不静默改写。
   - **核对纠错（Correct）**：可疑条目回溯 Transcripts 层（各端会话日志，只读、永不直接蒸入正文）
     与项目 git / 代码核对；确认过时 / 有误的，以 `- [YYYY-MM-DD HH:MM @agent 核对] ...` 追加修正行。
   - **溯源回填（Backfill）**：条目缺溯源子行但能在 Transcripts 层按时间戳 / 关键词匹配到来源会话的，
     回填溯源行（格式与各端取法见 references/session-tracing.md；只回填指针，守只读铁律）；
     匹配不到就不回填，不脑补。
   - **提升顶层（Promote）**：多个主题文件重复出现的结论提为 `## 速查结论`（原文保留在主题文件）；
     桥接块本身不改（属 init / sync 职责）。
8. 输出：蒸入 / 跳过行数，矛盾处理清单，核对与提升的条目，回填溯源的条目。
