//! CodeBuddy Code CLI adapter —— 路径与资产探测。
//! Skills：~/.codebuddy/skills（整目录软链 → ~/.agenthub/skills；CodeBuddy Code CLI
//!         用户级扫描根 getHomeSkillsDir() = join(homeDir, "skills")，home 默认 ~/.codebuddy）
//! MCP / 记忆 / 用量：本期不接（caps.mcp = false）
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use agenthub_core::adapters::{
    agent_home, eq_path, link_status_for, AgentAdapter, AgentCaps, SkillsLink,
};
use agenthub_core::fsutil::{self, LinkMode, Res};
use agenthub_core::store::Store;

pub fn dir() -> PathBuf {
    agent_home().join(".codebuddy")
}
pub fn skills_dir() -> PathBuf {
    dir().join("skills")
}

pub fn installed() -> bool {
    dir().is_dir()
}

// ─── AgentAdapter 实现（可插拔） ───

/// CodeBuddy Code CLI 适配器：skills 整目录链；MCP / 记忆 / 用量待接。
pub struct CodebuddyAdapter;

impl AgentAdapter for CodebuddyAdapter {
    fn id(&self) -> &'static str {
        "codebuddy"
    }
    fn display_name(&self) -> &'static str {
        "CodeBuddy CLI"
    }
    fn desc(&self) -> &'static str {
        "skills 整目录链（~/.codebuddy/skills，Orca/CodeBuddy Code 可见）/ MCP、记忆、用量待接"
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

    /// CodeBuddy 整目录链：~/.codebuddy/skills → ~/.agenthub/skills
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
        Ok(vec![format!("CodeBuddy skills 整目录链：{action}")])
    }

    fn data_dirs(&self) -> Vec<PathBuf> {
        vec![dir()]
    }
}

/// 注册表单例（src-tauri 组装层收进 core 注册表）
pub static CODEBUDDY_ADAPTER: CodebuddyAdapter = CodebuddyAdapter;
