//! skillpack —— 内置 skill 落盘 + skill 导出 zip。
//!
//! 内置 skill：仓库 builtin-skills/<name>/ 编译期嵌入（include_str），启动时若中央仓库
//! 缺失则落盘——新用户装完 AgentHub 即拥有内置 skill，无需网络。
//! 导出 zip：把中央仓库任意 skill（含子目录）打包为 zip，分发给未使用 AgentHub 的用户
//! （解压进其 agent 的 skills 目录，或把 SKILL.md 追加进指令文件）。

use std::io::Write;
use std::path::Path;

use crate::fsutil::Res;
use crate::store::{self, Store};

/// 内置 skill 清单：(name, 相对文件 → 编译期内容)。新增内置 skill 两步：
/// 仓库 builtin-skills/<name>/ 放文件 → 本表加一组 include_str。
const BUILTIN_FILES: &[(&str, &[(&str, &str)])] = &[
    (
        "memory-bridge",
        &[
            (
                "SKILL.md",
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../builtin-skills/memory-bridge/SKILL.md"
                )),
            ),
            (
                "references/agent-memory-rules.md",
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../builtin-skills/memory-bridge/references/agent-memory-rules.md"
                )),
            ),
        ],
    ),
];

/// 内置 skill 名单（Skills 岛「内置 / 共享」分组判定用，编译期已知）
pub fn builtin_skill_names() -> Vec<&'static str> {
    BUILTIN_FILES.iter().map(|(name, _)| *name).collect()
}

/// 启动时同步内置 skill：中央仓库缺失（或 SKILL.md 不存在）才落盘，已存在不覆盖
/// （用户本地更新优先）。返回本次新装的 skill 名。
pub fn sync_builtin_skills() -> Res<Vec<String>> {    let central = store::central_skills_dir();
    let mut installed = Vec::new();
    for (name, files) in BUILTIN_FILES {
        let dir = central.join(name);
        if dir.join("SKILL.md").is_file() {
            continue;
        }
        for (rel, content) in *files {
            let p = dir.join(rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&p, content).map_err(|e| e.to_string())?;
        }
        installed.push((*name).to_string());
    }
    Ok(installed)
}

/// 把中央仓库中名为 `name` 的 skill 打包为 zip（保留子目录结构）。
/// 输出：`~/.agenthub/exports/<name>-YYYYMMDD-HHMMSS.zip`，返回完整路径。
pub fn export_skill_zip(name: &str) -> Res<String> {
    let src = store::central_skills_dir().join(name);
    let skill_md = src.join("SKILL.md");
    if !skill_md.is_file() {
        return Err(format!("中央仓库中无 skill「{name}」"));
    }
    let out_dir = store::hub_dir().join("exports");
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dest = out_dir.join(format!("{name}-{ts}.zip"));
    let file = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let opts: zip::write::SimpleFileOptions =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    // 递归打包（保持 <name>/ 前缀，解压即得完整 skill 目录）
    let base = src.parent().unwrap_or(Path::new("/"));
    let mut stack = vec![src.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p
                .strip_prefix(base)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            let body = std::fs::read(&p).map_err(|e| e.to_string())?;
            zip.start_file(&rel, opts).map_err(|e| e.to_string())?;
            zip.write_all(&body).map_err(|e| e.to_string())?;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
}

// ─── Tauri commands ───

use tauri::State;

#[tauri::command]
pub async fn skill_export_zip(state: State<'_, Store>, name: String) -> Result<String, String> {
    let path = export_skill_zip(&name)?;
    state.with(|conn| {
        crate::store::log_op(conn, "skill.export", &name, serde_json::json!({ "path": &path }));
        Ok(())
    })?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_files_embedded() {
        for (_, files) in BUILTIN_FILES {
            for (rel, content) in *files {
                assert!(!content.is_empty(), "{rel} 内容为空");
            }
        }
    }
}
