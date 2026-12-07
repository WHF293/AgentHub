//! handoff —— 跨 agent 会话交接（v0.9 P2）
//!
//! 从 vault 检索索引读取源会话，生成「会话摘要 + 任务状态 + 接续指引」文档：
//! - 有项目 cwd → 写入 `<cwd>/.ai/handoff/<时间戳>-<agent>-<sid>.md`（跨 agent 共享记忆层）
//! - 无 cwd / 目录不存在 → 兜底 `~/.agenthub/exports/handoff/`
//! 目标 agent 读文档即可接续；全程只读 vault 索引与源 transcript 路径，不改动任何源文件。
//! 本模块不做"复制会话文件"（那是 --wb-copy-test 的 WB 账号间复制）——交接靠摘要 + 指引，
//! 细节由目标 agent 按需回读源 transcript，避免把正文搬来搬去。

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::fsutil::{self, Res};
use crate::store::Store;
use crate::vault::open_index;

/// 各端已知的同端恢复命令（best effort；未知端返回 None → 文档指引从源 transcript 定位）
fn resume_hint(agent: &str, session_id: &str) -> Option<String> {
    match agent {
        // Claude Code 官方恢复入口（需在会话所属项目目录下执行）
        "claude" => Some(format!("claude --resume {session_id}")),
        // Codex 官方恢复入口
        "codex" => Some(format!("codex resume {session_id}")),
        _ => None,
    }
}

fn truncate_chars(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n).collect::<String>() + "…"
    }
}

#[cfg(test)]
fn first_line(s: &str) -> &str {
    s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("")
}

// ─── 数据结构 ───

#[derive(Debug, Serialize)]
pub struct HandoffReport {
    pub doc_path: String,
    pub agent: String,
    pub session_id: String,
    pub title: String,
    pub cwd: Option<String>,
    pub message_count: i64,
    pub resume_hint: Option<String>,
    /// 文档落点：project（<cwd>/.ai/handoff/）或 exports（~/.agenthub/exports/handoff/）
    pub written_to: String,
}

#[derive(Debug, Deserialize)]
pub struct HandoffInput {
    pub session_id: String,
    /// 源会话所在 agent（同 session_id 多端撞号时用于精确匹配；缺省取最近更新的）
    #[serde(default)]
    pub agent: Option<String>,
    /// 目标接续 agent 名（仅写进文档标题/指引，不参与查找）
    #[serde(default)]
    pub to: Option<String>,
}

// ─── 主流程 ───

pub fn handoff(_store: &Store, input: &HandoffInput) -> Res<HandoffReport> {
    let conn = open_index()?;
    // 1. 定位会话（session_id 精确匹配；agent 可选收窄；撞号取最近更新）
    let mut stmt = conn
        .prepare(
            "SELECT id, agent, session_id, file_path, title, cwd, updated_at, message_count
             FROM sessions WHERE session_id = ?1
             ORDER BY updated_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<(i64, String, String, String, String, Option<String>, Option<String>, i64)> = stmt
        .query_map(rusqlite::params![input.session_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, i64>(7)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<std::result::Result<_, _>>()
        .map_err(|e| e.to_string())?;
    // 同 session_id 多端撞号时按 --agent 收窄；缺省取最近更新的一行
    let picked = rows
        .into_iter()
        .filter(|(_, agent, ..)| input.agent.as_deref().is_none_or(|want| want == agent))
        .next();
    let (row_id, agent, sid, file_path, title, cwd, _updated_at, message_count) =
        picked.ok_or_else(|| format!("索引中未找到会话 {}", input.session_id))?;

    // 2. 读消息（vault 索引；正文可能截断过，够摘要用）
    let mut mstmt = conn
        .prepare("SELECT role, ts, user_text, assistant_text FROM messages WHERE session_row_id = ?1 ORDER BY id ASC")
        .map_err(|e| e.to_string())?;
    let msgs: Vec<(String, Option<String>, String, String)> = mstmt
        .query_map(rusqlite::params![row_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<std::result::Result<_, _>>()
        .map_err(|e| e.to_string())?;
    if msgs.is_empty() {
        return Err("索引里没有该会话的消息，请先执行 --vault-reindex".into());
    }

    // 3. 确定性摘要（无 LLM 介入，纯结构化提取；注入块噪音不进任务脉络，user_query 标签内容优先）
    use crate::vault::extract_user_text;
    let raw_requests: Vec<String> = msgs
        .iter()
        .filter(|(role, _, user, _)| role == "user" && !user.trim().is_empty())
        .filter_map(|(_, _, user, _)| extract_user_text(user))
        .map(|l| truncate_chars(l, 120))
        .collect();
    let total_user = raw_requests.len();
    let last_assistant = msgs
        .iter()
        .rev()
        .find(|(role, _, _, a)| role == "assistant" && !a.trim().is_empty())
        .map(|(_, _, _, a)| truncate_chars(a.trim(), 600))
        .unwrap_or_default();
    let last_user = msgs
        .iter()
        .rev()
        .filter(|(role, _, u, _)| role == "user" && !u.trim().is_empty())
        .find_map(|(_, _, u, _)| extract_user_text(u).map(|l| truncate_chars(l, 200)))
        .unwrap_or_default();
    let ts_min = msgs.iter().filter_map(|(_, ts, _, _)| ts.as_deref()).min();
    let ts_max = msgs.iter().filter_map(|(_, ts, _, _)| ts.as_deref()).max();
    let hint = resume_hint(&agent, &sid);
    let ts_range = match (ts_min, ts_max) {
        (Some(a), Some(b)) if a != b => format!("{a} ~ {b}"),
        (Some(a), _) => a.to_string(),
        _ => "未知".into(),
    };

    // 4. 落点：项目 .ai/handoff/ 优先（跨 agent 共享层），无 cwd 兜底 exports
    let now = chrono::Local::now();
    let stamp = now.format("%Y%m%d-%H%M%S");
    let sid_short: String = sid.chars().take(8).collect();
    let file_name = format!("{stamp}-{agent}-{sid_short}.md");
    let (doc_path, written_to) = match &cwd {
        Some(c) if Path::new(c).is_dir() => {
            let p = Path::new(c).join(".ai").join("handoff");
            (p.join(&file_name), "project")
        }
        _ => {
            let p = crate::store::hub_dir().join("exports").join("handoff");
            (p.join(&file_name), "exports")
        }
    };
    if let Some(parent) = doc_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    // 5. 组装文档
    let mut req_md = String::new();
    for (i, r) in raw_requests.iter().take(30).enumerate() {
        req_md.push_str(&format!("{}. {r}\n", i + 1));
    }
    if total_user > 30 {
        req_md.push_str(&format!("（另有 {} 条用户消息未列出，详见源 transcript）\n", total_user - 30));
    }
    let to_label = input.to.clone().unwrap_or_else(|| "（未指定，任意 agent 可接续）".into());
    let resume_md = hint
        .clone()
        .unwrap_or_else(|| "该端无已知 CLI 恢复命令；接续时从源 transcript 文件定位上下文".into());
    let doc = format!(
        r#"# 会话交接 · {title}

> 由 AgentHub handoff 生成于 {now_str}；源会话文件未被改动。
> 目标接续 agent：{to_label}

## 会话信息

- **源 agent**：{agent}
- **session id**：`{sid}`
- **源 transcript**：`{file_path}`（只读，完整上下文回看用）
- **项目**：{cwd_line}
- **消息数**：{message_count}（{ts_range}）
- **同端恢复**：`{resume_md}`

## 任务脉络（按用户请求顺序）

{req_md}
## 最近进展（最后一条助手回复摘录）

{last_assistant}

## 交接备注

- 最后一条用户消息（当前关注点）：{last_user}
- 本文档只是索引与摘要；细节请**只读**回看源 transcript，不要把它整段复制进记忆。

## 接续指引（给目标 agent）

1. 通读「任务脉络」与「最近进展」，判断任务进行到哪一步；
2. 需要完整上下文时，只读打开源 transcript：`{file_path}`；
3. 在你自己的会话里继续未完成的事项；产出按你所在 agent 的记忆规范沉淀
   （本项目沉淀进 `.ai/memory/`，格式 `- [YYYY-MM-DD HH:MM @<agent>] ...`）。
"#,
        title = if title.is_empty() { &sid } else { &title },
        now_str = now.format("%Y-%m-%d %H:%M"),
        cwd_line = cwd.clone().unwrap_or_else(|| "（未记录）".into()),
    );

    // 6. 原子写
    fsutil::atomic_write(&doc_path, doc.as_bytes())?;

    Ok(HandoffReport {
        doc_path: doc_path.to_string_lossy().to_string(),
        agent,
        session_id: sid,
        title,
        cwd,
        message_count,
        resume_hint: hint,
        written_to: written_to.into(),
    })
}

// ─── Tauri command ───

use tauri::State;

#[tauri::command]
pub async fn vault_handoff(state: State<'_, Store>, input: HandoffInput) -> Result<HandoffReport, String> {
    handoff(&state, &input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_hint_known_agents() {
        assert_eq!(resume_hint("claude", "abc").as_deref(), Some("claude --resume abc"));
        assert_eq!(resume_hint("codex", "abc").as_deref(), Some("codex resume abc"));
        assert!(resume_hint("workbuddy", "abc").is_none());
        assert!(resume_hint("zcode", "abc").is_none());
    }

    #[test]
    fn truncate_and_first_line() {
        let long = "一".repeat(200);
        assert_eq!(truncate_chars(&long, 10).chars().count(), 11); // 10 + '…'
        assert_eq!(first_line("\n  hello\nworld"), "hello");
        assert_eq!(first_line("   "), "");
    }
}
