# 会话溯源（session-tracing）

> 写记忆附溯源、复盘回原对话、consolidate 回填溯源时读。SKILL.md 只留格式与降级原则，各端取法在这里。
> 定版 2026-12-24，动机：线上 bug 复盘需要回到当时的完整对话，只看精简结论不够。

## 溯源子行格式

过闸门的正文条目下方附一行：

```markdown
  > 溯源：<一句对话主题> · 会话 <id>（<jsonl 路径>）
```

- **主题必写**：agent 自己最清楚这段对话在干嘛，比端的自动标题可靠、六端通用。
- **ID / 路径能拿则记**；只进正文条目，**不进 MEMORY.md 索引行**（索引三要素预算不变）。
- 会话文件可能被清理（链接腐化）且仅本机有效（与 `.ai/` 不进 Git 定位一致）；断链靠主题 + 既有时间戳兜底。
- 复盘：按溯源回原始对话，Claude Code 可 `claude --resume <会话id>`。

## 各端取法

| 端 | 会话 ID 获取 | 会话记录位置 | 结论 |
|---|---|---|---|
| Claude Code | `ls -t ~/.claude/projects/<项目slug>/*.jsonl \| head -1` 取最新修改；同项目并行会话先 grep 一句当前对话特征文本确认 | `~/.claude/projects/<slug>/<uuid>.jsonl` | 精确溯源 |
| Codex | 同 mtime 最新法 | `~/.codex/sessions/` 下 rollout jsonl | 精确溯源 |
| Trae | 会话级标识为记忆文件名的 24 位 hex（按「项目 → 日期 → 会话」组织） | `~/.trae-cn/memory/projects/<项目slug>/<YYYYMMDD>/session_memory_<24位hex>.jsonl`（中国版；国际版 `~/.trae/`；每行一个 JSON：intent / actions / outcome / learned） | 溯源到**蒸馏摘要**（2026-12-24 实机验证，非完整对话原文）；完整对话走云端，本地无全量 transcript——档位比 Claude Code 低一档、比 WorkBuddy 好 |
| Antigravity | 会话 ID 注入模型上下文可直接引用；或环境变量 `ANTIGRAVITY_CONVERSATION_ID`（无并行冲突） | `~/.gemini/antigravity/brain/<id>/.system_generated/logs/transcript.jsonl`（精简）/ `transcript_full.jsonl`（完整） | 精确溯源（2026-12-24 实机验证）；文档可写 `[说明](conversation://<id>)` 跳转链接；另有本地 ConversationService HTTP API |
| ZCode | `~/.zcode/cli/db/db.sqlite` 的 `session` 表 `id`（`sess_<uuid>`；辅以日志 `~/.zcode/cli/log/zcode-YYYY-MM-DD.jsonl` 中的 `"sessionId"`） | `~/.zcode/cli/db/db.sqlite` 的 `message` / `part` 表（按 `session_id` 关联，全量对话）；另有 `~/.zcode/cli/rollout/model-io-<sessionId>.jsonl`（模型 IO，仅开启全量保留时） | **精确溯源**（2026-12-24 实机验证，241 个会话 / 25887 条 message）；与 Claude Code 同档 |
| WorkBuddy | 会话文件名 `<sessionId>.jsonl`（UUID）即会话 ID；索引 `~/.workbuddy/workbuddy.db` 的 `sessions.id` | `~/.workbuddy/projects/<项目slug>/<sessionId>.jsonl`（每行带 `sessionId`，首行多为 `session-meta`；同目录 `.meta.json` 带 `acpConnectionId`） | **精确溯源**（2026-12-24 实机验证，297 个 jsonl / 305 条 DB 会话）；与 Claude Code 同档 |

### ZCode 取法（2026-12-24 实机验证）

- **主账本**：`~/.zcode/cli/db/db.sqlite`（SQLite），`session` 表字段 `id`（`sess_<uuid>`）、`title`、
  `directory` / `path` / `owner_project_path`、`time_created` / `time_updated`、`trace_id`、`last_outcome`；
  全量对话在 `message`（`session_id`）与 `part`（`message_id` / `session_id`，`data` 为 JSON 文本）。
- **定位当前 / 最近会话**：
  ```bash
  # 日志里带 sessionId，取最新日志即可看到最近活跃会话
  grep -o '"sessionId":"[^"]*"' "$(ls -t ~/.zcode/cli/log/zcode-*.jsonl | head -1)" | tail -1
  # 或从主账本按项目 + 时间查（并行会话用 title / directory 区分）
  python -c "import sqlite3,os;c=sqlite3.connect('file:'+os.path.expanduser('~/.zcode/cli/db/db.sqlite')+'?mode=ro',uri=True);print(c.execute('select id,title,directory,time_updated from session order by time_updated desc limit 5').fetchall())"
  ```
  同项目并行会话：用 `title` / `directory` 匹配，或在 `part.data` 里 grep 当前对话特征文本确认。
- **其他会话记录**（按场景补充）：
  - `~/.zcode/cli/rollout/model-io-<sessionId>.jsonl`：模型 IO 记录，文件名去掉 `model-io-` 前缀即 `session.id`；
    仅开启全量保留（`modelIoFullRetentionEnabled`）时存在，非全量。
  - `~/.zcode/cli/agents/session_<id>/agent_<uuid>/metadata.json`：子代理记录，`parentSessionId` 指回主会话。
  - `~/.zcode/v2/sessions/<项目hash>/claude-import-<id>.json`：从 Claude Code 迁移的会话，
    `meta.taskId` / `meta.title` / `meta.workspacePath` + `messages` 全文。
- **注意**：ZCode 设置里的「Memory（自动提炼事实，不可查看/清除）」与会话记录是两回事，
  不影响从上表读取完整对话。

### WorkBuddy 取法（2026-12-24 实机验证）

- **会话记录**：`~/.workbuddy/projects/<项目slug>/<sessionId>.jsonl`，文件名（去掉 `.jsonl`）就是 UUID 会话 ID；
  首行通常是 `{"type":"session-meta","sessionId":"<uuid>",...}`（部分旧会话首行直接是消息，但每行仍带 `sessionId`），
  同目录 `<sessionId>.meta.json` 记有 `acpConnectionId`。项目 slug 形如 `c-Users-wanghaofeng-...`（盘符 + 路径转连字符）。
- **索引库**：`~/.workbuddy/workbuddy.db` → `sessions` 表，字段 `id`、`title`、`custom_title`、`cwd`、
  `created_at` / `updated_at` / `last_activity_at`、`deleted_at`；297 个 jsonl 与 DB 会话 ID 一一对应。
- **定位当前 / 最近会话**：
  ```bash
  # 项目目录下的最新 jsonl，文件名即 sessionId
  ls -t ~/.workbuddy/projects/<项目slug>/*.jsonl | head -1
  # 或从索引库按 cwd + 时间查（并行会话看 title / custom_title）
  python -c "import sqlite3,os;c=sqlite3.connect('file:'+os.path.expanduser('~/.workbuddy/workbuddy.db')+'?mode=ro',uri=True);print(c.execute('select id,title,cwd,updated_at from sessions where deleted_at is null order by updated_at desc limit 5').fetchall())"
  ```
  同项目并行会话：用 DB 里的 `title` / `cwd` 或 jsonl 内特征文本 grep 确认；溯源路径写 `<项目slug>/<sessionId>.jsonl`
  或完整 `~/.workbuddy/projects/...` 路径。

## 不用 hooks 的原因（定版）

SessionStart hook 能拿到 session_id，但要带脚本与 settings 配置，违背纯 markdown 零依赖口径——
故用 mtime / 上下文 / 环境变量 / 本地 DB 查询法。用户本机若已因其他用途配置了 hook 并能拿到 session_id，
直接引用即可，但本 skill 不要求新增 hooks。
