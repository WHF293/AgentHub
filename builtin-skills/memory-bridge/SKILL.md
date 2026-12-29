---
name: memory-bridge
description: AI 记忆统一管理：项目记忆 .ai/ 桥接（init / sync / consolidate）+ MEMORY.md 路由索引 + 双层全局记忆（常驻注入层 + 知识检索层）+ 六大 agent 记忆机制速查。当需要为项目建立跨 agent 共享记忆、注入记忆桥接块、蒸馏各 agent 自动沉淀的记忆、建或修复记忆索引（记忆太多找不到 / 孤儿文件检测）、统一全局记忆、跨项目检索或沉淀共性经验（踩坑库），或被问及 Claude Code / Codex / ZCode / WorkBuddy / Trae / Antigravity 的记忆规则时使用。可直接 `/memory-bridge init|sync|consolidate|unify|knowledge [项目路径]` 调用。
argument-hint: "[init|sync|consolidate|unify|knowledge] [参数]"
---

# memory-bridge · AI 记忆统一管理

一套 `.ai/` 项目记忆规范 + 全局记忆统一，让同一个项目的记忆被所有 AI agent（Claude Code / Codex /
ZCode / WorkBuddy / Trae / Antigravity）读写共享。**零依赖、独立运行**：全部纯文本操作，不依赖 AgentHub。

## 核心理念（两条主线）

1. **项目记忆 `.ai/` 桥接**（项目级，跨 agent 共享，**不进 Git，仅本机**）：
   手写规则层（`.ai/` 目录 + 桥接块）承担「跨 agent 共享记忆」——与各家自动记忆层的差异
   不在于本机与否（它们也全是本机），而在于**跨 agent + 纯 markdown 透明可查看可编辑 +
   用户完全可控**；自动记忆层对用户是黑盒（ZCode 甚至不可查看）。
2. **全局记忆双层**（用户级，跨项目，可选动作）：**常驻层**（真身 `MEMORY.md`，经软链自动注入
   所有 agent 的所有会话）只放角色定义 + 硬性规则 + 链接区 + 检索指针，预算 ≤3000 字符；
   **知识层**（`KNOWLEDGE.md` + `knowledge/<主题>.md`）放跨 ≥2 个项目复用的共性经验（坑与修法），
   **不建链不注入**，靠常驻层检索指针块按需检索——项目 A 踩的坑在项目 B 查得到修法，
   而闲聊、业务咨询等非技术会话不被踩坑库污染。主题分类按用户职业自决，不硬编码。

## 记忆规范（本 skill 的灵魂，各 agent 执行时必须遵守）

- **读（三步，先索引后正文，不要通读 `memory/`）**：
  1. 先读 `.ai/MEMORY.md`（路由索引 + 速查结论）；
  2. 按条目的「场景 / 关键词」挑出与本任务相关的文件（通常 0~3 个），只读这些；
     索引行带 `#小节` 的只读那一节；
  3. 索引没命中时，先看归档索引 `memory/_index/archive.md`（存在才读），再改写为 2~4 个关键词
     （报错原文、API / 配置名、中文同义词）搜 `memory/` 正文，只读命中的文件或行附近。
  领到新需求时，先探测项目文档目录的命名与分类（以项目实际为准），查是否已有相关方案与需求稿 / UI 稿。
- **写**：完成实质工作后**先过有效性判定**（见下），通过才记入 `.ai/memory/`：
  - **按主题归档**：文件名 `YYYY-MM-DD-memoryTitle.md`（如 `2026-12-01-antd组件库踩坑记录.md`）；
    同一主题**追加进已有文件**，不要按日期重复建文件。
  - 每条记录标注记录人与时间：`- [YYYY-MM-DD HH:MM @agent名] 记录内容`
  - **会话溯源（尽力而为，逐级降级）**：过闸门条目下附 `  > 溯源：<一句对话主题> · 会话 <id>（<路径>）`
    ——主题必写，ID / 路径能拿则记；只进正文不进索引行，断链靠主题 + 时间戳兜底。各端取法见 references/session-tracing.md。
  - **同步维护索引**：新建或合并 `memory/` 下的主题文件后，必须在 `.ai/MEMORY.md` 增改它的索引行；
    一句话能说清的结论直接写成速查条目，不另建文件。索引区只留最近更新的 20 条（旧→新排列，
    每次增改把该行放到末尾），超出的按原样滚入归档索引 `memory/_index/archive.md`。
  - **不重复**：追加前先看文件里有没有同一结论，有就合并或改写，不再贴一行。
  - **单文件超过约 50 行**时拆成 `##` 小节，标题写成结论句（标题即文件内地图）。
  - 稳定的项目约定写入 `.ai/PROJECT.md`。
  - **边界**：memory 只收「事后经验沉淀」——方案文档、需求稿 / UI 稿、测试用例绝不写入 memory
    （见下节内容路由）。
  - **晋升为 Skill（先问再升，不自动晋升）**：同一「操作流程 / 方法类」经验第 2 次被记录时，
    先告知用户「该沉淀为 skill（或项目脚本 / 文档）」，**用户确认后才晋升**，memory 只留一行指针；
    未确认就照常追加。
- **有效记忆判定（写入闸门）**——总口诀：**「下个新会话遇到同一场景，这条记忆能改变它的行为吗？」**
  能改变行为（绕坑 / 守规矩 / 不再讨论 / 不误修）→ 记；只是事实陈述或过程流水 → 不记。通过任一条即写：
  1. **复现性坑**：改 ≥2 次才修好，或根因不明显、新会话大概率再踩
  2. **不变规则**：流程 / 规范 / 口径 / 验收命令
  3. **外部世界事实**：第三方接口怪癖与数据口径、封禁 / 限频、网络环境
  4. **Agent 工具行为坑**：指导 agent 正确操作的（并行编辑丢失、commit 编码、工具包装）
  5. **本机环境事实**：PATH、工具安装状态、版本行为、时区
  6. **已定决策 + 否决项**：定版方案连同被否决方案及理由（防止重新讨论或回退）
  7. **禁改清单 / 唯一事实源**：明确不能动的 ⚠️ 项
  8. **反复纠正的偏好**：第二次被纠正时必记，且记成规则而非当次实例
  9. **已知局限 / 可接受降级**：防止未来会话把设计当 bug 修
- **无效记忆（一律不写）**：一次性需求过程（文件清单 / 时间戳 / 第几轮 build）、UI 微调逐轮反复、
  发版流水账（tag / PR / hash）、排障中间步骤（只留根因与结论）、可从代码 / git / 文档直接推导的信息。
- **全局**：角色定义 / 硬规则 → 常驻真身（unify）；跨 ≥2 个项目复用的经验 → 知识层
  （经 `knowledge` 子命令或常驻层指针块指引写入）；单项目经验 → 项目 `.ai/memory/`；
  仅本 agent 需要的写 `<agent>-global-memory.md`（若存在）。
- **MEMORY.md 索引**：`memory/` 下每个文件至少一行索引行；结论压成一句（约 40 字内）；
  索引区**只保留最近更新的 20 条**（旧→新，最新增改在末尾），溢出按原样滚入归档索引
  `memory/_index/archive.md`（首次溢出时创建，`MEMORY.md` 保留一行归档入口，归档不注入、无条数上限）。
  模板、索引行三要素与滚动归档细则见 **references/memory-index-spec.md**
  （init 建索引 / sync 补索引前必读）。

## `.ai/` 内容路由（记忆 ≠ 方案 ≠ 资源 ≠ 用例，严禁混为一谈）

**路由按内容性质判定，不绑定具体目录名。** 本 skill 只强制记忆层（`.ai/MEMORY.md` + `.ai/memory/`）；
文档与资产层（事前方案 / 需求稿 / UI 稿 / 项目资源 / 测试用例 / 临时文件，共七类）由各项目自决命名，
落位前先探测项目既有约定（已有约定入乡随俗；探测不到先问用户）。

- 文档资产**不过写入闸门**（方案本来就该完整详细）；**`memory/` 是唯一过 9 条闸门的目录**。
- **两问判定**：① 事前还是事后？动工前的方案 → 方案目录；做完学到的坑 / 结论 / 决策 → `.ai/memory/`
  （同一需求两边都要有：方案留全文，memory 只沉淀一句根因结论并可引用方案路径）。
  ② 经验结论还是文档资产？文档资产进各自目录、不进 memory；memory 引用它们**只写路径**，不复制正文。
- 完整路由表与落位细则见 **references/content-routing.md**。

## 调用参数

用户参数（整段原样）：$ARGUMENTS

| 写法 | 作用 |
|---|---|
| `/memory-bridge init [项目路径]` | 接入记忆桥接：建 `.ai/`、注入桥接块、接管本端自带记忆（见 init） |
| `/memory-bridge sync [项目路径]` | 恢复漂移的桥接块、补齐索引孤儿（见 sync） |
| `/memory-bridge consolidate [项目路径]` | 把各 agent 自动沉淀的记忆蒸馏进 `.ai/MEMORY.md` |
| `/memory-bridge knowledge [search <关键词> \| add <主题>]` | 全局知识层检索 / 写入（跨项目共性经验） |
| `/memory-bridge unify` | 全局记忆双层统一（改动用户家目录，执行前需用户同意） |
| `/memory-bridge` | 不带参数：不做任何写操作，输出本表并报告当前项目的接入状态 |

- **占位符**：做了替换的客户端（如 Claude Code）显示实际参数；显示占位符原样或留空说明本端不替换
  （ZCode 实测如此，参数只在用户消息里）；以追加的 `ARGUMENTS:` 形式给出也算。都找不到按不带参数处理。
- **动作词**：第一个词是动作，忽略前导 `-`、`--`、`/`；「接入 / 初始化 / 同步 / 修复 / 蒸馏 / 统一 /
  查知识 / 记到全局」等说法按语义对应到上表；对不上就列出上表请用户选，不要猜。
  自然语言提出同类需求（「给这个项目 init 记忆桥接」）同样按本节解析后执行。
- **项目路径**：第二项可选，缺省为当前工作目录；跨项目操作时每条 shell 命令显式 `cd`
  （部分 agent 每次调用会把 cwd 重置回宿主目录）。
- **接入状态**（不带参数时输出）：`.ai/` 是否存在；桥接块是否存在、是否旧版；`memory/` 孤儿文件数；
  本端自带记忆的接管状态。

## 工作流（概要；完整步骤执行前必读对应 reference）

- **init —— 项目接入记忆桥接**：建 `.ai/`（幂等）→ 注入桥接块 → `.ai/` 追加 `.gitignore` →
  接管本端自带记忆 → 输出步骤清单。完整步骤见 **references/workflow-project.md**
  （注入块前必读 bridge-blocks.md，接管记忆前必读 takeover-native-memory.md）。
- **sync —— 漂移检测与恢复**：桥接块缺失 / 旧版补回替换 + 索引孤儿检测补行 +
  Claude Code 自带记忆回写检查；改前备份到 `.ai/backups/`。见 workflow-project.md。
- **consolidate —— 蒸馏 + Dreaming**：多端蒸馏源 → 行级去重 → 过有效性闸门 → bullet 归一 →
  按来源分段追加 → Dreaming（矛盾检测 / 核对纠错 / 溯源回填 / 提升顶层），全程备份先行。
  见 workflow-project.md。
- **knowledge —— 全局知识层检索 / 写入**：跨 ≥2 项目复用才收（拿不准先问用户，显式要求照记）；
  没命中就说没命中，不脑补。见 **references/workflow-global.md**。
- **unify —— 全局双层统一**：改动用户家目录，**先征得用户同意**；软链预检失败整体拒绝不动
  （不降级 copy）。执行前必读 **references/workflow-global.md** 与 references/unify-global-memory.md。

## 延伸阅读（references，按需读取）

| 文件 | 何时读 |
|---|---|
| `references/agent-memory-rules.md` | 被问六端记忆规则、排错、unify 建链前核对路径（含注入顺序 / 预算 / 官方文档链接） |
| `references/workflow-project.md` | 执行 init / sync / consolidate 前（完整步骤 + 备份 + 输出要求，**必读**） |
| `references/workflow-global.md` | 执行 knowledge / unify 前（知识层读写 + 全局双层统一概要，**必读**） |
| `references/bridge-blocks.md` | init / sync 注入或修复桥接块前（原文 + 幂等规则 + 旧版判定，**必读**） |
| `references/memory-index-spec.md` | init 建 / sync 补 / 写记忆维护索引前（MEMORY.md 模板 + 三要素 + 分片，**必读**） |
| `references/session-tracing.md` | 写记忆附溯源、复盘回原对话、consolidate 回填时（各端会话 ID 取法 + transcript 位置） |
| `references/takeover-native-memory.md` | init 第 5 步执行前（Claude Code 接管细则，**必读**） |
| `references/unify-global-memory.md` | 执行 unify / knowledge 前（双层结构 + 分流闸门 + 完整步骤 + 建链目标表 + 读写守卫，**必读**） |
| `references/content-routing.md` | 归置文档资产拿不准、内容路由有争议时（完整路由表 + 落位细则） |
| `references/design-notes.md` | 了解定版取舍与六端适配结论（定版口径，勿回退） |
| `references/install-and-distribute.md` | 安装 / 分发 / 导出 zip 时 |

> 设计定版摘要（完整版见 design-notes）：项目记忆正文不自动注入，检索靠路由索引 + 关键词搜索，
> 不引入向量库 / 嵌入模型、不做 Memory as a Model；不用 hooks 拦截自带记忆；
> 流程类经验晋升 skill 必须经用户确认；全局记忆分常驻层（注入）与知识层（检索）两层，
> 知识层永不建链、永不自动注入，主题分类按用户职业自决；
> 记忆条目附会话溯源（主题必写 + 会话 ID 尽力记，不用 hooks 取 session_id）。
