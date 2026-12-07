//! Trae 插件包：适配器（skills 逐项链 / User mcp.json MCP 管理）。
//!
//! 路径约定（docs.trae.cn + 官方论坛 + 社区注册表，本机 Roaming\\Trae 实测）：
//! - 数据目录：%APPDATA%\\Trae（另有 Trae CN / TRAE SOLO CN 变体，候选探测取首个存在者）
//! - MCP：%APPDATA%\\<Trae 数据目录>\\User\\mcp.json（{mcpServers:{…}} JSON；条目含
//!   fromGalleryId 等非托管字段 —— core 引擎合并式写入天然保留）
//! - 技能（全局）：~/.trae/skills（项目级 .trae/skills 不由 AgentHub 管理）
//!
//! 接入点：src-tauri 组装层把 [`adapter::TRAE_ADAPTER`] 收进 core 注册表。

pub mod adapter;
