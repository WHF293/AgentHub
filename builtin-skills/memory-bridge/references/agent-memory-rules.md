# 六大 AI Agent 记忆机制完整速查

> 检索定版：2026-12-01；2026-12-06 按官方文档补订 Claude Code Auto Memory 的开关 / 改道与 skills 参数（未实机验证）。
> 来源均为官方文档（链接见各节末尾），用于 memory-bridge skill 的
> 兼容性判断与排错。版本演进较快，使用前建议核对官方文档。

## 1. Claude Code

**手写指令层（CLAUDE.md 体系，每次会话全文注入，单文件限 4 MiB，超出整体跳过）**

加载顺序（从宽到窄）：
1. 企业策略：`/Library/Application Support/ClaudeCode/CLAUDE.md`（macOS）、
   `/etc/claude-code/CLAUDE.md`（Linux）、`C:\Program Files\ClaudeCode\CLAUDE.md`（Windows）
2. 用户级：`~/.claude/CLAUDE.md`
3. 项目级：`./CLAUDE.md` 或 `./.claude/CLAUDE.md`（仓库若用 AGENTS.md 则按其规则加载）
4. 私人级：`./CLAUDE.local.md`（建议 gitignore）

- 上层目录与子目录的 CLAUDE.md 按目录层级加载（子目录按需）。
- 支持 `@path/to/file` 导入其他文件（相对路径按所在文件解析，递归最深 4 跳；
  路径含空格需反斜杠转义；反引号包裹则不导入）。
- `.claude/rules/` 可按 glob 路径或场景限定规则生效。

**Auto Memory（自动记忆，Claude 自己写）**

- 位置：`~/.claude/projects/<仓库slug>/memory/`，每仓库一个目录（同一仓库的 worktree 共用）。
- 结构：`MEMORY.md` 为索引（一条记忆一行）+ 一条记忆一个主题文件
  （如 `user_role.md`、`feedback_testing.md`）。
- 加载：每次会话加载索引**前 200 行或 25KB**（先到为准），超出部分丢弃；主题文件按需读取。
- 接近上限时提醒 Claude 精简；带 YAML frontmatter 的文件由 Claude Code 记录 modified 时间戳。
- 纯本机、不跨机同步；不受 cleanupPeriodDays 清理；`/memory` 查看编辑；
  **默认开启**，由 Claude 自行判断该记什么（user / feedback / project / reference 四类）。关闭：`autoMemoryEnabled: false`
  （settings.json，写在该项目自己的设置里即只影响该项目）或环境变量 `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`；
  `/memory` 里切换开关写入的是用户级设置。改道：`autoMemoryDirectory`（任意设置层级；路径须绝对或以 `~/` 开头；
  仓库内的设置文件受工作区信任规则约束）。
- 主对话记忆不进子代理（fork 除外）；子代理可有独立 memory 目录。

**Skills 调用参数**（`/skill-name 参数`）：没有内置的标志位解析，参数只是交给模型的文本，含义由 SKILL.md 约定。
SKILL.md 里可用 `$ARGUMENTS`（全部参数）、`$N`（按位置）、frontmatter `arguments` 声明的命名参数；没写占位符时
参数以 `ARGUMENTS: <值>` 追加在内容后。ZCode 实测（2026-12-06）：不替换占位符、不追加参数，参数只在用户消息里，
`argument-hint` 字段不影响加载。frontmatter 的 `argument-hint` 提供斜杠菜单的补全提示（值里含 `|` 或
多个 `[]` 时要加引号，否则不是合法 YAML）。
文档：https://code.claude.com/docs/en/skills

文档：https://code.claude.com/docs/zh-CN/memory

## 2. Codex（OpenAI）

**AGENTS.md 指令链（用户手写）**

发现顺序（每轮 run 一次，注入到首条消息前）：
1. 全局：`~/.codex/AGENTS.md`（或 `$CODEX_HOME/AGENTS.md`）；同级 `AGENTS.override.md`
   存在则**整体替换**全局文件，只取第一个非空文件。
2. 项目：从项目根（默认 Git 根，可用 project_root_markers 配置）逐级走到当前工作目录，
   每个目录检查 override → AGENTS.md → fallback 文件名，**每目录至多一个文件**。
3. 合并：从根到叶拼接（空行分隔），越靠近工作目录优先级越高。
4. **累计上限 32 KiB**（`project_doc_max_bytes`），超限后不再添加文件。
5. 安全：0.150.0 起不可信（untrusted）仓库的项目级 AGENTS.md 不注入（防提示注入）。
6. 不懒加载工作目录以下的子目录文件。
7. config.toml 的 `developer_instructions` / `model_instructions_file` 可额外注入（高级用法）。

**Memories（可选自动记忆）**

- 位置：`~/.codex/memories/`，机器本地，不进 Git，Codex 从历史对话自生成。

文档：https://agents.md（约定）、Codex 官方 docs（AGENTS.md & Memories）

## 3. ZCode（智谱）

**AGENTS.md（只读两处，先全局后项目拼接）**

1. 用户全局：`~/.zcode/AGENTS.md`
2. Workspace 指令：当前工作区根目录 `AGENTS.md`

- **不扫描子目录、不合并多层、不展开 @import / @include、不按任务类型选规则文件。**
- CLAUDE.md 仅在 onboarding 阶段一次性迁移复制到 AGENTS.md，之后不读。

**项目记忆（Memory，agent 自己积累）**

- 开关：设置 → 常规 → Memory，**默认关闭**，只对新会话生效。
- 机制：每轮任务顺利结束后台提炼可复用事实，本项目新会话自动带上。
- 仅本机存储、不进 Git；**目前不可查看/清除**；增加 Token 与额外模型请求；
  仅主对话生效，子代理不读不写。

文档：https://zcode.z.ai/cn/docs/agents

## 4. WorkBuddy（腾讯）

三层记忆（本机实测）：

1. **云端画像**（服务端自动学习，会话开始注入，只读，不可本地改）——管长期偏好习惯。
2. **历史会话检索**（conversation_search 工具，按需召回）——管具体往事。
3. **本地文件记忆**（用户显式要求"记住"时写入）：
   - 用户级：`~/.workbuddy/user-<uid>-personal/MEMORY.md`，跨项目，**每会话限 4000 字符**，
     精确强制性规则放这里。
   - 工作区级：`<项目>/.workbuddy/memory/YYYY-MM-DD.md` 按日日志（**append-only**）+
     `<项目>/.workbuddy/memory/MEMORY.md` 策展（**限 3000 字符**），仅当前项目。

## 5. Trae（字节）

**Rules（全量注入，区别于 SKILL 按需加载）**

- 全局规则：`~/.trae/user_rules`（Windows `%userprofile%/.trae/user_rules`；
  中国区 `.trae-cn`）。
- 项目规则：`<项目>/.trae/rules/*.md`，YAML frontmatter 控制触发：
  - `alwaysApply: true` 始终生效
  - `globs` 指定文件模式生效
  - `description` 智能生效（模型按描述判断）
  - 手动触发生效（对话中 `#Rule` 提及）
- 支持 `paths` frontmatter 按路径限定。

**Memories（默认关闭，设置 → 规则与记忆手动开启）**

- 全局记忆：`~/.trae/memory/user_profile.md`（跨项目）。
- 项目记忆：`~/.trae/memory/projects/{project_path}/project_memory.md`（仅当前项目）。
- AI 自动识别有价值的偏好/规则记录，也可手动指定或直接编辑 md 文件。
- 不入记忆：一次性/临时指令、模糊不确定偏好、敏感信息（密码/隐私）。
- 纯本机，无法跨电脑共享。

文档：https://docs.trae.ai/ide/rules 、https://docs.trae.ai/ide/memories

## 6. Google Antigravity（谷歌反重力）

**Rules（累加不覆盖，从文件系统自动发现注入）**

目录作用域（工作区向上到仓库根，**不加载工作区以下子目录**）：
- `/AGENTS.md` 或 `/GEMINI.md`（无 frontmatter，恒生效 always_on）
- `/.agents/AGENTS.md` 或 `/.agents/GEMINI.md`
- `/.agents/rules/*.md`（旧版 `/.agent/rules/*.md` 仍兼容；**必须 YAML frontmatter**）

全局规则：
- 独立文件（恒生效）：`~/.gemini/AGENTS.md`、`~/.gemini/GEMINI.md`、
  `~/.gemini/config/AGENTS.md`、`~/.gemini/config/GEMINI.md`
- 模块化：`~/.gemini/config/rules/*.md`（需 frontmatter）

`rules/` 文件 frontmatter 的 4 种 trigger：
- `always_on`：每轮全量注入
- `model_decision`：仅注入路径+描述（渐进披露），模型按需细读（需 description）
- `glob`：匹配 globs 文件时自动激活
- `manual`：仅 @提及才生效

**预算**：always-on 规则共享 **20,000 token** 预算；单规则文件限 **24,000 字符**。
**`/learn`**：把本次会话的纠正固化为持久规则和 skill。**无独立自动记忆层**——
持久化全靠规则文件。

文档：https://antigravity.google/docs/ide/rules

## 对 memory-bridge 的适配结论

1. `.ai/` 桥接块注入 AGENTS.md → Codex / ZCode / Antigravity 原生读，Claude Code 兼容读；
   六家中覆盖度最高的公共面。
2. 各家自动记忆层全部「本机 + 不进 Git + 对用户是黑盒」→ `.ai/` 同样**不进 Git**
   （init 时写入 .gitignore），价值定位是「单机跨 agent 共享 + 纯 markdown 透明可编辑」；
   skill 本身（纯 markdown 目录）承担跨人分发。
3. Antigravity 无自动记忆层；ZCode / Trae 记忆默认关闭且（ZCode）不可查看 →
   桥接块对这三家是记忆盲区的唯一补位。
4. 注入预算敏感（Codex 32KiB 累计 / Antigravity 20k token always-on）→ 桥接块务必精简。
5. 项目记忆正文不自动注入、靠索引路由 → `MEMORY.md` 必须是「何时读 + 关键词 → 文件」的路由索引，
   不是内容概述；memory-bridge 索引区只保留最近更新的 20 条，溢出按原样滚入归档索引
   `memory/_index/archive.md`（参考 Claude Code 自动记忆的 200 行 / 25KB 上限）。
   不引入向量库 / 嵌入模型；规模上来后再用 SQLite FTS5（rusqlite bundled 构建已启用）补全文检索。
6. 只装 skill 不接入项目等于没装：skill 按需加载，不改默认行为；Claude Code 的 Auto Memory 默认开启，必须由
   init 关闭（`autoMemoryEnabled: false`，项目级）或改道（`autoMemoryDirectory`），并先搬存量。
