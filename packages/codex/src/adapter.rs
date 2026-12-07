//! Codex CLI adapter —— 路径与资产探测。
//! Skills：~/.codex/skills（整目录软链 → ~/.agenthub/skills；Codex 启动扫描
//!         $CODEX_HOME/skills 并跟随软链，v0.86+ 亦支持软链 SKILL.md）
//! 全局记忆：~/.codex/AGENTS.md（每次会话加载）
//! MCP：~/.codex/config.toml（TOML，v1 不接 —— caps.mcp = false）
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use agenthub_core::adapters::{
    MemoryTarget,
    agent_home, eq_path, link_status_for, AgentAdapter, AgentCaps, SkillsLink,
};
use agenthub_core::fsutil::{self, LinkMode, Res};
use agenthub_core::store::Store;

pub fn dir() -> PathBuf {
    agent_home().join(".codex")
}
pub fn skills_dir() -> PathBuf {
    dir().join("skills")
}
/// 全局指令记忆（Codex 每次会话加载）
pub fn agents_md() -> PathBuf {
    dir().join("AGENTS.md")
}
/// 主配置（TOML；MCP mcp_servers 与 skills.directory 在此，v1 暂不写）
pub fn config_toml() -> PathBuf {
    dir().join("config.toml")
}

pub fn installed() -> bool {
    dir().is_dir()
}

// ─── AgentAdapter 实现（可插拔） ───

/// Codex CLI 适配器：skills 整目录链 + AGENTS.md 记忆；MCP(TOML) 与用量采集待接。
pub struct CodexAdapter;

impl AgentAdapter for CodexAdapter {
    fn id(&self) -> &'static str {
        "codex"
    }
    fn display_name(&self) -> &'static str {
        "Codex CLI"
    }
    fn desc(&self) -> &'static str {
        "skills 整目录链 / AGENTS.md 全局记忆 / MCP(TOML) 待接 / 用量待接"
    }
    fn caps(&self) -> AgentCaps {
        AgentCaps { skills: true, mcp: false }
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

    /// Codex 整目录链：~/.codex/skills → ~/.agenthub/skills
    fn ensure_skills_link(&self, central: &Path, backups: &Path, mode: LinkMode) -> Res<String> {
        let cdir = skills_dir();
        let central_str = central.to_string_lossy().to_string();
        if fsutil::is_link(&cdir) {
            if fsutil::link_target(&cdir)
                .map(|t| eq_path(&t.to_string_lossy(), &central_str))
                .unwrap_or(false)
            {
                return Ok("already-linked".into());
            }
            std::fs::remove_dir(&cdir).map_err(|e| format!("移除旧整链失败: {e}"))?;
            fsutil::make_dir_link(&cdir, central, mode)?;
            return Ok("relinked".into());
        }
        if cdir.is_dir() {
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
            return Ok("replaced-with-link".into());
        }
        std::fs::create_dir_all(cdir.parent().unwrap()).map_err(|e| e.to_string())?;
        fsutil::make_dir_link(&cdir, central, mode)?;
        Ok("created".into())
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
        Ok(vec![format!("Codex skills 整目录链：{action}")])
    }

    // ── Memory 域 ──

    /// 全局记忆目标：~/.codex/AGENTS.md（Codex 每次会话加载）
    fn memory_targets(&self) -> Vec<MemoryTarget> {
        vec![MemoryTarget {
            path: agents_md(),
            id: "codex-memory".into(),
            label: "Codex CLI · AGENTS.md".into(),
            readonly_default: false,
        }]
    }
    fn data_dirs(&self) -> Vec<PathBuf> {
        vec![dir()]
    }
    /// 项目指令文件：AGENTS.md（Codex 全局与项目级同名约定）
    fn instruction_file(&self) -> Option<(&'static str, &'static str)> {
        Some(("AGENTS.md", "codex"))
    }
}

/// 注册表单例（src-tauri 组装层收进 core 注册表）
pub static CODEX_ADAPTER: CodexAdapter = CodexAdapter;
