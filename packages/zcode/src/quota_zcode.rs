//! quota_zcode —— ZCode Coding Plan 官方额度（原 core/quota.rs ZCode 段平移）。
//!
//! 读 `~/.zcode/v2/config.json` 中 bigmodel coding-plan provider 的明文 apiKey
//! （与 cc-switch 同源；Key 只存 ZCode 目标文件，不入库），调官方
//! `GET https://open.bigmodel.cn/api/monitor/usage/quota/limit` 拿 5 小时/周窗口
//! 剩余百分比（unit=3 → 5h，unit=6 → 周；响应实测 2026-11-01）。

use serde::Serialize;

use chrono::{Local, TimeZone};

use agenthub_core::fsutil::{self, Res};
use agenthub_core::store::Store;

use crate::adapter as zcode;

#[derive(Debug, Serialize, Clone, Default)]
pub struct QuotaWindow {
    /// 已用百分比 0-100
    pub used_pct: i64,
    pub used: i64,
    pub total: i64,
    pub remaining: i64,
    /// 窗口重置时间（本地化文本；5h 窗口可能缺失）
    pub reset_at: String,
}

#[derive(Debug, Serialize)]
pub struct ZcodeQuota {
    pub plan_level: String,
    /// 额度 Key 取自 config.json 的哪个 provider —— 账号标识（只回传 provider id，Key 永不外泄）
    pub account: String,
    pub h5: QuotaWindow,
    pub week: QuotaWindow,
}

/// 从 ZCode v2/config.json 解析 coding-plan 明文 Key（不落库、不展示）。
/// 返回 (apiKey, provider id)；provider id 作为额度账号标识回传前端。
pub(crate) fn coding_plan_entry(v: &serde_json::Value) -> Option<(String, String)> {
    let providers = v.get("provider")?.as_object()?;
    // 优先官方 coding-plan 条目；兜底任意 baseURL 指向 bigmodel 且带非空 apiKey 的 provider
    let mut fallback: Option<(String, String)> = None;
    for (id, p) in providers {
        let opts = p.get("options").and_then(|o| o.as_object());
        let Some(opts) = opts else { continue };
        let key = opts
            .get("apiKey")
            .and_then(|k| k.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let Some(key) = key else { continue };
        if id.contains("bigmodel-coding-plan") {
            return Some((key, id.clone()));
        }
        let base = opts
            .get("baseURL")
            .or_else(|| opts.get("baseUrl"))
            .and_then(|b| b.as_str())
            .unwrap_or("");
        if base.contains("bigmodel.cn") && fallback.is_none() {
            fallback = Some((key, id.clone()));
        }
    }
    fallback
}

fn resolve_coding_plan_key() -> Option<(String, String)> {
    let bytes = fsutil::read_opt(&zcode::v2_config())?;
    let v: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    coding_plan_entry(&v)
}

/// 当前 ZCode 配置里的额度账号标识（provider id）；只回传 id，不回传 apiKey
pub(crate) fn coding_plan_account() -> Option<String> {
    resolve_coding_plan_key().map(|(_, account)| account)
}

fn parse_window(l: &serde_json::Value) -> QuotaWindow {
    let get_i = |k: &str| l.get(k).and_then(|x| x.as_i64()).unwrap_or(0);
    let reset_ms = l.get("nextResetTime").and_then(|x| x.as_i64()).unwrap_or(0);
    QuotaWindow {
        used_pct: get_i("percentage"),
        used: get_i("currentValue"),
        total: get_i("usage"),
        remaining: get_i("remaining"),
        reset_at: if reset_ms > 0 {
            Local
                .timestamp_millis_opt(reset_ms)
                .single()
                .map(|t| t.format("%m-%d %H:%M").to_string())
                .unwrap_or_default()
        } else {
            String::new()
        },
    }
}

/// 阻塞网络请求（调用方须放在 spawn_blocking）
fn fetch_zcode_quota() -> Res<ZcodeQuota> {
    let (key, account) = resolve_coding_plan_key()
        .ok_or("未在 ZCode v2/config.json 找到 Coding Plan apiKey（请确认 ZCode 已登录套餐）")?;
    let url = "https://open.bigmodel.cn/api/monitor/usage/quota/limit";
    let resp = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        // 固定国内域名直连即达；禁用代理避免继承会话级 proxy 环境变量导致发送失败
        .no_proxy()
        .build()
        .map_err(|e| e.to_string())?
        .get(url)
        .bearer_auth(&key)
        .header("Accept", "application/json")
        .send()
        .map_err(|e| format!("请求官方额度接口失败: {}", fsutil::net_err(e)))?;
    let status = resp.status();
    let text = resp.text().map_err(|e| format!("读取响应失败: {e}"))?;
    if !status.is_success() {
        // 带上接口错误体便于定位 401/403/限流；不含 apiKey
        return Err(format!(
            "官方额度接口返回 {} {}",
            status,
            text.chars().take(160).collect::<String>()
        ));
    }
    let body: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("解析响应失败: {e}"))?;
    if body.get("code").and_then(|c| c.as_i64()) != Some(200) {
        return Err(format!(
            "官方额度接口错误: {}",
            body.get("msg").and_then(|m| m.as_str()).unwrap_or("未知")
        ));
    }
    let data = body.get("data").ok_or("响应缺少 data")?;
    let limits = data
        .get("limits")
        .and_then(|l| l.as_array())
        .ok_or("响应缺少 limits")?;
    // unit=3 → 5h 窗口；unit=6 → 周窗口（nextResetTime 兜底：最早重置=5h）
    let mut h5: Option<QuotaWindow> = None;
    let mut week: Option<QuotaWindow> = None;
    for l in limits {
        let unit = l.get("unit").and_then(|x| x.as_i64());
        let w = parse_window(l);
        match unit {
            Some(3) if h5.is_none() => h5 = Some(w),
            Some(6) if week.is_none() => week = Some(w),
            _ => {}
        }
    }
    if h5.is_none() || week.is_none() {
        // 兜底：按 reset 时间排序（缺失排最后），最早的当 5h
        let mut sorted: Vec<&serde_json::Value> = limits.iter().collect();
        sorted.sort_by_key(|l| {
            l.get("nextResetTime")
                .and_then(|x| x.as_i64())
                .unwrap_or(i64::MAX)
        });
        if h5.is_none() {
            if let Some(l) = sorted.first() {
                h5 = Some(parse_window(l));
            }
        }
        if week.is_none() {
            if let Some(l) = sorted.last() {
                week = Some(parse_window(l));
            }
        }
    }
    Ok(ZcodeQuota {
        plan_level: data
            .get("level")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        account,
        h5: h5.ok_or("响应中未找到 5 小时窗口")?,
        week: week.ok_or("响应中未找到周窗口")?,
    })
}

#[tauri::command]
pub async fn zcode_quota(state: tauri::State<'_, Store>) -> Result<ZcodeQuota, String> {
    agenthub_core::plugins::require_enabled(&state, "zcode")?;
    let result = tauri::async_runtime::spawn_blocking(fetch_zcode_quota)
        .await
        .map_err(|e| format!("任务调度失败: {e}"))?;
    // 额度查询成功/失败都留痕（以前无任何日志，前端报错无从追溯）；只记 provider id 与错误，不记 Key
    let detail = match &result {
        Ok(q) => serde_json::json!({ "ok": true, "account": q.account, "plan_level": q.plan_level }),
        Err(e) => serde_json::json!({ "ok": false, "error": e }),
    };
    let _ = state.with(|conn| {
        agenthub_core::store::log_op(conn, "zcode.quota", "quota/limit", detail);
        Ok(())
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coding_plan_key_prefers_builtin_and_ignores_empty_keys() {
        let cfg = serde_json::json!({
            "provider": {
                "builtin:bigmodel": { "options": { "apiKey": "", "baseURL": "https://open.bigmodel.cn/api/anthropic" } },
                "custom:bigmodel": { "options": { "apiKey": "fallback-key", "baseURL": "https://open.bigmodel.cn/api/anthropic" } },
                "builtin:bigmodel-coding-plan": { "options": { "apiKey": "plan-key", "baseURL": "https://open.bigmodel.cn/api/anthropic" } }
            }
        });
        let (key, account) = coding_plan_entry(&cfg).unwrap();
        assert_eq!(key, "plan-key");
        assert_eq!(account, "builtin:bigmodel-coding-plan");
    }

    #[test]
    fn coding_plan_key_falls_back_to_bigmodel_provider() {
        let cfg = serde_json::json!({
            "provider": {
                "builtin:bigmodel": { "options": { "apiKey": "", "baseURL": "" } },
                "custom:bigmodel": { "options": { "apiKey": "fallback-key", "baseURL": "https://open.bigmodel.cn/api/anthropic" } }
            }
        });
        let (key, account) = coding_plan_entry(&cfg).unwrap();
        assert_eq!(key, "fallback-key");
        assert_eq!(account, "custom:bigmodel");
    }

    #[test]
    fn coding_plan_key_missing_when_no_nonempty_key() {
        let cfg = serde_json::json!({ "provider": { "builtin:bigmodel": { "options": { "apiKey": "" } } } });
        assert!(coding_plan_entry(&cfg).is_none());
    }

    #[test]
    fn parse_window_maps_official_fields() {
        let l = serde_json::json!({
            "unit": 3, "usage": 2000, "currentValue": 459, "remaining": 1540, "percentage": 22,
            "nextResetTime": 1796797724349i64
        });
        let w = parse_window(&l);
        assert_eq!(w.used_pct, 22);
        assert_eq!(w.used, 459);
        assert_eq!(w.total, 2000);
        assert_eq!(w.remaining, 1540);
        assert!(!w.reset_at.is_empty());
    }
}
