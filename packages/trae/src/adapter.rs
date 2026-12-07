//! Trae adapter —— 路径与资产探测（docs.trae.cn + 本机 %APPDATA%\Trae 实测）。
//! 数据目录：%APPDATA%\Trae（候选含 Trae CN / TRAE SOLO CN，取首个存在者）
//! MCP：<数据目录>\User\mcp.json（{mcpServers:{…}}；stdio 无 type 键，HTTP 只填
//!      url/headers —— 与 Claude 类似「无禁用字段，在场即启用」）
//! Skills：~/.trae/skills（全局逐项链；Trae IDE 可能重写目录内容，逐项链比整链稳）
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use agenthub_core::adapters::{
    agent_home, eq_path, link_status_for, AgentAdapter, AgentCaps, McpConfig, McpEntry, McpLive,
    SkillsLink,
};
use agenthub_core::fsutil::{self, LinkMode, Res};
use agenthub_core::store::Store;

/// 数据目录候选（国际版 Trae / 国内版 Trae CN / TRAE SOLO CN）
fn data_dir_candidates() -> Vec<PathBuf> {
    let Some(appdata) = std::env::var("APPDATA").ok().map(PathBuf::from) else {
        return Vec::new();
    };
    vec![
        appdata.join("Trae"),
        appdata.join("Trae CN"),
        appdata.join("TRAE SOLO CN"),
    ]
}

/// 首个存在的数据目录；都不存在时返回首个候选（写路径兜底）
pub fn data_dir() -> Option<PathBuf> {
    let cands = data_dir_candidates();
    cands.iter().find(|p| p.is_dir()).cloned().or(cands.into_iter().next())
}

/// IDE 用户级 MCP 配置（{mcpServers:{…}}）
pub fn mcp_json() -> PathBuf {
    data_dir()
        .unwrap_or_default()
        .join("User")
        .join("mcp.json")
}
/// 全局技能目录（官方约定 ~/.trae/skills；项目级 .trae/skills 不归 AgentHub 管）
pub fn skills_dir() -> PathBuf {
    agent_home().join(".trae").join("skills")
}

pub fn installed() -> bool {
    data_dir_candidates().iter().any(|p| p.is_dir())
}

// ─── AgentAdapter 实现（可插拔） ───

/// Trae 适配器：skills 逐项链 + User mcp.json（无禁用字段，在场即启用）。
pub struct TraeAdapter;

impl AgentAdapter for TraeAdapter {
    fn id(&self) -> &'static str {
        "trae"
    }
    fn display_name(&self) -> &'static str {
        "Trae"
    }
    fn desc(&self) -> &'static str {
        "skills 逐项链（~/.trae/skills）/ User mcp.json / 用量待接"
    }
    fn caps(&self) -> AgentCaps {
        AgentCaps { skills: true, mcp: true }
    }
    fn installed(&self) -> bool {
        installed()
    }

    fn skills_dir(&self) -> PathBuf {
        skills_dir()
    }
    fn skills_link(&self) -> SkillsLink {
        SkillsLink::PerSkill
    }

    /// Trae 单 skill 建链：返回 "relinked" = 本次重建，"kept" = 本就指向中央仓库无需动作
    fn relink_skill(&self, name: &str, central: &Path, backups: &Path, mode: LinkMode) -> Res<String> {
        let central_skill = central.join(name);
        let target = skills_dir().join(name);
        if fsutil::is_link(&target) {
            if fsutil::link_target(&target)
                .map(|t| eq_path(&t.to_string_lossy(), &central_skill.to_string_lossy()))
                .unwrap_or(false)
            {
                return Ok("kept".into());
            }
            std::fs::remove_dir(&target).map_err(|e| format!("移除旧链接失败: {e}"))?;
        } else if target.exists() {
            fsutil::move_dir_to_backup(&target, backups)?;
        }
        std::fs::create_dir_all(skills_dir()).map_err(|e| e.to_string())?;
        fsutil::make_dir_link(&target, &central_skill, mode)?;
        Ok("relinked".into())
    }

    /// 整端确保 = 逐项链每个中央仓库 skill（迁移主流程直接循环 relink_skill）
    fn ensure_skills_link(&self, central: &Path, backups: &Path, mode: LinkMode) -> Res<String> {
        let mut relinked = 0usize;
        let infos = agenthub_core::adapters::scan_skills_dir(central);
        let total = infos.len();
        for info in infos {
            if self.relink_skill(&info.name, central, backups, mode)? == "relinked" {
                relinked += 1;
            }
        }
        Ok(format!("逐项链 {relinked}/{total}"))
    }

    /// 解绑：逐项链还原 —— skills_dir 下每个指向中央仓库的链接删链并还原独立实体
    fn unbind(&self, _store: &Store, opts: &agenthub_core::adapters::UnbindOpts) -> Res<Vec<String>> {
        let central = agenthub_core::store::central_skills_dir();
        let steps = agenthub_core::unbind::unlink_restore_per_skill(
            &skills_dir(),
            &central,
            &agenthub_core::store::backups_dir(),
            &opts.archive_dir,
        )?;
        Ok(vec![format!("Trae skills 逐项链：{}", steps.join("；"))])
    }

    fn skill_link_status(&self, name: &str, central: &Path) -> String {
        link_status_for(&skills_dir().join(name), central)
    }

    fn mcp_config(&self) -> McpConfig {
        McpConfig { path: mcp_json(), container: &["mcpServers"] }
    }

    /// Trae 条目无禁用字段（设置里停用 = 删条目），非对象/空条目视作异常禁用态
    fn mcp_entry_live(&self, entry: &Value) -> McpLive {
        let ok = entry.as_object().map(|o| {
            o.contains_key("command") || o.contains_key("url") || o.contains_key("type")
        });
        if ok.unwrap_or(false) {
            McpLive::Present
        } else {
            McpLive::Disabled
        }
    }

    fn supports_kind(&self, kind: &str) -> bool {
        matches!(kind, "stdio" | "streamableHttp" | "sse")
    }

    /// 生成 Trae mcpServers 子对象：不写 type 键（stdio = command 在场，HTTP = url 在场）；
    /// 非托管字段（fromGalleryId 等）经 existing 保留。
    fn to_mcp_entry(&self, e: &McpEntry, existing: Option<&Value>) -> Option<Value> {
        if !self.supports_kind(&e.kind) {
            return None;
        }
        let mut entry = existing
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        entry.remove("type");
        if let Some(cmd) = &e.command {
            entry.insert("command".into(), json!(cmd));
        } else {
            entry.remove("command");
        }
        if !e.args.is_empty() {
            entry.insert("args".into(), json!(e.args));
        } else {
            entry.remove("args");
        }
        if let Some(url) = &e.url {
            entry.insert("url".into(), json!(url));
        } else {
            entry.remove("url");
        }
        if !e.env.is_empty() {
            entry.insert("env".into(), json!(e.env));
        } else {
            entry.remove("env");
        }
        if !e.headers.is_empty() && e.command.is_none() {
            entry.insert("headers".into(), json!(e.headers));
        } else {
            entry.remove("headers");
        }
        Some(Value::Object(entry))
    }

    // ── Memory 域 ──

    fn data_dirs(&self) -> Vec<PathBuf> {
        data_dir().into_iter().collect()
    }
}

/// 注册表单例（src-tauri 组装层收进 core 注册表）
pub static TRAE_ADAPTER: TraeAdapter = TraeAdapter;
