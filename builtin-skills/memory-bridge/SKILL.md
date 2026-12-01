---
name: memory-bridge
description: AI 记忆统一管理：项目记忆 .ai/ 桥接（init / sync / consolidate）+ 全局记忆统一 + 六大 agent 记忆机制速查。当需要为项目建立跨 agent 共享记忆、注入记忆桥接块、蒸馏各 agent 自动沉淀的记忆、统一全局记忆，或被问及 Claude Code / Codex / ZCode / WorkBuddy / Trae / Antigravity 的记忆规则时使用。
---

# memory-bridge · AI 记忆统一管理

一套 `.ai/` 项目记忆规范 + 全局记忆统一，让同一个项目的记忆被所有 AI agent
（Claude Code / Codex / ZCode / WorkBuddy / Trae / Antigravity）读写共享。
**零依赖、独立运行**：init / sync / consolidate / 写记忆闸门全部是纯文本操作，不依赖 AgentHub；
AgentHub 只是可选增强（提供 Memory 岛 GUI 与全局统一的确定性入口）。

## 核心理念（两条主线）

1. **项目记忆 `.ai/` 桥接**（项目级，跨 agent 共享，**不进 Git，仅本机**）：
   手写规则层（`.ai/` 目录 + 桥接块）承担「跨 agent 共享记忆」——与各家自动记忆层的差异
   不在于本机与否（它们也全是本机），而在于**跨 agent + 纯 markdown 透明可查看可编辑 +
   用户完全可控**；自动记忆层对用户是黑盒（ZCode 甚至不可查看）。
2. **全局记忆统一**（用户级，跨项目，可选动作）：
   单一真身 + 各 agent 用户级记忆文件建符号链接，任一端保存全局记忆都落同一份。

## 记忆规范（本 skill 的灵魂，各 agent 执行时必须遵守）

- **读**：开始任务前，先读 `.ai/MEMORY.md` 和 `.ai/memory/` 下与任务相关的记忆文件；
  领到新需求时，先探测项目文档目录的命名与分类（以项目实际为准，可能是 `dev-plans/`、
  `开发方案/` 或项目自定义的其他名字），查是否已有相关方案与需求稿 / UI 稿。
- **写**：完成实质工作后**先过有效性判定**（见下），通过才记入 `.ai/memory/`：
  - **按主题归档**：文件名 `YYYY-MM-DD-memoryTitle.md`（如 `2026-12-01-antd组件库踩坑记录.md`）；
    同一主题**追加进已有文件**，不要按日期重复建文件。
  - 每条记录标注记录人与时间：`- [YYYY-MM-DD HH:MM @agent名] 记录内容`
  - 稳定的项目约定写入 `.ai/PROJECT.md`。
  - **边界**：memory 只收「事后经验沉淀」——开发前的方案文档、需求稿 / UI 稿、测试用例
    **绝不写入 memory**，它们有各自的目录（见下节内容路由）。
- **有效记忆判定（写入闸门）**——总口诀：**「下个新会话遇到同一场景，这条记忆能改变它的行为吗？」**
  能改变行为（绕坑 / 守规矩 / 不再讨论 / 不误修）→ 记；只是事实陈述或过程流水 → 不记。通过任一条即写：
  1. **复现性坑**：改 ≥2 次才修好，或根因不明显、新会话大概率再踩
  2. **不变规则**：流程 / 规范 / 口径 / 验收命令（发版链路、commit 规范、验证方式）
  3. **外部世界事实**：第三方接口行为怪癖与数据口径、封禁 / 限频、网络环境
  4. **Agent 工具行为坑**：指导 agent 正确操作的（并行编辑丢失、commit 编码、工具包装）
  5. **本机环境事实**：PATH、工具安装状态、版本行为、时区
  6. **已定决策 + 否决项**：定版方案连同被否决方案及理由（防止重新讨论或回退）
  7. **禁改清单 / 唯一事实源**：明确不能动的 ⚠️ 项
  8. **反复纠正的偏好**：同类偏好第二次被纠正时必记，且记成规则而非当次实例
  9. **已知局限 / 可接受降级**：防止未来会话把设计当 bug 修
- **无效记忆（一律不写）**：一次性需求过程（文件清单 / 时间戳 / 第几轮 build）、UI 微调逐轮反复、
  发版流水账（tag / PR / hash）、排障中间步骤（只留根因与结论）、可从代码 / git / 文档直接推导的信息。
- **全局**：跨项目通用的规则写全局记忆真身（见下文 unify）；仅本 agent 需要的写
  `<agent>-global-memory.md`（若存在）。

## `.ai/` 内容路由（记忆 ≠ 方案 ≠ 资源 ≠ 用例，严禁混为一谈）

**路由按内容性质判定，不绑定具体目录名。** 本 skill 只强制记忆层
（`.ai/MEMORY.md` + `.ai/memory/`）；文档与资产层的目录命名与分类方式由各项目 / 团队自决，
落位前先探测项目既有约定：

- 项目已有一套 `.ai/` 目录约定（无论中英文名、无论怎么分类）→ **入乡随俗**，按既有名称与分类落位；
- 项目采用 project-docs skill → 用其默认命名（见下表「参考名」列）；
- 探测不到约定（如 init 新项目）→ 先问用户，未答再按 project-docs 默认新建。

| 内容性质 | 参考目录名（project-docs 默认） | 定位与时序 | 有效性闸门 |
|---|---|---|---|
| 事前开发方案（行为准则与开发过程：背景 / 已有功能 / 影响面 / 步骤 / 验收标准） | `dev-plans/` | 每个需求动工前写；开发完成后**保留不删** | **不适用**——方案本来就该完整详细 |
| 需求稿（PRD、需求描述、改版记录） | `requirements/` | 需求阶段归档 | **不适用** |
| UI 稿（高保真 HTML 需求稿、设计稿导出物） | `ui-drafts/` | 需求阶段归档 | **不适用** |
| 项目资源（用户反馈、竞品分析、配置、截图） | `resources/` | 随需归档 | **不适用** |
| 测试用例与验收清单 | `test-cases/` | 随功能编写更新 | **不适用** |
| 临时文件（调试脚本、抓包样本、构建日志），可随时清理 | `tmp/` | — | **不适用** |
| **事后经验沉淀**：踩坑根因、定版决策 + 否决项、外部事实、规则偏好 | **`memory/` + `MEMORY.md`（固定，唯一强制）** | 任务完成/踩坑解决后写，过 9 条闸门 | **适用**（唯一过闸门的目录） |

**路由判定**（写之前先问两个问题）：

1. **事前还是事后？** 动工前的分析、方案、步骤、影响面 → 方案目录（名称以项目实际为准，
   如 `dev-plans/`、`开发方案/` 或项目自定义的其他名字）；做完之后学到的坑 / 结论 / 决策
   → `.ai/memory/`。同一需求的方案写完、开发中踩了坑，两边都要有：方案留全文，
   memory 只沉淀一句根因结论并可引用方案路径。
2. **经验结论还是文档资产？** 需求稿 / UI 稿 / 用例 / 资源是项目文档，进各自目录，
   不进 memory、也不被闸门过滤；memory 里引用它们时**只写路径**，不复制正文。

- **落位前先探测**：读 `.ai/PROJECT.md` 与 `.ai/` 实际目录结构，确认本项目各类目录的
  真实名称与分类方式，不要凭空创建与既有规范冲突的目录；
- 项目分类粒度可能不同（如不区分需求稿 / UI 稿而统一放一个目录）→ 尊重项目分类，
  只守「文档资产不进 memory」这条底线；
- 目录详细写入规则与开发方案模板见 **project-docs skill**（若项目采用，目录名同样以项目实际为准）；
- consolidate 蒸馏只处理 agent 自动沉淀目录 → `.ai/MEMORY.md`，方案 / 资源 / 用例不参与蒸馏。

## 工作流

### init —— 项目接入记忆桥接

1. 检查项目根是否已有 `.ai/`（有则跳过创建，幂等）。
2. 创建 `.ai/` 结构（各目录已存在则跳过，幂等）：
   - `.ai/PROJECT.md` —— 模板：`# PROJECT\n\n（技术栈 / 目录结构 / 常用命令 / 规范 —— 稳定事实写这里）`
   - `.ai/MEMORY.md` —— 模板：`# MEMORY\n\n（关键决策与踩坑 —— 由各 agent 与蒸馏共同维护）`
   - `.ai/memory/` 目录（记忆文件由首次记录时按主题创建，不预建）
   - 文档与资产目录：**先探测项目既有约定**——已有则沿用既有名称与分类，不新建重复目录；
     无约定（全新项目）→ 按 project-docs 默认创建 `.ai/dev-plans/` `.ai/requirements/`
     `.ai/ui-drafts/` `.ai/resources/` `.ai/test-cases/` `.ai/tmp/`（用户另有偏好则按用户命名）
   - `.ai/backups/` 目录（写前备份区）
3. 向指令文件注入桥接块（**幂等**：标记存在且完整 → 跳过；标记存在但内容漂移 → 标记内替换；
   无标记 → 文件末尾追加）：
   - 查找顺序：`AGENTS.md` → `CLAUDE.md`；两者存在则都注入；都不存在则**创建 AGENTS.md** 再注入
     （AGENTS.md 覆盖度最高：Codex / ZCode / Antigravity 原生读，Claude Code 兼容读）。
4. **将 `.ai/` 追加进项目 `.gitignore`**（幂等：不存在该行才追加；无 `.gitignore` 则创建）。
5. 输出步骤清单。

**桥接块原文**（标记 `memory-bridge:start/end`；同时兼容旧的 `agent-hub:start/end` 标记——
见旧块视为已注入，可将其内容更新为本块）：

```markdown
<!-- memory-bridge:start -->
本项目所有 AI agent 共享记忆位于 `.ai/`：
- 开始任务前，先读 `.ai/MEMORY.md` 和 `.ai/memory/` 下与任务相关的记忆文件
- 完成实质工作后，记入 `.ai/memory/`（按主题归档，同一主题追加进已有文件，不要按日期重复建文件）：
  - 文件名规范：`YYYY-MM-DD-memoryTitle.md`
  - 每条记录必须标注记录人与时间：`- [YYYY-MM-DD HH:MM @agent名] 记录内容`
- 开发方案、需求稿、UI 稿、项目资源、测试用例、临时文件是项目文档资产，
  按本项目既有目录规范落位（写前先探测 `.ai/` 实际目录），绝不混写进 memory/
- 稳定的项目约定写入 `.ai/PROJECT.md`
<!-- memory-bridge:end -->
```

注入时可将「按本项目既有目录规范落位」一行替换为项目实际目录清单
（如「方案写 `.ai/dev-plans/`、需求稿放 `.ai/requirements/`、临时文件放 `.ai/tmp/`」），
让桥接块更精确；目录约定不确定时保留上面的通用表述。

### sync —— 漂移检测与恢复

对项目内每个指令文件：标记块缺失/残缺 → 按上述幂等规则补回（补前备份到 `.ai/backups/`）。
简化实现，不做 hash 库存。

### consolidate —— 蒸馏自动沉淀 → `.ai/MEMORY.md`

1. 收集蒸馏源（多端，存在才读）：
   - `.workbuddy/memory/*.md`（WorkBuddy 工作区按日日志）
   - `~/.claude/projects/<项目路径slug>/memory/*.md`（Claude Code 自动记忆，slug 为项目路径编码）
   - 项目内其他 agent 自动沉淀目录（发现即纳入）
2. 行级去重：与 `.ai/MEMORY.md` 现有行对比（trim 后精确匹配），跳过标题行与长度 ≤8 的行。
3. **有效性闸门**：候选行逐条过「有效记忆判定」，无效行（过程流水、文件清单、时间戳等）不蒸入；
   排障类只保留根因与结论行。
4. bullet 归一：源行不是 `- ` 开头则加前缀，避免 `- - `。
5. 按来源分段追加，段头标注日期与来源：`## 蒸馏 · YYYY-MM-DD · 来源: <agent>`。
6. 写 `.ai/MEMORY.md` 前先备份到 `.ai/backups/`。

### unify —— 全局记忆统一（可选动作，改动用户家目录需先征得用户同意）

1. 真身路径检测（顺序判定，独立于 AgentHub）：
   - `~/.agenthub` 目录存在 → 真身 `~/.agenthub/MEMORY.md`（与 AgentHub Memory 岛共管）
   - 否则 → 真身 `~/.memory-bridge/MEMORY.md`（本 skill 自管，目录不存在则创建）
2. **能力预检**：Windows 创建文件符号链接需开发者模式或管理员权限；先试建临时链接，
   失败则整体拒绝不动（不做降级 copy——copy 会内容分叉）。
3. 真身不存在 → 种子合并各来源（下表）生成真身，原文件备份到真身同目录 `backups/`。
4. 各 agent 用户级记忆文件替换为指向真身的符号链接（幂等：已建链跳过、断链重建、
   建链失败用备份还原原文件）。建链方式：Windows `cmd /c mklink`（文件符号链接），
   macOS/Linux `ln -s`。
5. 可选：在真身同目录为每个常用 agent 创建 `<agent>-global-memory.md`（agent 特定记忆，
   防跨 agent 上下文互扰），并在真身尾部维护链接区。

**各 agent 用户级记忆文件位置**（unify 建链目标，详见 references/agent-memory-rules.md）：

| Agent | 用户级记忆文件 |
|---|---|
| Claude Code | `~/.claude/CLAUDE.md` |
| Codex | `~/.codex/AGENTS.md` |
| ZCode | `~/.zcode/AGENTS.md` |
| WorkBuddy | `~/.workbuddy/user-*-personal/MEMORY.md` |
| Trae | `~/.trae/user_rules`（或 `.trae-cn`） |
| Antigravity | `~/.gemini/GEMINI.md` |

注意：ZCode 的 `~/.zcode/AGENTS.md` 建链后运行时正常读取；WorkBuddy 用户级 MEMORY.md
即其全局记忆层，建链后与云画像互不影响。

### 读写守卫（对全局记忆真身写操作时）

- 写前备份到 `backups/`（时间戳目录）。
- 目标若是符号链接 → **先解析到真身再写**（tmp+rename 类写入会把链接替换成实体文件）。
- 原子写：先写临时文件再改名。

## 设计取舍（定版，勿回退）

- 移除 AgentHub 版的 SQLite 注册表、操作日志、FNV-1a hash 库存、GUI 文件管理——
  skill 无后端，agent 直接读写文件即可。
- 保留：备份先行、幂等、符号链接解析、种子合并、失败还原。
- 蒸馏源从单一 `.workbuddy/memory/` 扩展为多端来源。

## 各 agent 记忆机制速查（精简）

| Agent | 手写规则（每次注入） | 自动记忆（agent 自己写） | 关键限制 |
|---|---|---|---|
| Claude Code | CLAUDE.md 分层（企业/用户/项目/local）+ `.claude/rules/`，兼容读 AGENTS.md | `~/.claude/projects/<仓库>/memory/`，MEMORY.md 索引 + 主题文件 | 索引限 200 行/25KB；CLAUDE.md 限 4MiB；支持 @导入（4 跳） |
| Codex | `~/.codex/AGENTS.md` + 项目根逐级到 cwd，就近覆盖 | `~/.codex/memories/`（可选） | 累计限 32KiB；AGENTS.override.md 同层整体替换；不可信仓库不注入 |
| ZCode | 仅 `~/.zcode/AGENTS.md` + Workspace 根 `AGENTS.md` 两处 | 项目记忆（默认**关闭**，后台提炼，本机不进 Git） | 不扫子目录、不展开 @import；记忆不可查看/清除；CLAUDE.md 仅一次性迁移 |
| WorkBuddy | 云端画像（自动学习，注入只读）+ 用户级 MEMORY.md | 会话检索 + 工作区 `.workbuddy/memory/` 按日日志 + 策展 MEMORY.md | 用户级限 4000 字符/会话；工作区策展限 3000 字符 |
| Trae | `.trae/user_rules` 全局 + `.trae/rules/*.md` 项目（alwaysApply/globs/智能/手动 4 种触发） | `~/.trae/memory/user_profile.md` + `projects/<path>/project_memory.md`（默认**关闭**） | 一次性指令/模糊偏好/敏感信息不入记忆；纯本机 |
| Antigravity | `AGENTS.md`/`GEMINI.md`（always_on）+ `.agents/rules/*.md`（4 种 trigger）+ `~/.gemini/GEMINI.md` | **无独立记忆层**（/learn 可把纠正固化为规则） | always-on 共享 20k token 预算；单文件限 24000 字符；规则累加不覆盖 |

完整细节（含注入顺序、预算、路径表、官方文档链接）见 `references/agent-memory-rules.md`。

## 安装与分发（无 AgentHub 也能用）

本 skill 纯 markdown、零依赖、零构建，任何支持 SKILL.md 约定的 agent 都能直接安装：

| Agent | 安装位置 |
|---|---|
| Claude Code | `~/.claude/skills/memory-bridge/` |
| WorkBuddy | `~/.workbuddy/skills/memory-bridge/` |
| AgentHub | Skill 岛安装（中央仓库 `~/.agenthub/skills/` 自动分发） |
| 其他 agent（Codex / ZCode / Trae / Antigravity 等） | 无 skills 目录约定时，把 SKILL.md 正文追加进其全局指令文件（如 `~/.codex/AGENTS.md`、`~/.zcode/AGENTS.md`、`~/.gemini/GEMINI.md`）——规范与工作流同样生效 |

- **zip 包分发**：AgentHub Skill 岛可把任意已安装 skill 导出为 zip（含全部子目录）；
  接收方解压进上表对应位置即可。没有 AgentHub 的同事直接拷贝整个 `memory-bridge/` 目录同样有效。
- **记忆内容不随 skill 分发**：`.ai/` 与全局记忆真身都在各用户本机，skill 只带机制不带数据。

## 与本 skill 的适配关系

- 桥接块注入 AGENTS.md 后：Codex / ZCode / Antigravity 原生读取，Claude Code 兼容读取，
  WorkBuddy / Trae 靠各自工作区指令或项目规则机制可达——`.ai/` 是六家都能触达的唯一公共面。
- 各家自动记忆全是本机、不进 Git、对用户是黑盒 → `.ai/` 同样不进 Git（init 时写入
  `.gitignore`），定位是「单机跨 agent 共享 + 纯 markdown 透明可编辑」。
- 无 AgentHub 时功能覆盖：init / sync / consolidate / 写记忆闸门 / unify 全部可用（unify
  真身自动落 `~/.memory-bridge/`）；AgentHub 仅额外提供 Memory 岛 GUI 管理与全局记忆编辑器。
- Antigravity 无自动记忆层、ZCode/Trae 记忆默认关闭且不可查看 → 桥接块对这三家价值最大。
