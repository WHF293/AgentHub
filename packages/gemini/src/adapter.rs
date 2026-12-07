//! Gemini CLI adapter —— 路径与资产探测（geminicli.org.cn/docs/cli 官方口径）。
//! Skills：~/.gemini/skills（整目录软链 → ~/.agenthub/skills；需 settings.json
//!         experimental.skills = true，建链时自动开启）
//! MCP：~/.gemini/settings.json 顶层 mcpServers（stdio = command，streamableHttp =
//!      httpUrl，sse = url；trust/timeout/oauth 非托管字段经合并式写入保留）
//! 全局记忆：~/.gemini/GEMINI.md（每次会话加载）
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use agenthub_core::adapters::{
    MemoryTarget,
    agent_home, eq_path, link_status_for, AgentAdapter, AgentCaps, McpConfig, McpEntry, McpLive,
    SkillsLink,
};
use agenthub_core::fsutil::{self, LinkMode, Res};
use agenthub_core::store::Store;

pub fn dir() -> PathBuf {
    agent_home().join(".gemini")
}
pub fn skills_dir() -> PathBuf {
    dir().join("skills")
}
/// 用户级设置（顶层 mcpServers + experimental.skills + 其余 Gemini 自有键）
pub fn settings_json() -> PathBuf {
    dir().join("settings.json")
}
/// 全局指令记忆（Gemini 每次会话加载）
pub fn gemini_md() -> PathBuf {
    dir().join("GEMINI.md")
}

pub fn installed() -> bool {
    dir().is_dir()
}

// ─── AgentAdapter 实现（可插拔） ───

/// Gemini CLI 适配器：skills 整目录链 + settings.json MCP + GEMINI.md 记忆。
pub struct GeminiAdapter;

impl AgentAdapter for GeminiAdapter {
    fn id(&self) -> &'static str {
        "gemini"
    }
    fn display_name(&self) -> &'static str {
        "Gemini CLI"
    }
    fn desc(&self) -> &'static str {
        "skills 整目录链（experimental.skills 自动开）/ settings.json MCP / GEMINI.md 记忆"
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
        SkillsLink::WholeDir
    }

    /// WholeDir 端：单 skill 分发 = 整目录链确保（中央仓库变动天然生效）
    fn relink_skill(&self, _name: &str, central: &Path, backups: &Path, mode: LinkMode) -> Res<String> {
        self.ensure_skills_link(central, backups, mode)
    }

    /// Gemini 整目录链：~/.gemini/skills → ~/.agenthub/skills
    fn ensure_skills_link(&self, central: &Path, backups: &Path, mode: LinkMode) -> Res<String> {
        let cdir = skills_dir();
        let central_str = central.to_string_lossy().to_string();
        let action = if fsutil::is_link(&cdir) {
            if fsutil::link_target(&cdir)
                .map(|t| eq_path(&t.to_string_lossy(), &central_str))
                .unwrap_or(false)
            {
                "already-linked".to_string()
            } else {
                std::fs::remove_dir(&cdir).map_err(|e| format!("移除旧整链失败: {e}"))?;
                fsutil::make_dir_link(&cdir, central, mode)?;
                "relinked".to_string()
            }
        } else if cdir.is_dir() {
            // 防御：确认目录内所有实目录 skill 都已入中央仓库再腾挪
            for info in agenthub_core::adapters::scan_skills_dir(&cdir) {
                if info.importable && !central.join(&info.name).is_dir() {
                    let dest = central.join(&info.name);
                    fsutil::copy_dir_recursive(Path::new(&info.path), &dest)
                        .map_err(|e| format!("补导「{}」失败: {e}", info.name))?;
                }
            }
            fsutil::move_dir_to_backup(&cdir, backups)?;
            fsutil::make_dir_link(&cdir, central, mode)?;
            "replaced-with-link".to_string()
        } else {
            std::fs::create_dir_all(cdir.parent().unwrap()).map_err(|e| e.to_string())?;
            fsutil::make_dir_link(&cdir, central, mode)?;
            "created".to_string()
        };
        if action != "already-linked" {
            enable_skills_flag()?;
        }
        Ok(action)
    }

    /// 整链生效时单 skill 恒为 linked
    fn skill_link_status(&self, name: &str, central: &Path) -> String {
        if self.whole_link_active(central) {
            "linked".into()
        } else {
            link_status_for(&skills_dir().join(name), central)
        }
    }

    fn whole_link_active(&self, central: &Path) -> bool {
        let cdir = skills_dir();
        fsutil::is_link(&cdir)
            && fsutil::link_target(&cdir)
                .map(|t| eq_path(&t.to_string_lossy(), &central.to_string_lossy()))
                .unwrap_or(false)
    }

    /// 解绑：整目录链还原（experimental.skills 开关保留不动，属用户配置）
    fn unbind(&self, _store: &Store, opts: &agenthub_core::adapters::UnbindOpts) -> Res<Vec<String>> {
        let central = agenthub_core::store::central_skills_dir();
        let action = agenthub_core::unbind::unlink_restore_dir(
            &skills_dir(),
            &central,
            &agenthub_core::store::backups_dir(),
            &opts.archive_dir,
        )?;
        Ok(vec![format!("Gemini skills 整目录链：{action}")])
    }

    fn mcp_config(&self) -> McpConfig {
        McpConfig { path: settings_json(), container: &["mcpServers"] }
    }

    /// Gemini 条目无统一禁用字段（删条目 = 停用），非对象/空条目视作异常禁用态
    fn mcp_entry_live(&self, entry: &Value) -> McpLive {
        let ok = entry.as_object().map(|o| {
            o.contains_key("command")
                || o.contains_key("url")
                || o.contains_key("httpUrl")
                || o.contains_key("type")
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

    /// 生成 Gemini mcpServers 子对象。类型映射：streamableHttp → httpUrl 键，
    /// sse → url 键，stdio → command/args/env；trust/timeout/oauth 等经 existing 保留。
    fn to_mcp_entry(&self, e: &McpEntry, existing: Option<&Value>) -> Option<Value> {
        if !self.supports_kind(&e.kind) {
            return None;
        }
        let mut entry = existing
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        entry.remove("type");
        match e.kind.as_str() {
            "streamableHttp" => {
                entry.insert("httpUrl".into(), json!(e.url.clone().unwrap_or_default()));
                entry.remove("url");
            }
            "sse" => {
                entry.insert("url".into(), json!(e.url.clone().unwrap_or_default()));
                entry.remove("httpUrl");
            }
            _ => {
                entry.remove("httpUrl");
                entry.remove("url");
            }
        }
        if let Some(cmd) = &e.command {
            entry.insert("command".into(), json!(cmd));
        } else if e.kind == "stdio" {
            return None; // stdio 缺 command 无法落地，跳过
        }
        if !e.args.is_empty() {
            entry.insert("args".into(), json!(e.args));
        } else {
            entry.remove("args");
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

    /// 全局记忆目标：~/.gemini/GEMINI.md（Gemini 每次会话加载）
    fn memory_targets(&self) -> Vec<MemoryTarget> {
        vec![MemoryTarget {
            path: gemini_md(),
            id: "gemini-memory".into(),
            label: "Gemini CLI · GEMINI.md".into(),
            readonly_default: false,
        }]
    }
    fn data_dirs(&self) -> Vec<PathBuf> {
        vec![dir()]
    }
    /// 项目指令文件：GEMINI.md
    fn instruction_file(&self) -> Option<(&'static str, &'static str)> {
        Some(("GEMINI.md", "gemini"))
    }
}

/// 确保 settings.json 的 experimental.skills = true（技能发现前置开关；
/// 备份 → 原子写，其余 Gemini 自有键合并保留）
fn enable_skills_flag() -> Res<()> {
    let p = settings_json();
    let mut v: Value = fsutil::read_opt(&p)
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_else(|| json!({}));
    let Some(obj) = v.as_object_mut() else {
        return Ok(()); // 顶层非对象（异常文件）不动
    };
    let exp = obj.entry("experimental").or_insert_with(|| json!({}));
    if exp.get("skills").and_then(Value::as_bool) == Some(true) {
        return Ok(());
    }
    if let Some(em) = exp.as_object_mut() {
        em.insert("skills".into(), json!(true));
    }
    if !p.parent().map(|d| d.is_dir()).unwrap_or(false) {
        std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    }
    fsutil::backup_file(&p, &agenthub_core::store::backups_dir().join("gemini-settings"))?;
    let out = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
    fsutil::atomic_write(&p, &out)
}

/// 注册表单例（src-tauri 组装层收进 core 注册表）
pub static GEMINI_ADAPTER: GeminiAdapter = GeminiAdapter;
