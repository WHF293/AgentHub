//! cli_accounts —— CLI 工具（CodeBuddy CLI / ZCode CLI）按账户隔离配置目录的多账号槽位。
//!
//! 与 WorkBuddy 槽位同构：账户页保存/切换/改名/删除，登录态只做文件级复制永不读内容。
//! 差异：CLI 的登录态写在各自配置目录里，切换 = 设置环境变量后启动进程，
//! 不需要覆写共享登录态文件，也不需要强杀其他账号的 CLI 实例（目录天然隔离）。
//!
//! 隔离变量（均经官方文档/安装内二进制实测确认）：
//! - CodeBuddy CLI：`CODEBUDDY_CONFIG_DIR`，直接指向该账户的 CodeBuddy 配置目录
//!   （默认 `~/.codebuddy`）。登录 = 以该变量启动 `codebuddy` 后在终端完成认证。
//! - ZCode CLI：`ZCODE_DATA_BASE_DIR`，指向数据基准目录（其下 `.zcode/v2/credentials.json`
//!   为登录态；`resources/config/provider/zcode-builtin.json` 是安装内内置 provider 配置，
//!   全局共享、不属于账户，故不复制）。登录 = 以该变量启动 `zcode.cjs` 后完成认证。

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::adapters::agent_home;
use crate::fsutil::{self, Res};
use crate::store::{self, Store};

/// CLI 账号类型（DB/UI 一律用稳定 id 字符串）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CliKind {
    Codebuddy,
    Zcodecli,
}

impl CliKind {
    pub fn parse(s: &str) -> Res<Self> {
        match s.trim().to_ascii_lowercase().replace('-', "").as_str() {
            "codebuddy" | "codebuddycli" => Ok(Self::Codebuddy),
            "zcodecli" => Ok(Self::Zcodecli),
            _ => Err(format!("未知 CLI 类型：{s}")),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Codebuddy => "codebuddy",
            Self::Zcodecli => "zcodecli",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Codebuddy => "CodeBuddy CLI",
            Self::Zcodecli => "ZCode CLI",
        }
    }

    /// 每个账户独立配置目录时设置的隔离环境变量
    pub fn env_var(self) -> &'static str {
        match self {
            Self::Codebuddy => "CODEBUDDY_CONFIG_DIR",
            Self::Zcodecli => "ZCODE_DATA_BASE_DIR",
        }
    }

    /// 未隔离时的「当前登录态」基准目录。
    /// CodeBuddy = 配置目录本身；ZCode CLI = 数据基准目录（CLI 会在其下建 `.zcode/`）。
    pub fn live_base(self) -> PathBuf {
        let home = agent_home();
        resolve_live_base(
            self,
            std::env::var("CODEBUDDY_CONFIG_DIR").ok().as_deref(),
            std::env::var("ZCODE_DATA_BASE_DIR").ok().as_deref(),
            &home,
        )
    }

    /// 槽位根目录：`~/.agenthub/cli-accounts/<cli>/<slot-id>`
    pub fn slot_root(self) -> PathBuf {
        store::hub_dir().join("cli-accounts").join(self.as_str())
    }

    pub fn slot_dir(self, slot_id: &str) -> PathBuf {
        self.slot_root().join(slot_id)
    }

    /// 从「当前登录态」复制到新槽位的相对路径（仅文件级复制，永不读内容）。
    /// CodeBuddy 的 OAuth 凭据在配置目录根的 `.credentials.json`；ZCode CLI 在
    /// `<base>/.zcode/v2/credentials.json`，其加解密 secret 文件默认也在同目录。
    fn auth_relpaths(self) -> &'static [&'static str] {
        match self {
            Self::Codebuddy => &[".credentials.json", "settings.json", "user-state.json"],
            Self::Zcodecli => &[
                ".zcode/v2/credentials.json",
                ".zcode/v2/provider_config.json",
                ".zcode/v2/credential-secret",
            ],
        }
    }
}

/// 纯函数版 live_base 解析（便于单测，不读进程环境）
pub fn resolve_live_base(
    kind: CliKind,
    cb_env: Option<&str>,
    zc_env: Option<&str>,
    home: &Path,
) -> PathBuf {
    match kind {
        CliKind::Codebuddy => cb_env
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".codebuddy")),
        CliKind::Zcodecli => zc_env
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.to_path_buf()),
    }
}

/// 当前登录态文件是否在场（用于 UI 的「保存当前登录」按钮提示，不解析内容）
pub fn live_auth_found(kind: CliKind) -> bool {
    let base = kind.live_base();
    kind.auth_relpaths().iter().any(|rel| base.join(rel).is_file())
}

/// 把当前登录态复制到槽位目录（文件级复制，只复制白名单文件，不读取/展示任何内容）。
/// 返回实际复制的文件数量；缺失的文件静默跳过（例如用户尚未登录）。
pub fn copy_login_state(kind: CliKind, slot_id: &str) -> Res<usize> {
    let src_base = kind.live_base();
    let dst_base = kind.slot_dir(slot_id);
    let mut n = 0;
    for rel in kind.auth_relpaths() {
        let src = src_base.join(rel);
        if !src.is_file() {
            continue;
        }
        let dst = dst_base.join(rel);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&src, &dst).map_err(|e| format!("复制 {} 失败：{e}", src.display()))?;
        n += 1;
    }
    // CodeBuddy 的 OAuth 会话也落在 local_storage/*.info；同样只做文件级复制
    if kind == CliKind::Codebuddy {
        let src_dir = src_base.join("local_storage");
        if let Ok(entries) = std::fs::read_dir(&src_dir) {
            let dst_dir = dst_base.join("local_storage");
            std::fs::create_dir_all(&dst_dir).map_err(|e| e.to_string())?;
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file()
                    && p.extension()
                        .map(|e| e.eq_ignore_ascii_case("info"))
                        .unwrap_or(false)
                {
                    std::fs::copy(&p, dst_dir.join(entry.file_name()))
                        .map_err(|e| format!("复制本地会话文件失败：{e}"))?;
                    n += 1;
                }
            }
        }
    }
    Ok(n)
}

#[derive(Debug, Serialize, Clone)]
pub struct CliSlot {
    pub id: String,
    pub cli: String,
    pub label: String,
    pub slot_dir: String,
    pub saved_at: String,
    /// 该槽位是否为当前激活账户
    pub active: bool,
    /// 槽位配置目录是否仍在（被用户手动删除则禁用操作）
    pub dir_ok: bool,
    /// 槽位内是否已有登录态文件
    pub auth_found: bool,
}

#[derive(Debug, Serialize)]
pub struct CliOverview {
    pub cli: String,
    pub display_name: String,
    /// 隔离环境变量名（UI 展示「切换即设置 XXX」）
    pub env_var: String,
    /// 未隔离的当前登录态是否在场（用于「保存当前登录」提示）
    pub live_auth_found: bool,
    /// CLI 启动器是否可用
    pub installed: bool,
    pub launcher: String,
    pub slots: Vec<CliSlot>,
}

#[derive(Debug, Serialize)]
pub struct CliSwitchReport {
    pub ok: bool,
    pub steps: Vec<String>,
    pub error: Option<String>,
}

fn list_slots(conn: &rusqlite::Connection, kind: CliKind) -> Res<Vec<CliSlot>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, label, IFNULL(slot_dir,''), IFNULL(saved_at,''), IFNULL(active,0)
             FROM cli_slots WHERE cli = ?1 ORDER BY saved_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params![kind.as_str()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)? != 0,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        let (id, label, slot_dir, saved_at, active) = r.map_err(|e| e.to_string())?;
        let dir = PathBuf::from(&slot_dir);
        out.push(CliSlot {
            id: id.clone(),
            cli: kind.as_str().to_string(),
            label,
            slot_dir,
            saved_at,
            active,
            dir_ok: dir.is_dir(),
            auth_found: kind
                .auth_relpaths()
                .iter()
                .any(|rel| dir.join(rel).is_file()),
        });
    }
    Ok(out)
}

/// 展示用：启动器探测（CodeBuddy = PATH 上的 codebuddy 命令；
/// ZCode CLI = node + 安装目录内 resources/glm/zcode.cjs）
fn launcher(kind: CliKind) -> Option<String> {
    match kind {
        CliKind::Codebuddy => resolve_launcher("codebuddy").map(|p| p.to_string_lossy().to_string()),
        CliKind::Zcodecli => {
            let script = PathBuf::from(r"D:\Application\zcode\resources\glm\zcode.cjs");
            if !script.is_file() {
                return None;
            }
            resolve_launcher("node")
                .map(|p| format!("{} {}", p.to_string_lossy(), script.display()))
        }
    }
}

pub fn overview(store: &Store, kind: CliKind) -> Res<CliOverview> {
    let slots = store.with(|conn| list_slots(conn, kind))?;
    let launcher = launcher(kind);
    Ok(CliOverview {
        cli: kind.as_str().to_string(),
        display_name: kind.display_name().to_string(),
        env_var: kind.env_var().to_string(),
        live_auth_found: live_auth_found(kind),
        installed: launcher.is_some(),
        launcher: launcher.unwrap_or_default(),
        slots,
    })
}

/// 新增槽位。copy_live=true 时把当前登录态文件级复制到新目录（WorkBuddy「保存当前登录」语义），
/// false 时创建空目录，用户随后点「登录」以该环境变量启动 CLI 完成认证。
pub fn add_slot(store: &Store, kind: CliKind, label: &str, copy_live: bool) -> Res<CliSlot> {
    let label = label.trim();
    if label.is_empty() {
        return Err("账号名称不能为空".into());
    }
    let id = format!("cli-{}-{}", kind.as_str(), fsutil::now_stamp());
    let dir = kind.slot_dir(&id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建账号目录失败：{e}"))?;
    let copied = if copy_live {
        copy_login_state(kind, &id)?
    } else {
        0
    };
    let saved_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    let slot = CliSlot {
        id: id.clone(),
        cli: kind.as_str().to_string(),
        label: label.to_string(),
        slot_dir: dir.to_string_lossy().to_string(),
        saved_at: saved_at.clone(),
        active: false,
        dir_ok: true,
        auth_found: copied > 0,
    };
    store.with(|conn| {
        conn.execute(
            "INSERT INTO cli_slots(id, cli, label, slot_dir, saved_at, active) VALUES (?1,?2,?3,?4,?5,0)",
            rusqlite::params![id, kind.as_str(), label, slot.slot_dir, saved_at],
        )
        .map_err(|e| e.to_string())?;
        store::log_op(
            conn,
            "cli.add_slot",
            &id,
            serde_json::json!({ "cli": kind.as_str(), "label": label, "copied": copied }),
        );
        Ok(())
    })?;
    Ok(slot)
}

/// 切换：把槽位标记为激活（同一 CLI 只有一个激活账号），可选立即以隔离环境变量启动 CLI。
/// 与 WorkBuddy 不同：各账号配置目录天然隔离，无需关闭/备份/覆写共享登录态文件。
pub fn switch_slot(store: &Store, kind: CliKind, slot_id: &str, launch: bool) -> Res<CliSwitchReport> {
    let mut report = CliSwitchReport {
        ok: false,
        steps: Vec::new(),
        error: None,
    };
    let slot = store.with(|conn| {
        conn.query_row(
            "SELECT label, IFNULL(slot_dir,'') FROM cli_slots WHERE id = ?1 AND cli = ?2",
            rusqlite::params![slot_id, kind.as_str()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .map_err(|e| e.to_string())
    })?;
    let dir = PathBuf::from(&slot.1);
    if !dir.is_dir() {
        return Err(format!("槽位目录缺失：{}", dir.display()));
    }
    report.steps.push(format!(
        "进程检测：{} 各账号目录隔离，无需关闭其他实例",
        kind.display_name()
    ));
    store.with(|conn| {
        conn.execute(
            "UPDATE cli_slots SET active = 0 WHERE cli = ?1",
            rusqlite::params![kind.as_str()],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE cli_slots SET active = 1 WHERE id = ?1",
            rusqlite::params![slot_id],
        )
        .map_err(|e| e.to_string())?;
        store::log_op(
            conn,
            "cli.switch",
            slot_id,
            serde_json::json!({ "cli": kind.as_str(), "label": slot.0 }),
        );
        Ok(())
    })?;
    report.steps.push(format!("已切换到「{}」", slot.0));
    report.steps.push(format!("{} = {}", kind.env_var(), dir.display()));

    if launch {
        match launch_process(kind, &dir) {
            Ok(cmd) => report.steps.push(format!("已启动 {}（{cmd}）", kind.display_name())),
            Err(e) => {
                report.error = Some(e);
                return Ok(report);
            }
        }
    } else {
        report.steps.push("点卡片「登录 / 启动」即使用该账号配置目录".into());
    }
    report.ok = true;
    Ok(report)
}

/// 以槽位目录作为隔离环境变量启动 CLI。显式不设 CREATE_NO_WINDOW —— CLI 需要可见终端，
/// 登录流程由用户在弹出的终端里完成（与 WorkBuddy 保存登录态后重启桌面端的交互对齐）。
pub fn launch_process(kind: CliKind, slot_dir: &Path) -> Res<String> {
    let mut cmd = match kind {
        CliKind::Codebuddy => {
            let exe = resolve_launcher("codebuddy")
                .ok_or_else(|| "未找到 codebuddy 命令（请确认 CodeBuddy CLI 已安装并加入 PATH）".to_string())?;
            Command::new(exe)
        }
        CliKind::Zcodecli => {
            let script = PathBuf::from(r"D:\Application\zcode\resources\glm\zcode.cjs");
            if !script.is_file() {
                return Err(format!("未找到 ZCode CLI 入口：{}", script.display()));
            }
            let node = resolve_launcher("node")
                .ok_or_else(|| "未找到 node 命令（请确认 Node.js 已安装并加入 PATH）".to_string())?;
            let mut c = Command::new(node);
            c.arg(&script);
            c
        }
    };
    cmd.env(kind.env_var(), slot_dir)
        .spawn()
        .map_err(|e| format!("启动 {} 失败：{e}", kind.display_name()))?;
    Ok(kind.env_var().to_string())
}

/// 在 PATH 与常见 npm 全局目录中找可执行文件（Windows 需兼容 .cmd/.bat/.exe）
fn resolve_launcher(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        for ext in ["", ".cmd", ".bat", ".exe"] {
            let candidate = dir.join(format!("{name}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let candidate = PathBuf::from(appdata).join("npm").join(format!("{name}.cmd"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn rename_slot(store: &Store, kind: CliKind, slot_id: &str, label: &str) -> Res<()> {
    let label = label.trim();
    if label.is_empty() {
        return Err("账号名称不能为空".into());
    }
    store.with(|conn| {
        conn.execute(
            "UPDATE cli_slots SET label = ?2 WHERE id = ?1 AND cli = ?3",
            rusqlite::params![slot_id, label, kind.as_str()],
        )
        .map_err(|e| e.to_string())?;
        store::log_op(
            conn,
            "cli.rename_slot",
            slot_id,
            serde_json::json!({ "cli": kind.as_str(), "label": label }),
        );
        Ok(())
    })
}

pub fn delete_slot(store: &Store, kind: CliKind, slot_id: &str) -> Res<()> {
    store.with(|conn| {
        conn.execute(
            "DELETE FROM cli_slots WHERE id = ?1 AND cli = ?2",
            rusqlite::params![slot_id, kind.as_str()],
        )
        .map_err(|e| e.to_string())?;
        store::log_op(conn, "cli.delete_slot", slot_id, serde_json::json!({ "cli": kind.as_str() }));
        Ok(())
    })?;
    let _ = std::fs::remove_dir_all(kind.slot_dir(slot_id));
    Ok(())
}

// ─── Tauri commands（多单词参数一律收进 input 结构体） ───

#[derive(Debug, Deserialize)]
pub struct CliKindInput {
    pub cli: String,
}

#[derive(Debug, Deserialize)]
pub struct CliAddInput {
    pub cli: String,
    pub label: String,
    /// true = 复制当前登录态；false = 新建空目录后由用户点「登录」
    #[serde(default)]
    pub copy_live: bool,
}

#[derive(Debug, Deserialize)]
pub struct CliSwitchInput {
    pub cli: String,
    pub slot_id: String,
    /// true = 切换后立即启动 CLI
    #[serde(default)]
    pub launch: bool,
}

#[derive(Debug, Deserialize)]
pub struct CliRenameInput {
    pub cli: String,
    pub slot_id: String,
    pub label: String,
}

#[tauri::command]
pub async fn cli_accounts_overview(state: State<'_, Store>, input: CliKindInput) -> Result<CliOverview, String> {
    overview(&state, CliKind::parse(&input.cli)?)
}

#[tauri::command]
pub async fn cli_account_add(state: State<'_, Store>, input: CliAddInput) -> Result<CliSlot, String> {
    add_slot(&state, CliKind::parse(&input.cli)?, &input.label, input.copy_live)
}

#[tauri::command]
pub async fn cli_account_switch(
    state: State<'_, Store>,
    input: CliSwitchInput,
) -> Result<CliSwitchReport, String> {
    switch_slot(&state, CliKind::parse(&input.cli)?, &input.slot_id, input.launch)
}

#[tauri::command]
pub async fn cli_account_launch(input: CliKindInput) -> Result<(), String> {
    let kind = CliKind::parse(&input.cli)?;
    let path = store::db_path();
    if !path.exists() {
        return Err("尚未初始化账号数据，请先打开账户页".into());
    }
    let conn = rusqlite::Connection::open(&path).map_err(|e| e.to_string())?;
    let active: Option<String> = conn
        .query_row(
            "SELECT slot_dir FROM cli_slots WHERE cli = ?1 AND active = 1 LIMIT 1",
            rusqlite::params![kind.as_str()],
            |row| row.get(0),
        )
        .ok();
    let dir = active
        .map(PathBuf::from)
        .ok_or_else(|| format!("{} 尚无激活账号，请先切换", kind.display_name()))?;
    if !dir.is_dir() {
        return Err(format!("激活账号目录缺失：{}", dir.display()));
    }
    launch_process(kind, &dir)?;
    Ok(())
}

#[tauri::command]
pub async fn cli_account_rename(
    state: State<'_, Store>,
    input: CliRenameInput,
) -> Result<(), String> {
    rename_slot(
        &state,
        CliKind::parse(&input.cli)?,
        &input.slot_id,
        &input.label,
    )
}

#[derive(Debug, Deserialize)]
pub struct CliDeleteInput {
    pub cli: String,
    pub slot_id: String,
}

#[tauri::command]
pub async fn cli_account_delete(
    state: State<'_, Store>,
    input: CliDeleteInput,
) -> Result<(), String> {
    delete_slot(&state, CliKind::parse(&input.cli)?, &input.slot_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_kind_accepts_both_spellings() {
        assert_eq!(CliKind::parse("codebuddy").unwrap(), CliKind::Codebuddy);
        assert_eq!(CliKind::parse("CODEBUDDY-CLI").unwrap(), CliKind::Codebuddy);
        assert_eq!(CliKind::parse("zcodecli").unwrap(), CliKind::Zcodecli);
        assert_eq!(CliKind::parse("zcode-cli").unwrap(), CliKind::Zcodecli);
        assert!(CliKind::parse("claude").is_err());
    }

    #[test]
    fn env_var_matches_official_isolation_contract() {
        assert_eq!(CliKind::Codebuddy.env_var(), "CODEBUDDY_CONFIG_DIR");
        assert_eq!(CliKind::Zcodecli.env_var(), "ZCODE_DATA_BASE_DIR");
    }

    #[test]
    fn live_base_respects_env_override() {
        let home = Path::new(r"C:\Users\tester");
        assert_eq!(
            resolve_live_base(CliKind::Codebuddy, None, None, home),
            Path::new(r"C:\Users\tester\.codebuddy")
        );
        assert_eq!(
            resolve_live_base(
                CliKind::Codebuddy,
                Some(r"D:\cb\account-a"),
                None,
                home
            ),
            Path::new(r"D:\cb\account-a")
        );
        // ZCode CLI 的基准目录是父目录，CLI 自己在其下建 .zcode/
        assert_eq!(
            resolve_live_base(CliKind::Zcodecli, None, None, home),
            home
        );
        assert_eq!(
            resolve_live_base(CliKind::Zcodecli, None, Some(r"D:\zc\a"), home),
            Path::new(r"D:\zc\a")
        );
        // 空白环境变量视为未设置
        assert_eq!(
            resolve_live_base(CliKind::Codebuddy, Some("   "), None, home),
            Path::new(r"C:\Users\tester\.codebuddy")
        );
    }

    #[test]
    fn auth_relpaths_are_credentials_only() {
        assert!(CliKind::Codebuddy.auth_relpaths().contains(&".credentials.json"));
        assert!(CliKind::Zcodecli
            .auth_relpaths()
            .contains(&".zcode/v2/credentials.json"));
        // 安装目录内的内置 provider 配置全局共享，不属于账户隔离范围
        assert!(!CliKind::Zcodecli
            .auth_relpaths()
            .iter()
            .any(|p| p.contains("zcode-builtin")));
    }

    #[test]
    fn slot_dir_is_namespaced_by_cli() {
        let a = CliKind::Codebuddy.slot_dir("cli-codebuddy-1");
        let b = CliKind::Zcodecli.slot_dir("cli-zcodecli-1");
        assert!(a.ends_with(
            Path::new("cli-accounts").join("codebuddy").join("cli-codebuddy-1")
        ));
        assert!(b.ends_with(
            Path::new("cli-accounts").join("zcodecli").join("cli-zcodecli-1")
        ));
    }
}
