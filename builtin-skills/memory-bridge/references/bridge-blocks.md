# 桥接块原文与注入规则

> init（第 3 步）/ sync（第 1 步）注入或修复桥接块前必读。幂等规则与旧版判定都在这里。

## 注入幂等规则（init / sync 共用）

- 标记块存在且完整 → 跳过；标记存在但内容漂移 → 标记内整块替换；无标记 → 文件末尾追加。
- 查找顺序：`AGENTS.md` → `CLAUDE.md`；两者存在则都注入；都不存在则**创建 AGENTS.md** 再注入
  （AGENTS.md 覆盖度最高：Codex / ZCode / Antigravity 原生读，Claude Code 兼容读）。
- **旧版判定**（命中任一条即视为旧版，标记内整块替换为新版）：
  - 标记用旧名 `agent-hub:start/end`（视为已注入，更新内容时顺带换成新标记名）；
  - 读法那一行没有「路由索引」字样；
  - 缺「不要往里写项目记忆」那一行；
  - 记录规范里没有「溯源」字样（2026-12-24 版新增溯源子行规范）；
  - 索引维护那行没有「20 条」字样（2026-12-26 版新增索引滚动归档规范）。
- 改前备份到 `.ai/backups/`；简化实现，不做 hash 库存。

## 项目桥接块原文（标记 `memory-bridge:start/end`）

```markdown
<!-- memory-bridge:start -->
本项目所有 AI agent 共享记忆位于 `.ai/`：
- 开始任务前，先读 `.ai/MEMORY.md`（路由索引）：按条目的「场景 / 关键词」挑出相关文件再读，只读挑中的；
  索引没命中就把问题改写成关键词搜 `.ai/memory/`
- 完成实质工作后，记入 `.ai/memory/`（按主题归档，同一主题追加进已有文件，不要按日期重复建文件）：
  - 文件名规范：`YYYY-MM-DD-memoryTitle.md`
  - 每条记录必须标注记录人与时间：`- [YYYY-MM-DD HH:MM @agent名] 记录内容`
  - 重要坑 / 结论能定位时附一行溯源：`  > 溯源：<一句对话主题> · 会话 <id/路径>`（本端拿不到会话 ID 就只写主题）
  - 新建或合并主题文件后，必须在 `.ai/MEMORY.md` 同步增改它的索引行：`- **场景 / 关键词** → `memory/文件.md`：一句结论`（索引区只留最近更新的 20 条，超出的滚入 `memory/_index/archive.md`）
- 本端若有自带记忆（如 Claude Code 的 `~/.claude/projects/*/memory/`），不要往里写项目记忆；各端私有记忆目录只放指回 `.ai/` 的指针
- 开发方案、需求稿、UI 稿、项目资源、测试用例、临时文件是项目文档资产，
  按本项目既有目录规范落位（写前先探测 `.ai/` 实际目录），绝不混写进 memory/
- 稳定的项目约定写入 `.ai/PROJECT.md`
- 同一流程 / 方法类经验第 2 次被记录时，先问用户是否沉淀为 skill（或项目脚本）；确认前照常追加记录
<!-- memory-bridge:end -->
```

注入时可将「按本项目既有目录规范落位」一行替换为项目实际目录清单
（如「方案写 `.ai/dev-plans/`、需求稿放 `.ai/requirements/`、临时文件放 `.ai/tmp/`」），
让桥接块更精确；目录约定不确定时保留上面的通用表述。

## 全局桥接块原文（写入 `~/.claude/CLAUDE.md`，标记 `memory-bridge:global:start/end`）

> 由 init 第 5 步 c（或 sync 第 1 步）注入，**改动用户家目录，先说明并征得用户同意**；
> 幂等规则同上。不同意则跳过，并提示新项目需逐个 init。

```markdown
<!-- memory-bridge:global:start -->
项目记忆统一走各项目自己的 `.ai/`（memory-bridge skill）：
- 项目根有 `.ai/MEMORY.md`：开始任务前先读它（路由索引），只读索引里挑中的文件；完成实质工作后把有效结论
  记入 `.ai/memory/` 并同步维护索引。不要写 Claude 自带的 auto memory（`~/.claude/projects/*/memory/`）
- 项目根没有 `.ai/`：首次需要记东西、或用户提到记忆 / 踩坑沉淀时，先用 memory-bridge skill 执行 init
<!-- memory-bridge:global:end -->
```
