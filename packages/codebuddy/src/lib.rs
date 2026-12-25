//! CodeBuddy Code CLI 插件包：适配器（skills 整目录链）。
//!
//! 路径约定（CodeBuddy Code CLI `dist/codebuddy.js` 实测）：
//! - 用户级技能：~/.codebuddy/skills（getHomeSkillsDir() = join(homeDir, "skills")，
//!   home 默认 ~/.codebuddy；整目录软链 → ~/.agenthub/skills）
//! - 项目级技能：<cwd>/.codebuddy/skills
//! - 其余扫描根：~/.codebuddy/connectors/skills、内置 builtin/skills
//! - 不读 ~/.workbuddy/skills，也不读 ~/.claude/skills
//! - MCP / 记忆 / 用量：本期不接（caps.mcp = false，collect_usage 未实现）
//!
//! 接入点：src-tauri 组装层把 [`adapter::CODEBUDDY_ADAPTER`] 收进 core 注册表。

pub mod adapter;
