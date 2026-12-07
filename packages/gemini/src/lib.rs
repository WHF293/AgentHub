//! Gemini CLI 插件包：适配器（skills 整目录链 + experimental.skills 开启 /
//! settings.json mcpServers 管理 / GEMINI.md 全局记忆）。
//!
//! 路径约定（geminicli.org.cn/docs/cli + 官方文档实测口径）：
//! - 技能（用户级）：~/.gemini/skills（SKILL.md 开放标准；需 settings.json
//!   experimental.skills = true，建链时由适配器自动开启）
//! - MCP：~/.gemini/settings.json 顶层 mcpServers（stdio = command/args/env，
//!   streamableHttp = httpUrl，sse = url；trust/timeout/oauth 等非托管字段保留）
//! - 全局指令记忆：~/.gemini/GEMINI.md
//!
//! 接入点：src-tauri 组装层把 [`adapter::GEMINI_ADAPTER`] 收进 core 注册表。

pub mod adapter;
