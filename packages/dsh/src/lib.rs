//! DeepSeek Harness (dsh) 插件包：适配器（skills 整目录链 / mcp.json MCP /
//! AGENTS.md 全局记忆）。
//!
//! 路径约定（DSH 官方与社区插件口径）：
//! - 配置根：$DSH_HOME（默认 ~/.dsh）
//! - 技能（用户级）：~/.dsh/skills（DSH 扫描 rank 100 的技能根；~/.agents/skills
//!   为多端共用目录，不接管以免波及未纳管的 agent）
//! - MCP：~/.dsh/mcp.json 顶层 mcpServers（stdio = command/args/env，
//!   streamableHttp = url/headers；其他键合并式保留）
//! - 全局指令记忆：~/.dsh/AGENTS.md（DSH 专用主指令入口，避免与共用
//!   ~/.agents/AGENTS.md 冲突）
//!
//! 接入点：src-tauri 组装层把 [`adapter::DSH_ADAPTER`] 收进 core 注册表。

pub mod adapter;
