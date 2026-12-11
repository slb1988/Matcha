//! 启动诊断日志（macOS）：`~/Library/Logs/Matcha/launch.log`。
//!
//! 每次启动的命令行参数与每条“打开文档”事件各记一行
//! `<unix 秒.毫秒> pid=<pid> <内容>`，用来排查 P4V / Finder 交给 Matcha 的到底是什么。
//! 文件超过 [`MAX_BYTES`] 时从头重写。由 Options › Logging 开关控制（默认开），
//! 每次写入都按 `settings.txt` 当前值判断，改了开关立即生效、不用重启。
use std::path::PathBuf;

/// 超过这个大小下一次写入时清空重写。
pub const MAX_BYTES: u64 = 256 * 1024;

/// 日志文件位置；只有 macOS 有（其它平台不记）。
pub fn path() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Logs/Matcha/launch.log"))
}

/// 开关打开时追加一行。
pub fn trace(line: &str) {
    if !crate::settings::launch_log_enabled() {
        return;
    }
    if let Some(path) = path() {
        append(&path, line);
    }
}

fn append(path: &std::path::Path, line: &str) {
    use std::io::Write;
    let fresh = std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_BYTES);
    let dir = path.parent().unwrap_or(path);
    let file = std::fs::create_dir_all(dir).and_then(|()| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(!fresh)
            .write(true)
            .truncate(fresh)
            .open(path)
    });
    if let Ok(mut file) = file {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        let _ = writeln!(file, "{secs:.3} pid={} {line}", std::process::id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_lines_and_starts_over_past_the_size_limit() {
        let dir = std::env::temp_dir().join(format!("matcha-launch-log-{}", std::process::id()));
        let file = dir.join("nested/launch.log");
        let _ = std::fs::remove_dir_all(&dir);
        append(&file, "start args=[]");
        append(&file, "odoc [\"/a\"]");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.lines().all(|l| l.contains(" pid=")));
        assert!(text.ends_with("odoc [\"/a\"]\n"));
        std::fs::write(&file, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        append(&file, "start again");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.ends_with("start again\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_macos_has_a_launch_log() {
        assert_eq!(
            path().is_some(),
            cfg!(target_os = "macos") && std::env::var_os("HOME").is_some()
        );
    }
}
