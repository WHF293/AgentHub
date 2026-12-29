# 设计取舍与适配结论（定版，勿回退）

> 记录历次定版的口径与理由，防止未来会话把设计当缺陷改回去。

## 设计取舍（定版）

- 移除 AgentHub 版的 SQLite 注册表、操作日志、FNV-1a hash 库存、GUI 文件管理——
  skill 无后端，agent 直接读写文件即可。
- 保留：备份先行、幂等、符号链接解析、种子合并、失败还原。
- 蒸馏源从单一 `.workbuddy/memory/` 扩展为多端来源。
- 项目记忆正文**不自动注入**（只有桥接块常驻），检索靠 `MEMORY.md` 路由索引 + 关键词搜索兜底；
  **不引入向量库 / 嵌入模型**（个人桌面环境负担大，技术记忆的关键词命中率已够高）。
  规模到单项目上百个文件、索引 + 搜索不够用时，再考虑 AgentHub 内置 SQLite FTS5 全文检索。
- agent 自带记忆与 `.ai/` 并行是记忆分叉的根源 → init 一并接管：有官方开关的（Claude Code）用项目级设置
  关闭并先搬存量；想保留其自动判断式记忆的，用官方改道指到项目内专属目录再由 consolidate 收编。
  **不用 hooks 拦截**（要带脚本与 settings 配置，违背纯 markdown 零依赖），开关 + 桥接块仍压不住时再考虑。
- consolidate 吸收 Anthropic「Dreaming」记忆巩固思路（矛盾检测 / 回溯核对 / 提升顶层，2026-12-07 定版），
  仍不引入向量库 / 嵌入模型、不做 Memory as a Model（个人桌面环境负担大）；
  流程类经验第 2 次记录时提示晋升 skill，但**必须经用户确认**，不自动晋升（B 项定版口径）。
- 全局记忆分**常驻层 + 知识层**两层（2026-12-07 定版，起因：用户在 10+ 前端项目沉淀踩坑库后，
  发现闲聊 / 问趋势时也会被注入修 bug 记忆）。常驻层只放角色定义 + 硬规则、经软链自动注入；
  知识层放跨项目经验、**永不建链**（建链即被自动注入，两层设计失效），靠常驻层检索指针块按需读取；
  知识层主题分类按用户职业自决（前端 / 测试 / 财务……），不硬编码分类。
- `MEMORY.md` 索引**滚动保留 20 条 + 归档索引**（2026-12-26 定版，动机：项目迭代后索引只增不减、
  每次会话读索引成本递增）。索引区按最后更新先后排列（旧→新，增改的行移到末尾），只保留最近更新的
  20 条；溢出按原样迁入独立的归档索引 `memory/_index/archive.md`（不注入会话、无条数上限，
  `MEMORY.md` 固定保留一行归档入口）。不删除历史索引（信息不丢）；取代原来的「150 行内按领域分片」阈值。
- 记忆条目支持**会话溯源**（2026-12-24 定版，动机：线上 bug 复盘需要回到当时的完整对话，
  只看精简结论不够）。过闸门条目附溯源子行：一句对话主题必写（agent 自述比端的自动标题可靠、六端通用）；
  会话 ID / jsonl 路径尽力记——Claude Code / Codex 用 mtime 最新法（`ls -t ... | head -1`），
  同项目并行会话用特征文本 grep 验证；**不用 hooks 注入 session_id**（守零依赖口径）。
  Antigravity 能精确溯源（2026-12-24 实机验证）：会话 ID 直接注入模型上下文 + 环境变量
  `ANTIGRAVITY_CONVERSATION_ID`，transcript 在 `~/.gemini/antigravity/brain/<id>/.system_generated/logs/`
  （transcript.jsonl 精简 / transcript_full.jsonl 完整），无并行冲突，还支持 `conversation://<id>` 跳转链接
  与本地 ConversationService HTTP API。
  ZCode / WorkBuddy 2026-12-24 实机验证均为**精确溯源**（本地全量对话，与 Claude Code / Codex / Antigravity 同档）：
  ZCode 主账本 `~/.zcode/cli/db/db.sqlite` 的 `session` 表（`sess_<uuid>` + title/directory/time_updated）
  与 `message`/`part` 全量对话，日志 `~/.zcode/cli/log/zcode-YYYY-MM-DD.jsonl` 带 `sessionId` 可快速定位；
  WorkBuddy 索引 `~/.workbuddy/workbuddy.db` 的 `sessions` 表与
  `~/.workbuddy/projects/<项目slug>/<sessionId>.jsonl`（每行带 sessionId，文件名即 UUID）——
  官方文档口径未覆盖本地存储，但实机数据在，无需降级只写主题。
  注：ZCode「Memory（自动提炼事实）不可查看/清除」指其自动记忆层，与本地会话记录是两回事。
  Trae 实测（2026-12-24）：本地记忆可读，`~/.trae-cn/memory/projects/<slug>/<YYYYMMDD>/session_memory_<24位hex>.jsonl`
  每会话一文件（intent / actions / outcome / learned 蒸馏摘要，非完整对话原文；完整对话走云端）——
  溯源档位为「可溯源到蒸馏摘要」，六端中唯一因完整对话走云端而低一档。
  溯源只进正文不进索引（索引三要素预算不变）；会话文件受清理策略影响会腐化、仅本机有效
  （与 `.ai/` 不进 Git 定位一致），断了靠主题 + 时间戳兜底；consolidate 的 Dreaming 顺带回填缺失溯源。

## 对六端记忆机制的适配结论（2026-12-01 检索定版）

1. `.ai/` 桥接块注入 AGENTS.md → Codex / ZCode / Antigravity 原生读，Claude Code 兼容读；
   六家中覆盖度最高的公共面。
2. 各家自动记忆层全部「本机 + 不进 Git + 对用户是黑盒」→ `.ai/` 同样**不进 Git**
   （init 时写入 .gitignore），价值定位是「单机跨 agent 共享 + 纯 markdown 透明可编辑」；
   skill 本身（纯 markdown 目录）承担跨人分发。
3. Antigravity 无自动记忆层；ZCode / Trae 记忆默认关闭且（ZCode）不可查看 →
   桥接块对这三家是记忆盲区的唯一补位。
4. 注入预算敏感（Codex 32KiB 累计 / Antigravity 20k token always-on）→ 桥接块务必精简。
5. 项目记忆正文不自动注入、靠索引路由 → `MEMORY.md` 必须是「何时读 + 关键词 → 文件」的路由索引，
   不是内容概述；索引区只保留最近更新的 20 条（滚动窗口，见上），溢出进归档索引
   `memory/_index/archive.md`（参考 Claude Code 自动记忆的 200 行 / 25KB 上限）。
6. 只装 skill 不接入项目等于没装：skill 按需加载，不改默认行为；Claude Code 的 Auto Memory 默认开启，
   必须由 init 关闭（`autoMemoryEnabled: false`，项目级）或改道（`autoMemoryDirectory`），并先搬存量。
