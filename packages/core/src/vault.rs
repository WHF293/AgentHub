//! vault —— 会话检索引擎（P0 检索层，借鉴 Orca AI Vault 设计）。
//!
//! 职责：把各插件包会话源（经 `AgentAdapter::session_sources` 钩子分发）解析进
//! 独立 SQLite 全文索引（`~/.agenthub/vault/session-search.sqlite`，FTS5 external
//! content），供跨 agent 会话全文搜索。
//!
//! 隐私红线适配：正文只进本独立索引库（可一键销毁），永不入 agenthub.db、
//! 永不回传任何远端；**默认关闭**（app_settings `vault.enabled`），用户显式开启
//! 或 CLI `--vault-reindex` 才建索引。
//!
//! 工程细节（Orca 验证过的方案）：
//! - 增量扫描三件套：files 表记 byte_offset + mtime + size，jsonl 追加只读增量；
//!   文件变小（重写）→ 整文件重建
//! - per-agent parser_version 渐进重扫：解析口径升级只重扫该 agent（meta 表版本号）
//! - 失败退避：fail_count 计数，mtime 不变不重试
//! - ZCode（SQLite 源）按 session.time_updated 水位增量
//!
//! 已知简化（v1，后续可补）：未做 fork 去重（content_hash 链式摘要）；同 size
//! 原地改写不重扫（jsonl 均为 append-only，风险可忽略）。

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use chrono::TimeZone;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::adapters::{registry, SessionSource};
use crate::fsutil::Res;
use crate::store::{self, Store};

/// 单条消息各桶截断上限（字符）：避免超长正文撑爆索引（工具输出常见几万行）
const MAX_BUCKET_CHARS: usize = 4000;
/// 解析口径版本：升级后自动全量重扫对应 agent（bump 时改这里即可）
const PARSER_VERSION_JSONL: i64 = 4;
const PARSER_VERSION_ZCODE: i64 = 1;

/// 单行是否为系统注入噪音（hook / reminder / 命令包装 / 纯 XML 标签行）
fn is_noise_line(line: &str) -> bool {
    const NOISE_PREFIXES: &[&str] = &[
        "Here are the existing contents of your todo list",
        "The user hasn't heard from you",
        "The TodoWrite tool",
        "The date has changed",
        "The following skills are available",
        "Caveat:",
        "[Request interrupted",
    ];
    // 纯标签行（<user_info>、</system-reminder>、<craft_mode> 等包装结构，不含正文）
    if (line.starts_with('<') && line.ends_with('>')) || line.starts_with("</") {
        return true;
    }
    NOISE_PREFIXES.iter().any(|p| line.starts_with(p))
}

/// 首个非噪音非空行（整段都是噪音时返回 None）
pub fn first_nonnoise_line(s: &str) -> Option<&str> {
    s.lines().map(str::trim).find(|l| !l.is_empty() && !is_noise_line(l))
}

/// 从用户消息正文提取真实发言：优先 `<user_query>` 标签内容（WB 等端把真实 query
/// 放在整段注入块末尾），否则取首个非噪音行；整段无有效内容返回 None
pub fn extract_user_text(s: &str) -> Option<&str> {
    for l in s.lines().map(str::trim) {
        if let Some(rest) = l.strip_prefix("<user_query>") {
            let inner = rest.strip_suffix("</user_query>").unwrap_or(rest).trim();
            if !inner.is_empty() {
                return Some(inner);
            }
        }
    }
    first_nonnoise_line(s)
}

/// 整段是否全是噪音（无任何有效用户内容）
pub fn is_noise_text(s: &str) -> bool {
    extract_user_text(s).is_none()
}

/// 重入互斥（后台巡检 / 手动重建 / 启用首扫并发防重）
static REINDEXING: AtomicBool = AtomicBool::new(false);

/// 索引库路径：独立于 agenthub.db（红线：正文与主库隔离，purge 直接删目录）
pub fn vault_dir() -> PathBuf {
    store::hub_dir().join("vault")
}
pub fn vault_db_path() -> PathBuf {
    vault_dir().join("session-search.sqlite")
}

/// 开关（app_settings `vault.enabled`；默认关）
pub fn is_enabled(store: &Store) -> bool {
    store::setting_get_store(store, "vault.enabled")
        .ok()
        .flatten()
        .map(|v| v == "1")
        .unwrap_or(false)
}

pub fn set_enabled_flag(store: &Store, enabled: bool) -> Res<()> {
    store.with(|conn| {
        store::setting_set(conn, "vault.enabled", if enabled { "1" } else { "0" })
    })
}

/// 打开/初始化索引库（独立连接，WAL；与 agenthub.db 完全隔离）
pub fn open_index() -> Res<rusqlite::Connection> {
    std::fs::create_dir_all(vault_dir()).map_err(|e| e.to_string())?;
    let conn = rusqlite::Connection::open(vault_db_path()).map_err(|e| e.to_string())?;
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(|e| e.to_string())?;
    let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
    conn.execute_batch(SCHEMA).map_err(|e| format!("vault schema 失败: {e}"))?;
    Ok(conn)
}

/// external-content FTS5：正文单份存 messages，索引引用之（省空间）；
/// 同步由触发器维护。tokenizer 保留 _.-/' 字符 → 路径/标识符/版本号可整词搜
const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS sessions(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  agent TEXT NOT NULL,
  session_id TEXT NOT NULL,
  file_path TEXT NOT NULL,
  title TEXT NOT NULL DEFAULT '',
  cwd TEXT,
  updated_at TEXT,
  message_count INTEGER NOT NULL DEFAULT 0,
  UNIQUE(agent, session_id)
);
CREATE TABLE IF NOT EXISTS files(
  path TEXT PRIMARY KEY,
  agent TEXT NOT NULL DEFAULT '',
  byte_offset INTEGER NOT NULL DEFAULT 0,
  mtime_ms REAL NOT NULL DEFAULT 0,
  size_bytes INTEGER,
  session_row_id INTEGER,
  state TEXT NOT NULL DEFAULT 'current',
  fail_count INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS messages(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  session_row_id INTEGER NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  role TEXT NOT NULL,
  ts TEXT,
  user_text TEXT NOT NULL DEFAULT '',
  assistant_text TEXT NOT NULL DEFAULT '',
  tool_text TEXT NOT NULL DEFAULT '',
  identifiers TEXT NOT NULL DEFAULT '',
  text_truncated INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_messages_session ON messages(session_row_id);
CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
  user_text, assistant_text, tool_text, identifiers,
  content='messages', content_rowid='id',
  tokenize="unicode61 tokenchars '_.-/'"
);
CREATE TRIGGER IF NOT EXISTS messages_fts_ai AFTER INSERT ON messages BEGIN
  INSERT INTO messages_fts(rowid, user_text, assistant_text, tool_text, identifiers)
  VALUES (new.id, new.user_text, new.assistant_text, new.tool_text, new.identifiers);
END;
CREATE TRIGGER IF NOT EXISTS messages_fts_ad AFTER DELETE ON messages BEGIN
  INSERT INTO messages_fts(messages_fts, rowid, user_text, assistant_text, tool_text, identifiers)
  VALUES ('delete', old.id, old.user_text, old.assistant_text, old.tool_text, old.identifiers);
END;
CREATE TRIGGER IF NOT EXISTS messages_fts_au AFTER UPDATE ON messages BEGIN
  INSERT INTO messages_fts(messages_fts, rowid, user_text, assistant_text, tool_text, identifiers)
  VALUES ('delete', old.id, old.user_text, old.assistant_text, old.tool_text, old.identifiers);
  INSERT INTO messages_fts(rowid, user_text, assistant_text, tool_text, identifiers)
  VALUES (new.id, new.user_text, new.assistant_text, new.tool_text, new.identifiers);
END;
"#;

fn meta_get(conn: &rusqlite::Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM meta WHERE key = ?1", rusqlite::params![key], |r| {
        r.get::<_, String>(0)
    })
    .ok()
}

fn meta_set(conn: &rusqlite::Connection, key: &str, value: &str) -> Res<()> {
    conn.execute(
        "INSERT INTO meta(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![key, value],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn mtime_ms(p: &Path) -> i64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect::<String>()
    }
}

fn ts_ms_to_local(ms: i64) -> String {
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}

// ─── 消息插入（三类来源共用） ───

struct RawMessage {
    role: String,
    ts: Option<String>,
    user_text: String,
    assistant_text: String,
    tool_text: String,
}

fn insert_messages(
    conn: &rusqlite::Connection,
    session_row_id: i64,
    identifiers: &str,
    msgs: &[RawMessage],
) -> Res<usize> {
    let mut n = 0;
    for m in msgs {
        let user_text = truncate_chars(&m.user_text, MAX_BUCKET_CHARS);
        let assistant_text = truncate_chars(&m.assistant_text, MAX_BUCKET_CHARS);
        let tool_text = truncate_chars(&m.tool_text, MAX_BUCKET_CHARS);
        let truncated =
            (m.user_text.chars().count() > MAX_BUCKET_CHARS) as i64
                + (m.assistant_text.chars().count() > MAX_BUCKET_CHARS) as i64
                + (m.tool_text.chars().count() > MAX_BUCKET_CHARS) as i64;
        conn.execute(
            "INSERT INTO messages(session_row_id, role, ts, user_text, assistant_text, tool_text, identifiers, text_truncated)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                session_row_id,
                m.role,
                m.ts,
                user_text,
                assistant_text,
                tool_text,
                identifiers,
                truncated
            ],
        )
        .map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

fn upsert_session(
    conn: &rusqlite::Connection,
    agent: &str,
    session_id: &str,
    file_path: &str,
    title: &str,
    cwd: Option<&str>,
    updated_at: Option<&str>,
) -> Res<i64> {
    conn.execute(
        "INSERT INTO sessions(agent, session_id, file_path, title, cwd, updated_at, message_count)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)
         ON CONFLICT(agent, session_id) DO UPDATE SET
           file_path = excluded.file_path,
           title = CASE WHEN excluded.title != '' THEN excluded.title ELSE sessions.title END,
           cwd = COALESCE(excluded.cwd, sessions.cwd),
           updated_at = COALESCE(excluded.updated_at, sessions.updated_at)",
        rusqlite::params![agent, session_id, file_path, title, cwd, updated_at],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.query_row(
        "SELECT id FROM sessions WHERE agent = ?1 AND session_id = ?2",
        rusqlite::params![agent, session_id],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())?)
}

/// 清掉某会话已索引的消息（重建/解析口径升级用）
fn clear_session_messages(conn: &rusqlite::Connection, session_row_id: i64) -> Res<()> {
    conn.execute(
        "DELETE FROM messages WHERE session_row_id = ?1",
        rusqlite::params![session_row_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ─── jsonl 解析（Claude Code 风格，覆盖 WB projects 与 ~/.claude/projects） ───

/// 从一行 JSON 提取 (role, ts, user, assistant, tool) 三桶文本与 cwd 提示
struct ParsedLine {
    role: Option<String>,
    ts: Option<String>,
    user: String,
    assistant: String,
    tool: String,
    session_id: Option<String>,
    cwd: Option<String>,
    title_hint: Option<String>,
}

fn content_items_text(v: &serde_json::Value) -> (String, String, String) {
    // (user, assistant, tool)：user 消息的文本段进 user 桶，assistant 进 assistant 桶，
    // 工具调用/结果进 tool 桶（正文红线无关紧要：均在本机索引库内）
    let mut user = String::new();
    let mut assistant = String::new();
    let mut tool = String::new();
    let items: Vec<serde_json::Value> = match v {
        serde_json::Value::Array(a) => a.clone(),
        serde_json::Value::String(s) => vec![serde_json::json!({"type": "text", "text": s})],
        _ => Vec::new(),
    };
    for item in items {
        let t = item.get("type").and_then(|x| x.as_str()).unwrap_or("");
        match t {
            "input_text" => {
                if let Some(s) = item.get("text").and_then(|x| x.as_str()) {
                    if !user.is_empty() {
                        user.push('\n');
                    }
                    user.push_str(s);
                }
            }
            "text" => {
                if let Some(s) = item.get("text").and_then(|x| x.as_str()) {
                    if !assistant.is_empty() {
                        assistant.push('\n');
                    }
                    assistant.push_str(s);
                }
            }
            "tool_use" | "tool_result" => {
                let s = match item.get("content") {
                    Some(serde_json::Value::String(s)) => s.clone(),
                    Some(serde_json::Value::Array(a)) => a
                        .iter()
                        .filter_map(|x| x.get("text").and_then(|t| t.as_str()))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    _ => String::new(),
                };
                let s = if s.is_empty() {
                    serde_json::to_string(&item).unwrap_or_default()
                } else {
                    s
                };
                if !tool.is_empty() {
                    tool.push('\n');
                }
                tool.push_str(&s);
            }
            _ => {}
        }
    }
    (user, assistant, tool)
}

fn parse_jsonl_line(line: &str) -> Option<ParsedLine> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    // 兼容三种行形态：WB {type:"message",role,timestamp,content} / Claude
    // {type:"user"|"assistant",message:{role,content},timestamp,cwd,sessionId} / summary 行
    let typ = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
    if typ == "summary" {
        return Some(ParsedLine {
            role: None,
            ts: None,
            user: String::new(),
            assistant: String::new(),
            tool: String::new(),
            session_id: v.get("leafUuid").and_then(|x| x.as_str()).map(String::from),
            cwd: None,
            title_hint: v.get("summary").and_then(|x| x.as_str()).map(String::from),
        });
    }
    let (role, content, ts, session_id, cwd) = if typ == "message" {
        (
            v.get("role").and_then(|x| x.as_str()).map(String::from),
            v.get("content").cloned().unwrap_or(serde_json::Value::Null),
            v.get("timestamp")
                .and_then(|x| x.as_i64())
                .map(ts_ms_to_local),
            v.get("sessionId").and_then(|x| x.as_str()).map(String::from),
            None,
        )
    } else if typ == "user" || typ == "assistant" {
        let msg = v.get("message").cloned().unwrap_or(serde_json::Value::Null);
        (
            Some(typ.to_string()),
            msg.get("content").cloned().unwrap_or(serde_json::Value::Null),
            v.get("timestamp").and_then(|x| x.as_str()).map(String::from),
            v.get("sessionId").and_then(|x| x.as_str()).map(String::from),
            v.get("cwd").and_then(|x| x.as_str()).map(String::from),
        )
    } else if typ == "session-meta" {
        return Some(ParsedLine {
            role: None,
            ts: None,
            user: String::new(),
            assistant: String::new(),
            tool: String::new(),
            session_id: v.get("sessionId").and_then(|x| x.as_str()).map(String::from),
            cwd: None,
            title_hint: None,
        });
    } else {
        return None;
    };
    let (mut user, mut assistant, tool) = content_items_text(&content);
    // Claude 格式 user/assistant 行的文本段统一是 type:"text"（进 assistant 桶），
    // 按行 role 重新归桶：user 行 → user 桶，assistant 行 → assistant 桶
    if role.as_deref() == Some("user") && user.is_empty() && !assistant.is_empty() {
        user = std::mem::take(&mut assistant);
    } else if role.as_deref() == Some("assistant") && assistant.is_empty() && !user.is_empty() {
        assistant = std::mem::take(&mut user);
    }
    Some(ParsedLine {
        role,
        ts,
        user,
        assistant,
        tool,
        session_id,
        cwd,
        title_hint: None,
    })
}

/// 扫描一个 jsonl 会话文件（增量：byte_offset 起；文件变小 → 整文件重建）
fn scan_jsonl_file(
    conn: &rusqlite::Connection,
    agent: &str,
    path: &Path,
) -> Res<(usize, usize)> {
    // (新增消息数, 重扫标志)
    let full = path.to_string_lossy().to_string();
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let size = meta.len() as i64;
    let mtime = mtime_ms(path) as f64;
    let (old_offset, old_mtime, old_row) = conn
        .query_row(
            "SELECT byte_offset, mtime_ms, session_row_id FROM files WHERE path = ?1 AND agent = ?2",
            rusqlite::params![full, agent],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, f64>(1)?, row.get(2)?)),
        )
        .unwrap_or((0, 0.0, None));
    if old_offset > 0 && old_mtime == mtime {
        return Ok((0, 0)); // mtime 未变：跳过（失败退避的另一半：不反复重试同一份）
    }
    let rebuild = size < old_offset; // 文件被重写/截断：从头重建

    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let start = if rebuild { 0 } else { old_offset };
    file.seek(SeekFrom::Start(start as u64)).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    // 只消费完整行（末尾不完整行留到下次增量）
    let complete = match buf.iter().rposition(|&b| b == b'\n') {
        Some(i) => &buf[..=i],
        None => if rebuild { &buf[..] } else { &[][..] },
    };
    let consumed = start + complete.len() as i64;

    let mut session_id: Option<String> = None;
    let mut title = String::new();
    let mut cwd: Option<String> = None;
    let mut msgs: Vec<RawMessage> = Vec::new();
    let mut last_ts: Option<String> = None;
    for line in String::from_utf8_lossy(complete).lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(p) = parse_jsonl_line(line) {
            if p.session_id.is_some() && session_id.is_none() {
                session_id = p.session_id.clone();
            }
            if p.cwd.is_some() && cwd.is_none() {
                cwd = p.cwd.clone();
            }
            if p.title_hint.is_some() && title.is_empty() {
                title = p.title_hint.unwrap_or_default();
            }
            if let Some(ts) = &p.ts {
                last_ts = Some(ts.clone());
            }
            if p.role.is_some() {
                let role = p.role.clone().unwrap_or_default();
                // 标题兜底：第一条用户消息的真实发言（user_query 标签内容优先）前 80 字
                if title.is_empty() && role == "user" && !p.user.is_empty() {
                    if let Some(l) = extract_user_text(&p.user) {
                        title = truncate_chars(l, 80);
                    }
                }
                let user_text_for_cwd = if role == "user" { &p.user } else { &p.assistant };
                // cwd 兜底：WB 行无 cwd 字段，从 user 消息里的 Workspace Folder 提取
                if cwd.is_none() {
                    if let Some(i) = user_text_for_cwd.find("Workspace Folder: ") {
                        let rest = &user_text_for_cwd[i + "Workspace Folder: ".len()..];
                        if let Some(end) = rest.find('\n') {
                            cwd = Some(rest[..end].trim().to_string());
                        }
                    }
                }
                msgs.push(RawMessage {
                    role,
                    ts: p.ts.clone(),
                    user_text: p.user.clone(),
                    assistant_text: p.assistant.clone(),
                    tool_text: p.tool.clone(),
                });
            }
        }
    }

    let n_messages = msgs.len();
    if n_messages == 0 && consumed == start {
        // 无新增（末尾半行等）：仅推进 mtime，不动 offset
        upsert_file_row(conn, agent, &full, start, mtime, size, old_row)?;
        return Ok((0, 0));
    }

    let sid = session_id.unwrap_or_else(|| {
        path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
    });
    conn.execute_batch("BEGIN").map_err(|e| e.to_string())?;
    let result = (|| -> Res<i64> {
        let row = if rebuild {
            if let Some(r) = old_row {
                clear_session_messages(conn, r)?;
                // 重建：message_count 直接重置为本次行数（下方 UPDATE 用覆盖语义）
                conn.execute(
                    "UPDATE sessions SET
                       title = CASE WHEN ?2 != '' THEN ?2 ELSE title END,
                       cwd = COALESCE(?3, cwd),
                       updated_at = COALESCE(?4, updated_at),
                       message_count = ?5
                     WHERE id = ?1",
                    rusqlite::params![r, title, cwd, last_ts, n_messages],
                )
                .map_err(|e| e.to_string())?;
                r
            } else {
                upsert_session(conn, agent, &sid, &full, &title, cwd.as_deref(), last_ts.as_deref())?
            }
        } else {
            let r = match old_row {
                Some(r) => r,
                None => {
                    upsert_session(conn, agent, &sid, &full, &title, cwd.as_deref(), last_ts.as_deref())?
                }
            };
            conn.execute(
                "UPDATE sessions SET
                   title = CASE WHEN ?2 != '' THEN ?2 ELSE title END,
                   cwd = COALESCE(?3, cwd),
                   updated_at = COALESCE(?4, updated_at),
                   message_count = message_count + ?5
                 WHERE id = ?1",
                rusqlite::params![r, title, cwd, last_ts, n_messages],
            )
            .map_err(|e| e.to_string())?;
            r
        };
        let identifiers = cwd.clone().unwrap_or_default();
        insert_messages(conn, row, &identifiers, &msgs)?;
        Ok(row)
    })();
    match result {
        Ok(row) => {
            upsert_file_row(conn, agent, &full, consumed, mtime, size, Some(row))?;
            conn.execute_batch("COMMIT").map_err(|e| e.to_string())?;
            Ok((n_messages, if rebuild { 1 } else { 0 }))
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            // 失败退避：计一次失败（下轮 mtime 变了还会试；持续失败靠 fail_count 观察）
            let _ = conn.execute(
                "INSERT INTO files(path, agent, byte_offset, mtime_ms, size_bytes, state, fail_count)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'failed', 1)
                 ON CONFLICT(path) DO UPDATE SET fail_count = fail_count + 1, state = 'failed'",
                rusqlite::params![full, agent, old_offset, mtime, size],
            );
            Err(e)
        }
    }
}

fn upsert_file_row(
    conn: &rusqlite::Connection,
    agent: &str,
    path: &str,
    offset: i64,
    mtime: f64,
    size: i64,
    row: Option<i64>,
) -> Res<()> {
    conn.execute(
        "INSERT INTO files(path, agent, byte_offset, mtime_ms, size_bytes, session_row_id, state, fail_count)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'current', 0)
         ON CONFLICT(path) DO UPDATE SET
           agent = excluded.agent,
           byte_offset = excluded.byte_offset,
           mtime_ms = excluded.mtime_ms,
           size_bytes = excluded.size_bytes,
           session_row_id = COALESCE(excluded.session_row_id, files.session_row_id),
           state = 'current',
           fail_count = 0",
        rusqlite::params![path, agent, offset, mtime, size, row],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ─── ZCode SQLite 源（session/message/part，time_updated 水位增量） ───

fn scan_zcode_db(conn: &rusqlite::Connection, agent: &str, db: &Path) -> Res<(usize, usize)> {
    let full = db.to_string_lossy().to_string();
    let src = rusqlite::Connection::open_with_flags(
        db,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| format!("只读打开 {full} 失败: {e}"))?;
    let watermark: i64 = meta_get(conn, &format!("{agent}.watermark"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut stmt = src
        .prepare(
            "SELECT id, title, directory, time_created, time_updated FROM session
             WHERE IFNULL(time_deleted,0) = 0 AND time_updated > ?1
             ORDER BY time_updated ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<(String, String, String, i64, i64)> = stmt
        .query_map(rusqlite::params![watermark], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<std::result::Result<_, _>>()
        .map_err(|e| e.to_string())?;

    let mut messages_added = 0usize;
    let mut new_watermark = watermark;
    for (sid, title, directory, time_created, time_updated) in &rows {
        // 组装该会话的消息（text part 归桶，tool part 进 tool 桶）
        let mut msgs: Vec<RawMessage> = Vec::new();
        let mut mstmt = src
            .prepare(
                "SELECT m.data, p.data FROM message m
                 JOIN part p ON p.message_id = m.id
                 WHERE m.session_id = ?1
                 ORDER BY m.time_created ASC, m.sequence ASC, p.time_created ASC, p.sequence ASC",
            )
            .map_err(|e| e.to_string())?;
        let pairs: Vec<(String, String)> = mstmt
            .query_map(rusqlite::params![sid], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?
            .collect::<std::result::Result<_, _>>()
            .map_err(|e| e.to_string())?;
        drop(mstmt);
        let mut i = 0;
        while i < pairs.len() {
            let (mdata, _pdata) = &pairs[i];
            let role = serde_json::from_str::<serde_json::Value>(mdata)
                .ok()
                .and_then(|m| m.get("role").and_then(|r| r.as_str()).map(String::from))
                .unwrap_or_default();
            let ts = Some(ts_ms_to_local(*time_created));
            let mut user = String::new();
            let mut assistant = String::new();
            let mut tool = String::new();
            // 同一 message 的全部 part 聚成一条索引消息
            while i < pairs.len() {
                let (m2, p2) = &pairs[i];
                let role2 = serde_json::from_str::<serde_json::Value>(m2)
                    .ok()
                    .and_then(|m| m.get("role").and_then(|r| r.as_str()).map(String::from))
                    .unwrap_or_default();
                if role2 != role {
                    break;
                }
                if let Ok(pv) = serde_json::from_str::<serde_json::Value>(p2) {
                    let pt = pv.get("type").and_then(|x| x.as_str()).unwrap_or("");
                    let text = pv.get("text").and_then(|x| x.as_str()).unwrap_or("");
                    if pt == "text" && !text.is_empty() {
                        let bucket = if role2 == "assistant" { &mut assistant } else { &mut user };
                        if !bucket.is_empty() {
                            bucket.push('\n');
                        }
                        bucket.push_str(text);
                    } else if pt.contains("tool") {
                        let s = serde_json::to_string(&pv).unwrap_or_default();
                        if !tool.is_empty() {
                            tool.push('\n');
                        }
                        tool.push_str(&s);
                    }
                }
                i += 1;
            }
            if !user.is_empty() || !assistant.is_empty() || !tool.is_empty() {
                msgs.push(RawMessage { role, ts, user_text: user, assistant_text: assistant, tool_text: tool });
            }
        }

        // 重建该会话消息（水位语义 = 会话内容可能中途变化，简单起见整会话重建）
        conn.execute_batch("BEGIN").map_err(|e| e.to_string())?;
        let r = (|| -> Res<usize> {
            let file_key = format!("{full}#{sid}");
            let row = upsert_session(conn, agent, sid, &file_key, title, Some(directory), Some(&ts_ms_to_local(*time_updated)))?;
            clear_session_messages(conn, row)?;
            let n = insert_messages(conn, row, directory, &msgs)?;
            conn.execute(
                "UPDATE sessions SET message_count = ?2 WHERE id = ?1",
                rusqlite::params![row, n],
            )
            .map_err(|e| e.to_string())?;
            Ok(n)
        })();
        match r {
            Ok(n) => {
                conn.execute_batch("COMMIT").map_err(|e| e.to_string())?;
                messages_added += n;
            }
            Err(e) => {
                let _ = conn.execute_batch("ROLLBACK");
                return Err(format!("ZCode 会话 {sid} 索引失败: {e}"));
            }
        }
        new_watermark = new_watermark.max(*time_updated);
    }
    if new_watermark > watermark {
        meta_set(conn, &format!("{agent}.watermark"), &new_watermark.to_string())?;
    }
    Ok((rows.len(), messages_added))
}

// ─── 重扫调度（parser_version 渐进重扫 + 源分发） ───

/// 清空某 agent 的全部索引行（口径升级重建用）
fn wipe_agent(conn: &rusqlite::Connection, agent: &str) -> Res<()> {
    conn.execute("DELETE FROM sessions WHERE agent = ?1", rusqlite::params![agent])
        .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM files WHERE agent = ?1", rusqlite::params![agent])
        .map_err(|e| e.to_string())?;
    meta_set(conn, &format!("{agent}.watermark"), "0")?;
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct AgentScanReport {
    pub agent: String,
    pub sessions_touched: usize,
    pub messages_indexed: usize,
    pub rescanned: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ReindexReport {
    pub agents: Vec<AgentScanReport>,
    pub sessions_indexed: usize,
    pub messages_indexed: usize,
    pub elapsed_ms: u64,
}

/// 单轮索引（增量）。enabled 与否由调用方判定；CLI 显式调用不受开关约束。
pub fn reindex(store: &Store, app: Option<&AppHandle>) -> Res<ReindexReport> {
    if REINDEXING.swap(true, Ordering::Relaxed) {
        return Ok(ReindexReport {
            agents: vec![],
            sessions_indexed: 0,
            messages_indexed: 0,
            elapsed_ms: 0,
        });
    }
    let result = do_reindex(store, app);
    REINDEXING.store(false, Ordering::Relaxed);
    result
}

/// 后台巡检入口：仅开关开启时执行（GUI 后台线程每 60s 调一次）
pub fn reindex_if_enabled(store: &Store, app: Option<&AppHandle>) -> Res<ReindexReport> {
    if !is_enabled(store) {
        return Ok(ReindexReport {
            agents: vec![],
            sessions_indexed: 0,
            messages_indexed: 0,
            elapsed_ms: 0,
        });
    }
    reindex(store, app)
}

fn do_reindex(store: &Store, app: Option<&AppHandle>) -> Res<ReindexReport> {
    let start = Instant::now();
    let conn = open_index()?;
    let enabled_ids = crate::plugins::active_ids(store)?;
    let mut reports = Vec::new();
    for a in registry() {
        if !enabled_ids.iter().any(|id| id == a.id()) {
            continue;
        }
        let sources = a.session_sources();
        if sources.is_empty() {
            continue;
        }
        let agent = a.id();
        // parser_version 渐进重扫：口径升级 → 清该 agent 全量重建
        let want_version = match sources[0] {
            SessionSource::Jsonl(_) => PARSER_VERSION_JSONL,
            SessionSource::Sqlite(_) => PARSER_VERSION_ZCODE,
        };
        let vkey = format!("{agent}.parser_version");
        let rescanned = meta_get(&conn, &vkey).map(|v| v != want_version.to_string()).unwrap_or(true);
        if rescanned {
            wipe_agent(&conn, agent)?;
            meta_set(&conn, &vkey, &want_version.to_string())?;
        }
        let mut sessions_touched = 0usize;
        let mut messages_indexed = 0usize;
        let mut error: Option<String> = None;
        for src in &sources {
            match src {
                SessionSource::Jsonl(s) => {
                    let mut files = Vec::new();
                    crate::usage::collect_jsonl_files(&s.dir, &mut files);
                    let total = files.len();
                    for (i, f) in files.iter().enumerate() {
                        match scan_jsonl_file(&conn, agent, f) {
                            Ok((msgs, _rescan)) => {
                                messages_indexed += msgs;
                                if msgs > 0 {
                                    sessions_touched += 1;
                                }
                            }
                            Err(e) => {
                                error = Some(format!("{}: {e}", f.display()));
                                break;
                            }
                        }
                        crate::usage::emit_progress(app, &format!("{agent} 会话索引"), i + 1, total);
                    }
                }
                SessionSource::Sqlite(s) => {
                    match scan_zcode_db(&conn, agent, &s.db) {
                        Ok((sess, msgs)) => {
                            sessions_touched += sess;
                            messages_indexed += msgs;
                        }
                        Err(e) => error = Some(e),
                    }
                }
            }
            if error.is_some() {
                break;
            }
        }
        reports.push(AgentScanReport {
            agent: agent.to_string(),
            sessions_touched,
            messages_indexed,
            rescanned,
            error,
        });
    }
    let report = ReindexReport {
        sessions_indexed: reports.iter().map(|r| r.sessions_touched).sum(),
        messages_indexed: reports.iter().map(|r| r.messages_indexed).sum(),
        agents: reports,
        elapsed_ms: start.elapsed().as_millis() as u64,
    };
    Ok(report)
}

// ─── 检索 ───

#[derive(Debug, Serialize)]
pub struct SearchHit {
    pub agent: String,
    pub session_id: String,
    pub title: String,
    pub cwd: Option<String>,
    pub updated_at: Option<String>,
    pub message_count: i64,
    pub file_path: String,
    /// 源是否还在（presence 校验：索引有但源没了 = unverifiable）
    pub presence: String,
    pub snippet: String,
    pub role: String,
    pub ts: Option<String>,
}

/// FTS5 查询串转义：按空白拆词，逐词双引号包裹 AND 连接（用户输入含特殊字符也安全）
fn build_match_query(query: &str) -> String {
    query
        .split_whitespace()
        .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" AND ")
}

/// 含 CJK 字符判定：unicode61 不切分中文（连续汉字成单 token），
/// 含中文的检索词走 LIKE 回退路径（英文/路径/标识符仍走 FTS 索引）
fn has_cjk(s: &str) -> bool {
    s.chars().any(|c| {
        ('\u{4E00}'..='\u{9FFF}').contains(&c)
            || ('\u{3400}'..='\u{4DBF}').contains(&c)
            || ('\u{F900}'..='\u{FAFF}').contains(&c)
    })
}

/// 在文本中定位首个命中词并切 snippet（±60 字窗口，命中词加【】标记）
fn like_snippet(text: &str, terms: &[String]) -> Option<String> {
    let text_lower = text.to_lowercase();
    for t in terms {
        let tl = t.to_lowercase();
        if let Some(byte_pos) = text_lower.find(&tl) {
            let start_char = text_lower[..byte_pos].chars().count();
            let len_chars = tl.chars().count();
            let chars: Vec<char> = text.chars().collect();
            let w_start = start_char.saturating_sub(60);
            let w_end = (start_char + len_chars + 60).min(chars.len());
            let mut out = String::new();
            if w_start > 0 {
                out.push('…');
            }
            for (j, c) in chars[w_start..w_end].iter().enumerate() {
                let idx = w_start + j;
                if idx >= start_char && idx < start_char + len_chars {
                    out.push('【');
                    out.push(*c);
                    out.push('】');
                } else {
                    out.push(*c);
                }
            }
            if w_end < chars.len() {
                out.push('…');
            }
            // 相邻汉字逐字标记会碎成 】【 连珠，折叠为连续高亮
            return Some(out.replace("】【", ""));
        }
    }
    None
}

#[derive(Debug, Deserialize)]
pub struct VaultSearchInput {
    pub query: String,
    pub agent: Option<String>,
    #[serde(default = "default_search_limit")]
    pub limit: usize,
}
fn default_search_limit() -> usize {
    30
}

pub fn search(input: &VaultSearchInput) -> Res<Vec<SearchHit>> {
    let terms: Vec<String> = input
        .query
        .split_whitespace()
        .map(|t| t.to_string())
        .filter(|t| !t.is_empty())
        .collect();
    if terms.is_empty() {
        return Err("检索词为空".into());
    }
    // 含中文检索词 → LIKE 回退（unicode61 不切分 CJK）；纯 ASCII → FTS 索引路径
    if terms.iter().any(|t| has_cjk(t)) {
        search_like(&terms, input)
    } else {
        search_fts(&build_match_query(&input.query), input)
    }
}

/// LIKE 回退路径：三桶文本逐词 AND 命中，snippet 手工切窗
fn search_like(terms: &[String], input: &VaultSearchInput) -> Res<Vec<SearchHit>> {
    let conn = open_index()?;
    let limit = input.limit.clamp(1, 200) as i64;
    let agent_filter = input.agent.clone().unwrap_or_default();
    // 每个词须在三桶之一命中（词间 AND，桶间 OR）
    let mut where_parts = Vec::new();
    let mut params: Vec<String> = Vec::new();
    for t in terms {
        let pat = format!("%{}%", t.to_lowercase());
        where_parts.push(
            "(lower(m.user_text) LIKE ? OR lower(m.assistant_text) LIKE ? OR lower(m.tool_text) LIKE ?)"
                .to_string(),
        );
        params.push(pat.clone());
        params.push(pat.clone());
        params.push(pat);
    }
    let mut sql = format!(
        "SELECT s.agent, s.session_id, s.title, s.cwd, s.updated_at, s.message_count, s.file_path,
                m.role, m.ts, m.user_text, m.assistant_text, m.tool_text
         FROM messages m
         JOIN sessions s ON s.id = m.session_row_id
         WHERE {}",
        where_parts.join(" AND ")
    );
    if !agent_filter.is_empty() {
        sql.push_str(" AND s.agent = ?");
    }
    sql.push_str(" ORDER BY m.id DESC LIMIT ?");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let mut rows = stmt.query(rusqlite::params_from_iter(
        params.iter().map(|s| s.as_str()).chain(
            if agent_filter.is_empty() {
                vec![limit.to_string()]
            } else {
                vec![agent_filter.clone(), limit.to_string()]
            }
            .iter()
            .map(|s| s.as_str()),
        ),
    ))
    .map_err(|e| e.to_string())?;
    let mut hits = Vec::new();
    while let Some(r) = rows.next().map_err(|e| e.to_string())? {
        let user_text: String = r.get(9).map_err(|e| e.to_string())?;
        let assistant_text: String = r.get(10).map_err(|e| e.to_string())?;
        let tool_text: String = r.get(11).map_err(|e| e.to_string())?;
        let snippet = [user_text, assistant_text, tool_text]
            .iter()
            .find_map(|t| like_snippet(t, terms))
            .unwrap_or_default();
        hits.push(assemble_hit(r, snippet).map_err(|e| e.to_string())?);
    }
    Ok(hits)
}

fn assemble_hit(r: &rusqlite::Row<'_>, snippet: String) -> rusqlite::Result<SearchHit> {
    let file_path: String = r.get(6)?;
    // file_path 形如 "<db>#<session>"（SQLite 源）时按 '#' 前段判源存在性
    let source = file_path.split('#').next().unwrap_or(&file_path).to_string();
    let presence = if Path::new(&source).exists() { "present" } else { "missing" };
    Ok(SearchHit {
        agent: r.get(0)?,
        session_id: r.get(1)?,
        title: r.get(2)?,
        cwd: r.get(3)?,
        updated_at: r.get(4)?,
        message_count: r.get(5)?,
        file_path,
        presence: presence.into(),
        snippet: truncate_chars(&snippet, 600),
        role: r.get(7)?,
        ts: r.get(8)?,
    })
}

fn search_fts(match_query: &str, input: &VaultSearchInput) -> Res<Vec<SearchHit>> {
    let conn = open_index()?;
    let limit = input.limit.clamp(1, 200) as i64;
    let agent_filter = input.agent.clone().unwrap_or_default();
    let sql = format!(
        "SELECT s.agent, s.session_id, s.title, s.cwd, s.updated_at, s.message_count, s.file_path,
                m.role, m.ts,
                snippet(messages_fts, 0, '【', '】', '…', 12),
                snippet(messages_fts, 1, '【', '】', '…', 12),
                snippet(messages_fts, 2, '【', '】', '…', 12)
         FROM messages_fts
         JOIN messages m ON m.id = messages_fts.rowid
         JOIN sessions s ON s.id = m.session_row_id
         WHERE messages_fts MATCH ?1 {agent_clause}
         ORDER BY rank
         LIMIT ?2",
        agent_clause = if agent_filter.is_empty() {
            String::new()
        } else {
            " AND s.agent = ?3".to_string()
        }
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let map_row = |r: &rusqlite::Row| -> rusqlite::Result<SearchHit> {
        let s0: String = r.get(9)?;
        let s1: String = r.get(10)?;
        let s2: String = r.get(11)?;
        let snippet = if s0.contains('【') {
            s0
        } else if s1.contains('【') {
            s1
        } else if s2.contains('【') {
            s2
        } else {
            s1
        };
        assemble_hit(r, snippet)
    };
    let mut hits = Vec::new();
    if agent_filter.is_empty() {
        let rows = stmt
            .query_map(rusqlite::params![match_query, limit], map_row)
            .map_err(|e| e.to_string())?;
        for r in rows {
            hits.push(r.map_err(|e| e.to_string())?);
        }
    } else {
        let rows = stmt
            .query_map(rusqlite::params![match_query, limit, agent_filter], map_row)
            .map_err(|e| e.to_string())?;
        for r in rows {
            hits.push(r.map_err(|e| e.to_string())?);
        }
    }
    Ok(hits)
}

// ─── 状态 / 清库 ───

#[derive(Debug, Serialize)]
pub struct VaultAgentStat {
    pub agent: String,
    pub sessions: i64,
    pub messages: i64,
}

#[derive(Debug, Serialize)]
pub struct VaultStatus {
    pub enabled: bool,
    pub agents: Vec<VaultAgentStat>,
    pub total_sessions: i64,
    pub total_messages: i64,
    pub db_bytes: u64,
    pub db_path: String,
}

pub fn status(store: &Store) -> Res<VaultStatus> {
    let conn = open_index()?;
    let mut agents = Vec::new();
    let rows: Vec<(String, i64, i64)> = {
        let mut stmt = conn
            .prepare(
                "SELECT s.agent,
                        (SELECT COUNT(*) FROM sessions WHERE agent = s.agent),
                        (SELECT COUNT(*) FROM messages m JOIN sessions s2 ON s2.id = m.session_row_id WHERE s2.agent = s.agent)
                 FROM (SELECT DISTINCT agent FROM sessions) s",
            )
            .map_err(|e| e.to_string())?;
        let v = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))
            .map_err(|e| e.to_string())?
            .collect::<std::result::Result<_, _>>()
            .map_err(|e| e.to_string())?;
        v
    };
    for (agent, sessions, messages) in rows {
        agents.push(VaultAgentStat { agent, sessions, messages });
    }
    let total_sessions = agents.iter().map(|a| a.sessions).sum();
    let total_messages = agents.iter().map(|a| a.messages).sum();
    let db_bytes = std::fs::metadata(vault_db_path())
        .map(|m| m.len())
        .unwrap_or(0);
    Ok(VaultStatus {
        enabled: is_enabled(store),
        agents,
        total_sessions,
        total_messages,
        db_bytes,
        db_path: vault_db_path().to_string_lossy().to_string(),
    })
}

/// 一键销毁：删索引库 + 关开关（源文件零改动，重建索引即可恢复）
pub fn purge(store: &Store) -> Res<String> {
    set_enabled_flag(store, false)?;
    let dir = vault_dir();
    let n = if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        1
    } else {
        0
    };
    Ok(format!(
        "vault 索引已销毁（{n} 目录已删除，源会话文件未动；重新开启检索会自动重建）"
    ))
}

// ─── IPC 命令（约定：多单词参数收进单个 input 结构体） ───

#[tauri::command]
pub async fn vault_status(state: State<'_, Store>) -> Result<VaultStatus, String> {
    status(&state)
}

#[tauri::command]
pub async fn vault_set_enabled(state: State<'_, Store>, enabled: bool) -> Result<VaultStatus, String> {
    set_enabled_flag(&state, enabled)?;
    // 开启时立即后台首扫（不阻塞 UI；进度经 vault-progress 事件推送）
    if enabled {
        let store2 = store::Store::open().ok();
        std::thread::spawn(move || {
            if let Some(s) = store2 {
                let _ = reindex(&s, None);
            }
        });
    }
    status(&state)
}

#[tauri::command]
pub async fn vault_search(input: VaultSearchInput) -> Result<Vec<SearchHit>, String> {
    search(&input)
}

#[tauri::command]
pub async fn vault_reindex(state: State<'_, Store>) -> Result<ReindexReport, String> {
    // 同步执行：前端手动「重建索引」按钮期待完整报告（规模 ≤ 数万条消息，秒级）
    reindex(&state, None)
}

#[tauri::command]
pub async fn vault_purge(state: State<'_, Store>) -> Result<String, String> {
    purge(&state)
}
