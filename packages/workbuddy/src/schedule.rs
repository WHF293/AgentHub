//! schedule —— WB 每日定时领取积分（Windows 任务计划程序）。
//!
//! 原理：由 Windows 任务计划程序在每日固定时间直接执行 `agenthub.exe --checkin`
//!（main.rs 无头分支，复用 checkin.rs auto_checkin_all 全账号领取），AgentHub
//! 是否运行无关。任务注册 / 移除走 `schtasks /Create|/Delete|/Query /TN`，触发
//! 时间存 app_settings key `wb.checkin.schedule_time`（默认 09:00）。
//!
//! 任务参数（XML 定版）：
//! - StartWhenAvailable=true  错过（关机/睡眠）补跑
//! - AllowStartIfOnBatteries=true  电池供电也执行
//! - WakeToRun=false  不主动唤醒机器
//! - LogonType=InteractiveToken  当前用户交互令牌，不存明文密码
//! - Action = 当前 exe + `--checkin`，WorkingDirectory 取 exe 父目录

use std::os::windows::process::CommandExt;
use std::process::Command;

use agenthub_core::fsutil::{self, Res};
use agenthub_core::store::{self, Store};
use serde::Serialize;

/// 任务名（计划任务程序中可见）
pub const TASK_NAME: &str = "AgentHubWorkBuddyCheckin";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DEFAULT_TIME: &str = "09:00";
const SCHEDULE_TIME_KEY: &str = "wb.checkin.schedule_time";

// ─── 触发时间存取 ───

/// 已配置的每日触发时间（HH:MM；未配置返回默认 09:00）
pub fn scheduled_time(store: &Store) -> String {
    store
        .with(|conn| store::setting_get(conn, SCHEDULE_TIME_KEY))
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_TIME.to_string())
}

/// 校验 HH:MM（00:00-23:59）；返回 (hour, minute)
fn parse_hhmm(time: &str) -> Result<(u32, u32), String> {
    let parts: Vec<&str> = time.split(':').collect();
    if parts.len() != 2 {
        return Err(format!("时间格式应为 HH:MM，收到「{time}」"));
    }
    let h: u32 = parts[0]
        .parse()
        .map_err(|_| format!("小时不是数字：「{}」", parts[0]))?;
    let m: u32 = parts[1]
        .parse()
        .map_err(|_| format!("分钟不是数字：「{}」", parts[1]))?;
    if h > 23 || m > 59 {
        return Err(format!("时间超出范围（00:00-23:59）：「{time}」"));
    }
    Ok((h, m))
}

// ─── XML 组装 ───

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// 组装任务 XML（schtasks /XML 只认 UTF-16，落盘时须转码，见下）
fn build_task_xml(time: &str, exe: &std::path::Path) -> Result<String, String> {
    let (h, m) = parse_hhmm(time)?;
    // StartBoundary 用今天日期 + 目标时间（本地时区；Daily 触发从今天起每天执行）
    let today = chrono::Local::now().format("%Y-%m-%d");
    let start_boundary = format!("{today}T{h:02}:{m:02}:00");
    let work_dir = exe
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let exe = exe.to_string_lossy();

    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers>
    <CalendarTrigger>
      <StartBoundary>{start_boundary}</StartBoundary>
      <Enabled>true</Enabled>
      <ScheduleByDay>
        <DaysInterval>1</DaysInterval>
      </ScheduleByDay>
    </CalendarTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <WakeToRun>false</WakeToRun>
    <Enabled>true</Enabled>
    <ExecutionTimeLimit>PT1H</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>--checkin</Arguments>
      <WorkingDirectory>{work_dir}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#,
        start_boundary = xml_escape(&start_boundary),
        exe = xml_escape(&exe),
        work_dir = xml_escape(&work_dir),
    ))
}

// ─── schtasks 封装 ───

/// 调 schtasks（CREATE_NO_WINDOW）；失败返回 stderr 文本
fn schtasks(args: &[&str]) -> Result<String, String> {
    let out = Command::new("schtasks")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("启动 schtasks 失败: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if !out.status.success() {
        return Err(if stderr.is_empty() { stdout } else { stderr });
    }
    Ok(stdout)
}

/// 任务不存在（Query/Delete 的 stderr 本地化文案兼容）
fn task_absent(stderr: &str) -> bool {
    stderr.contains("does not exist")
        || stderr.contains("系统找不到指定的文件")
        || stderr.contains("The system cannot find the file")
}

// ─── 注册 / 移除 / 状态 ───

/// 注册（enabled=true：先删同名旧任务保证改时间生效，再写 XML 注册）或移除任务。
/// 返回步骤日志（前端 toast / 流程条展示）。
pub fn schedule_set(store: &Store, enabled: bool, time: &str) -> Res<Vec<String>> {
    let mut steps: Vec<String> = Vec::new();
    // 时间校验并落库（关掉也存，方便下次开启沿用）
    parse_hhmm(time)?;
    let _ = store.with(|conn| store::setting_set(conn, SCHEDULE_TIME_KEY, time));
    steps.push(format!("触发时间 {time} 已保存"));

    if !enabled {
        match schtasks(&["/Delete", "/F", "/TN", TASK_NAME]) {
            Ok(_) => steps.push(format!("计划任务 {TASK_NAME} 已移除")),
            Err(e) if task_absent(&e) => steps.push("计划任务不存在，无需移除".into()),
            Err(e) => return Err(format!("移除计划任务失败: {e}")),
        }
        return Ok(steps);
    }

    // enabled=true：先删同名旧任务（改时间/改 exe 路径后必须重建才生效）
    match schtasks(&["/Delete", "/F", "/TN", TASK_NAME]) {
        Ok(_) => steps.push("已移除同名旧任务".into()),
        Err(e) if task_absent(&e) => {}
        Err(e) => return Err(format!("清理旧任务失败: {e}")),
    }

    let exe = std::env::current_exe().map_err(|e| format!("定位当前 exe 失败: {e}"))?;
    let xml = build_task_xml(time, &exe)?;
    // schtasks /XML 实证只接受 UTF-16（UTF-8 直接报错）：BOM + UTF-16 LE
    let mut bytes: Vec<u8> = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    let tmp = std::env::temp_dir().join(format!("agenthub-checkin-{}.xml", std::process::id()));
    fsutil::atomic_write(&tmp, &bytes).map_err(|e| format!("写任务 XML 失败: {e}"))?;
    steps.push(format!("动作 = {} --checkin", exe.display()));

    if let Err(e) = schtasks(&[
        "/Create",
        "/F",
        "/TN",
        TASK_NAME,
        "/XML",
        &tmp.to_string_lossy(),
    ]) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("注册计划任务失败: {e}"));
    }
    let _ = std::fs::remove_file(&tmp);
    steps.push(format!("计划任务 {TASK_NAME} 已注册（每日 {time}，错过补跑）"));
    Ok(steps)
}

#[derive(Debug, Serialize)]
pub struct WbCheckinScheduleStatus {
    /// 计划任务是否已注册
    pub exists: bool,
    /// 已配置的每日触发时间（HH:MM）
    pub time: String,
}

/// 查询任务在场状态 + 已配置时间
pub fn schedule_status(store: &Store) -> Res<WbCheckinScheduleStatus> {
    let time = scheduled_time(store);
    let exists = match schtasks(&["/Query", "/TN", TASK_NAME]) {
        Ok(_) => true,
        Err(e) if task_absent(&e) => false,
        Err(e) => return Err(format!("查询计划任务失败: {e}")),
    };
    Ok(WbCheckinScheduleStatus { exists, time })
}

// ─── Tauri 命令（硬性约定：async + Result；schtasks 为子进程阻塞，走 spawn_blocking） ───

#[derive(Debug, serde::Deserialize)]
pub struct WbCheckinScheduleInput {
    pub enabled: bool,
    /// 每日触发时间 HH:MM
    pub time: String,
}

#[tauri::command]
pub async fn wb_checkin_schedule_set(input: WbCheckinScheduleInput) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let store = Store::open().map_err(|e| format!("打开本地库失败: {e}"))?;
        schedule_set(&store, input.enabled, &input.time)
    })
    .await
    .map_err(|e| format!("任务调度失败: {e}"))?
}

#[tauri::command]
pub async fn wb_checkin_schedule_status() -> Result<WbCheckinScheduleStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let store = Store::open().map_err(|e| format!("打开本地库失败: {e}"))?;
        schedule_status(&store)
    })
    .await
    .map_err(|e| format!("任务调度失败: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hhmm_ok() {
        assert_eq!(parse_hhmm("09:00").unwrap(), (9, 0));
        assert_eq!(parse_hhmm("23:59").unwrap(), (23, 59));
        assert_eq!(parse_hhmm("00:00").unwrap(), (0, 0));
    }

    #[test]
    fn parse_hhmm_rejects_bad_input() {
        assert!(parse_hhmm("").is_err());
        assert!(parse_hhmm("9").is_err());
        assert!(parse_hhmm("24:00").is_err());
        assert!(parse_hhmm("09:60").is_err());
        assert!(parse_hhmm("ab:cd").is_err());
    }

    #[test]
    fn build_xml_contains_required_flags() {
        let exe = std::path::PathBuf::from(r"C:\Program Files\AgentHub\agenthub.exe");
        let xml = build_task_xml("08:30", &exe).unwrap();
        // schtasks /XML 只认 UTF-16：声明必须写 UTF-16，落盘前转码（schedule_set）
        assert!(xml.contains("encoding=\"UTF-16\""));
        assert!(xml.contains("<StartWhenAvailable>true</StartWhenAvailable>"));
        // XML schema 用 DisallowStartIfOnBatteries 表达：false = 电池供电也允许启动
        assert!(xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        assert!(xml.contains("<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>"));
        assert!(xml.contains("<WakeToRun>false</WakeToRun>"));
        assert!(xml.contains("<LogonType>InteractiveToken</LogonType>"));
        assert!(xml.contains("<DaysInterval>1</DaysInterval>"));
        assert!(xml.contains("T08:30:00"));
        assert!(xml.contains("--checkin"));
        assert!(xml.contains(r"C:\Program Files\AgentHub\agenthub.exe"));
        assert!(xml.contains(r"<WorkingDirectory>C:\Program Files\AgentHub</WorkingDirectory>"));
    }

    #[test]
    fn build_xml_rejects_bad_time() {
        let exe = std::path::PathBuf::from("agenthub.exe");
        assert!(build_task_xml("99:99", &exe).is_err());
    }

    #[test]
    fn xml_escape_handles_metachars() {
        assert_eq!(xml_escape("a&b<c>\"d"), "a&amp;b&lt;c&gt;&quot;d");
    }
}
