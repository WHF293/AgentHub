# 接管本端自带记忆（init 第 5 步细则）

> init 执行到第 5 步时必读。agent 自带的记忆机制不知道 `.ai/` 的存在，
> 不处理就会与 `.ai/` 并行、各写各的——这是记忆分叉的根源。
> 仅当本机存在该端的记忆目录时执行，否则跳过并在清单里注明。

## Claude Code（`~/.claude` 存在时；目前唯一查到有官方开关的端）

a. **先搬存量**：该项目的自带记忆在 `~/.claude/projects/<项目路径 slug>/memory/`（slug 为项目路径编码；
   拿不准就列出 `~/.claude/projects/` 按目录名比对）。有内容则按 consolidate 的闸门蒸入
   `.ai/MEMORY.md` / `.ai/memory/`，原文件原样保留。必须在 b 之前做：关闭后 Claude Code 不再加载旧目录。
b. **关闭自带记忆（项目级）**：向项目的 `.claude/settings.local.json` 合并写入 `"autoMemoryEnabled": false`
   （保留已有其他键；无文件则创建；写前备份到 `.ai/backups/`，写后确认 JSON 可解析）。执行前告知用户：
   只影响本项目在 Claude Code 里的 Auto Memory，删掉该键即恢复；用项目级而不是用户级，避免影响
   没接入桥接的其他项目。请用户重开会话验证一次——让 Claude 记一条，旧目录不应出现新文件；
   仍写入则在同一文件的 `env` 里加 `"CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1"`。
c. **用户级常驻规则**：向 `~/.claude/CLAUDE.md` 幂等注入全局桥接块（原文见 references/bridge-blocks.md），
   让没 init 过的项目也知道走 `.ai/`。这一步改动用户家目录，**先说明并征得同意**；不同意则跳过，
   并提示新项目需逐个 init。

**改道方案**（用户明确要保留 Claude 的自动判断式记忆时不做 b）：在 `.claude/settings.local.json` 写
`autoMemoryDirectory`（必须是项目内的绝对路径，如 `<项目>/.ai/claude/`），并在 `.ai/MEMORY.md` 加一行索引，
例：`- **Claude 自动记忆（未过闸门）** → `.ai/claude/MEMORY.md`：Claude 自带记忆的索引，由 consolidate 收编`。
不要指到 `.ai/memory/`：Claude 会在里面维护自己的 `MEMORY.md` 索引，和根索引并存两套。

开关口径来自 code.claude.com/docs/en/memory（2026-12-06 补订，未实机验证）。

## 其他端（WorkBuddy / ZCode / Codex / Trae）

目前没查到官方开关，ZCode / Trae 默认关闭；只靠桥接块约束，漏出来的由 consolidate 收编。

## sync 联动：回写检查

init 时已关闭自带记忆，而 `~/.claude/projects/<slug>/memory/` 在 init 之后又有新增或修改的文件
→ 说明开关失效或被 `/memory` 切回（该命令写的是用户级设置）。把这些文件按 consolidate 蒸入 `.ai/`，
补回 `.claude/settings.local.json` 里的 `autoMemoryEnabled: false`，并提示用户重开会话验证。
