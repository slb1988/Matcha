//! 启动诊断日志（macOS），默认 `~/Library/Logs/Matcha/launch.log`。
//!
//! 每次启动的命令行参数与每条“打开文档”事件各记一行
//! `<unix 秒.毫秒> pid=<pid> <内容>`，用来排查 P4V / Finder 交给 Matcha 的到底是什么。
//! Options › Logging 控制开关（默认开）、文件位置（Name）与大小上限（Size，默认 256 KB，
//! 超过后下一次写入从头写）。每次写入都按 `settings.txt` 当前值判断，改了立即生效、不用重启。
use bc_session::prefs::LoggingPrefs;
use std::path::{Path, PathBuf};

/// 标准位置；只有 macOS 记日志（其它平台 `None`）。
pub fn default_path() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Logs/Matcha/launch.log"))
}

/// 按设置实际写入的文件（未指定时为 [`default_path`]）；非 macOS 为 `None`。
pub fn path(prefs: &LoggingPrefs) -> Option<PathBuf> {
    let default = default_path()?;
    Some(prefs.file.clone().unwrap_or(default))
}

/// Options › Logging › Name 里输入的文字 → 设置值：空或等于标准位置 = `None`；
/// `~/` 开头按主目录展开；必须是绝对路径、且不是已存在的文件夹。
pub fn parse_file(text: &str) -> Result<Option<PathBuf>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let path = match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            let home = std::env::var_os("HOME").ok_or("Log file: HOME is not set")?;
            PathBuf::from(home).join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(text),
    };
    if !path.is_absolute() {
        return Err("Log file must be a full path (e.g. ~/Desktop/launch.log)".into());
    }
    if path.is_dir() {
        return Err("Log file is a folder; add a file name".into());
    }
    Ok((Some(&path) != default_path().as_ref()).then_some(path))
}

/// 开关打开时追加一行。
pub fn trace(line: &str) {
    let prefs = crate::settings::logging();
    if !prefs.launch_log {
        return;
    }
    if let Some(path) = path(&prefs) {
        append(&path, line, u64::from(prefs.max_kb) * 1024);
    }
}

fn append(path: &Path, line: &str, max_bytes: u64) {
    use std::io::Write;
    let dir = path.parent().unwrap_or(path);
    let file = std::fs::create_dir_all(dir).and_then(|()| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
    });
    if let Ok(mut file) = file {
        if file.metadata().is_ok_and(|m| m.len() > max_bytes) {
            let _ = file.set_len(0);
        }
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        // writeln!(file, ...) 分段写入，并发启动的进程可能把各自的时间、PID、参数穿插起来。
        let entry = format!("{secs:.3} pid={} {line}\n", std::process::id());
        let _ = file.write_all(entry.as_bytes());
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
        append(&file, "start args=[]", 1024);
        append(&file, "odoc [\"/a\"]", 1024);
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.lines().all(|l| l.contains(" pid=")));
        assert!(text.ends_with("odoc [\"/a\"]\n"));
        // The limit is the configured size, not a fixed 256 KB.
        std::fs::write(&file, vec![b'x'; 1025]).unwrap();
        append(&file, "start again", 1024);
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.ends_with("start again\n"));
        std::fs::write(&file, vec![b'x'; 1024]).unwrap();
        append(&file, "kept", 1024);
        assert!(std::fs::metadata(&file).unwrap().len() > 1024);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn concurrent_launches_append_complete_records() {
        let file =
            std::env::temp_dir().join(format!("matcha-concurrent-{}.log", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let start = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            for id in 0..8 {
                let (start, file) = (&start, &file);
                scope.spawn(move || {
                    start.wait();
                    for n in 0..32 {
                        append(file, &format!("args=[{id}, {n}]"), u64::MAX);
                    }
                });
            }
        });
        let log = std::fs::read_to_string(&file).unwrap();
        let _ = std::fs::remove_file(file);
        let mut records: Vec<_> = log
            .lines()
            .map(|line| {
                let (time, record) = line.split_once(' ').unwrap();
                assert!(time.parse::<f64>().is_ok());
                record.to_owned()
            })
            .collect();
        records.sort();
        let mut expected: Vec<_> = (0..8)
            .flat_map(|id| {
                (0..32).map(move |n| format!("pid={} args=[{id}, {n}]", std::process::id()))
            })
            .collect();
        expected.sort();
        assert_eq!(records, expected);
    }

    #[test]
    fn only_macos_has_a_launch_log() {
        let available = cfg!(target_os = "macos") && std::env::var_os("HOME").is_some();
        assert_eq!(default_path().is_some(), available);
        let custom = LoggingPrefs {
            file: Some("/tmp/matcha.log".into()),
            ..LoggingPrefs::default()
        };
        assert_eq!(
            path(&custom),
            available.then(|| PathBuf::from("/tmp/matcha.log"))
        );
        assert_eq!(path(&LoggingPrefs::default()), default_path());
    }

    #[test]
    fn the_name_field_accepts_full_and_home_paths() {
        assert_eq!(parse_file("  "), Ok(None));
        // A full path on every platform (`/tmp/...` has no drive on Windows).
        let full = std::env::temp_dir().join("x").join("launch.txt");
        assert_eq!(parse_file(&format!(" {} ", full.display())), Ok(Some(full)));
        if let Some(home) = std::env::var_os("HOME") {
            assert_eq!(
                parse_file("~/Desktop/l.log"),
                Ok(Some(PathBuf::from(home).join("Desktop/l.log")))
            );
        }
        if let Some(default) = default_path() {
            assert_eq!(parse_file(&default.display().to_string()), Ok(None));
        }
        assert!(parse_file("logs/launch.log").is_err());
        assert!(parse_file("~bob/launch.log").is_err());
        assert!(parse_file(&std::env::temp_dir().display().to_string()).is_err());
    }
}
