# 安装与分发（无 AgentHub 也能用）

本 skill 纯 markdown、零依赖、零构建，任何支持 SKILL.md 约定的 agent 都能直接安装：

| Agent | 安装位置 |
|---|---|
| Claude Code | `~/.claude/skills/memory-bridge/` |
| WorkBuddy | `~/.workbuddy/skills/memory-bridge/` |
| ZCode | `~/.zcode/skills/memory-bridge/` |
| AgentHub | Skill 岛安装（中央仓库 `~/.agenthub/skills/` 自动分发） |
| 其他 agent（Codex / Trae / Antigravity 等） | 无 skills 目录约定时，把 SKILL.md 正文追加进其全局指令文件（如 `~/.codex/AGENTS.md`、`~/.zcode/AGENTS.md`、`~/.gemini/GEMINI.md`）——规范与工作流同样生效 |

**安装只是让 skill 可被调用，不会改变 agent 的默认记忆行为。** 装完还要在**目标项目目录**里启动 agent 并执行
`/memory-bridge init`（每个项目一次，可重复执行）才算接入。Claude Code 的自带记忆由 init 一并接管
（见 init 第 5 步），不接管的话它会继续写 `~/.claude/projects/`。

- **zip 包分发**：AgentHub Skill 岛可把任意已安装 skill 导出为 zip（含全部子目录）；
  接收方解压进上表对应位置即可。没有 AgentHub 的同事直接拷贝整个 `memory-bridge/` 目录同样有效。
- **记忆内容不随 skill 分发**：`.ai/` 与全局记忆真身都在各用户本机，skill 只带机制不带数据。
