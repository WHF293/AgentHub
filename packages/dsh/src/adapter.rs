//! DeepSeek Harness (dsh) adapter —— 路径与资产探测。
//! Skills：~/.dsh/skills（整目录软链 → ~/.agenthub/skills；DSH 自动扫描并监视）
//! MCP：~/.dsh/mcp.json 顶层 mcpServers（stdio = command/args/env，
//!      streamableHttp = url/headers；非托管字段经合并式写入保留）
//! 全局记忆：~/.dsh/AGENTS.md（DSH 专用主指令入口）
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use agenthub_core::adapters::{
    agent_home, eq_path, link_status_for, AgentAdapter, AgentCaps, McpConfig, McpEntry, McpLive,
    MemoryTarget, SkillsLink,
};
use agenthub_core::fsutil::{self, LinkMode, Res};
use agenthub_core::store::Store;

/// DSH 配置根，尊重 DSH_HOME 覆盖（缺省 ~/.dsh）
pub fn dir() -> PathBuf {
    std::env::var("DSH_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| agent_home().join(".dsh"))
}
pub fn skills_dir() -> PathBuf {
    dir().join("skills")
}
/// 全局 MCP 配置（顶层 mcpServers）
pub fn mcp_json() -> PathBuf {
    dir().join("mcp.json")
}
/// 全局指令记忆（DSH 专用 AGENTS.md）
pub fn agents_md() -> PathBuf {
    dir().join("AGENTS.md")
}

pub fn installed() -> bool {
    dir().is_dir()
}

// ─── AgentAdapter 实现（可插拔） ───

/// DeepSeek Harness 适配器：skills 整目录链 + mcp.json MCP + AGENTS.md 记忆。
pub struct DshAdapter;

impl AgentAdapter for DshAdapter {
    fn id(&self) -> &'static str {
        "dsh"
    }
    fn display_name(&self) -> &'static str {
        "DeepSeek Harness"
    }
    fn desc(&self) -> &'static str {
        "skills 整目录链（~/.dsh/skills）/ mcp.json MCP / AGENTS.md 全局记忆"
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

    /// DSH 整目录链：~/.dsh/skills → ~/.agenthub/skills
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

    /// 解绑：整目录链还原
    fn unbind(&self, _store: &Store, opts: &agenthub_core::adapters::UnbindOpts) -> Res<Vec<String>> {
        let central = agenthub_core::store::central_skills_dir();
        let action = agenthub_core::unbind::unlink_restore_dir(
            &skills_dir(),
            &central,
            &agenthub_core::store::backups_dir(),
            &opts.archive_dir,
        )?;
        Ok(vec![format!("DeepSeek Harness skills 整目录链：{action}")])
    }

    fn mcp_config(&self) -> McpConfig {
        McpConfig { path: mcp_json(), container: &["mcpServers"] }
    }

    /// 条目对象含 command / url 即启用；disabled=true 或空对象视为停用
    fn mcp_entry_live(&self, entry: &Value) -> McpLive {
        let ok = entry.as_object().map(|o| {
            o.get("disabled").and_then(Value::as_bool) != Some(true)
                && (o.contains_key("command") || o.contains_key("url"))
        });
        if ok.unwrap_or(false) {
            McpLive::Present
        } else {
            McpLive::Disabled
        }
    }

    fn supports_kind(&self, kind: &str) -> bool {
        matches!(kind, "stdio" | "streamableHttp")
    }

    /// 生成 DSH mcpServers 子对象：stdio → command/args/env；
    /// streamableHttp → url/headers；其余非托管字段经 existing 保留
    fn to_mcp_entry(&self, e: &McpEntry, existing: Option<&Value>) -> Option<Value> {
        if !self.supports_kind(&e.kind) {
            return None;
        }
        let mut entry = existing
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        entry.remove("disabled");
        entry.remove("type");
        if e.kind == "streamableHttp" {
            entry.insert("url".into(), json!(e.url.clone().unwrap_or_default()));
            entry.remove("command");
            entry.remove("args");
            if !e.headers.is_empty() {
                entry.insert("headers".into(), json!(e.headers));
            } else {
                entry.remove("headers");
            }
            entry.remove("env");
        } else {
            entry.remove("url");
            entry.remove("headers");
            let cmd = e.command.as_ref()?;
            entry.insert("command".into(), json!(cmd));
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
        }
        Some(Value::Object(entry))
    }

    // ── Memory 域 ──

    /// 全局记忆目标：~/.dsh/AGENTS.md（DSH 专用主指令入口）
    fn memory_targets(&self) -> Vec<MemoryTarget> {
        vec![MemoryTarget {
            path: agents_md(),
            id: "dsh-memory".into(),
            label: "DeepSeek Harness · AGENTS.md".into(),
            readonly_default: false,
        }]
    }
    fn data_dirs(&self) -> Vec<PathBuf> {
        vec![dir()]
    }
    /// 项目指令文件：AGENTS.md
    fn instruction_file(&self) -> Option<(&'static str, &'static str)> {
        Some(("AGENTS.md", "dsh"))
    }
}

/// 注册表单例（src-tauri 组装层收进 core 注册表）
pub static DSH_ADAPTER: DshAdapter = DshAdapter;
