//! Codex CLI 插件包：适配器（skills 整目录链 / AGENTS.md 全局记忆）。
//!
//! 路径约定（官方文档 developers.openai.com/codex/customization + 社区实测）：
//! - 技能：~/.codex/skills（SKILL.md 开放标准，跟随软链目录；$CODEX_HOME 缺省 ~/.codex）
//! - 全局指令记忆：~/.codex/AGENTS.md
//! - MCP：~/.codex/config.toml（TOML 格式，v1 暂不接，待 core 引擎 TOML 支持）
//! - 用量采集：v1 暂无（rollout jsonl 解析后续补）
//!
//! 接入点：src-tauri 组装层把 [`adapter::CODEX_ADAPTER`] 收进 core 注册表。

pub mod adapter;
