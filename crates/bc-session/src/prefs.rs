//! Global preferences subset – BC `TBcPrefs` (`TPrefs`). Only values the engines and
//! views need are modelled. Matcha persists them in its own `settings.txt`
//! (`bc-gui::settings`); importing the reference's `BCPreferences.xml` is not supported.

use bc_core::persist::Node;

/// Difference colours (FR-T1: important=red, unimportant=blue, insert=green; configurable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffColors {
    pub important: [u8; 3],
    pub unimportant: [u8; 3],
    pub inserted: [u8; 3],
    pub conflict: [u8; 3],
}

impl Default for DiffColors {
    fn default() -> Self {
        Self {
            important: [0xFF, 0x00, 0x00],
            unimportant: [0x00, 0x00, 0xFF],
            inserted: [0x00, 0x80, 0x00],
            conflict: [0xFF, 0x80, 0x00],
        }
    }
}

/// Folder palette is independent of text importance colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FolderColors {
    pub unknown: [u8; 3],
    pub same: [u8; 3],
    pub orphan: [u8; 3],
    pub different: [u8; 3],
    pub filtered: [u8; 3],
    pub unscanned: [u8; 3],
}
impl Default for FolderColors {
    fn default() -> Self {
        Self { unknown: [128,128,128], same: [0,0,0], orphan: [0x6A,0,0xD5],
            different: [255,0,0], filtered: [0,128,128], unscanned: [255,255,0] }
    }
}

/// Backup behaviour on save (`/nobackups` overrides).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BackupPrefs {
    pub enabled: bool,
    /// Suffix such as `.bak`; `None` = same folder with `~` prefix.
    pub extension: Option<String>,
}

/// Editor font (reference: Options › Colors, Fonts › Editor Font) used by the
/// text compare / text merge panes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorFont {
    /// Installed family name (English); unknown names fall back to the
    /// platform default ([`Self::DEFAULT_FAMILY`]).
    pub family: String,
    /// Size in points (96 dpi: px = pt × 4 / 3).
    pub size_pt: u8,
}

impl EditorFont {
    /// Consolas on Windows; Menlo (always installed) on macOS.
    #[cfg(not(target_os = "macos"))]
    pub const DEFAULT_FAMILY: &'static str = "Consolas";
    #[cfg(target_os = "macos")]
    pub const DEFAULT_FAMILY: &'static str = "Menlo";
    pub const DEFAULT_SIZE_PT: u8 = 10;
    pub const SIZE_RANGE: std::ops::RangeInclusive<u8> = 6..=36;

    /// Size in logical pixels (points at 96 dpi).
    pub fn size_px(&self) -> f32 {
        f32::from(self.size_pt) * 4.0 / 3.0
    }
}

impl Default for EditorFont {
    fn default() -> Self {
        Self {
            family: Self::DEFAULT_FAMILY.to_owned(),
            size_pt: Self::DEFAULT_SIZE_PT,
        }
    }
}

/// Files changed on disk outside Matcha (reference: Options › Tweaks › "Check for
/// files changed on disk" / "Automatically reload unless changes will be discarded").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskChangePrefs {
    /// Check open file views when the window regains focus or a tab is activated.
    pub check: bool,
    /// Reload changed sides without asking when no unsaved edits would be lost.
    pub auto_reload: bool,
}

impl Default for DiskChangePrefs {
    fn default() -> Self {
        Self {
            check: true,
            auto_reload: false,
        }
    }
}

/// Difference navigation (reference: Options › Next Difference › "Show message
/// panel" / "Wrap around to first difference").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextDiffPrefs {
    /// Show the "Difference not found." panel (and beep) when navigation finds nothing.
    pub message_panel: bool,
    /// Past the last (first) difference, continue from the first (last) one.
    pub wrap_around: bool,
}

impl Default for NextDiffPrefs {
    fn default() -> Self {
        Self {
            message_panel: true,
            wrap_around: false,
        }
    }
}

/// Diagnostic logging (reference layout: P4V Preferences › Logging › "Enable logging
/// to file", Name, Size).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggingPrefs {
    /// macOS: record each launch's arguments and every open-documents event
    /// (troubleshooting P4V / Finder hand-offs).
    pub launch_log: bool,
    /// Log file; `None` = `~/Library/Logs/Matcha/launch.log`.
    pub file: Option<std::path::PathBuf>,
    /// Past this size (KB) the next write starts the file over.
    pub max_kb: u32,
}

impl LoggingPrefs {
    pub const DEFAULT_MAX_KB: u32 = 256;
    pub const MAX_KB_RANGE: std::ops::RangeInclusive<u32> = 1..=102_400;
}

impl Default for LoggingPrefs {
    fn default() -> Self {
        Self {
            launch_log: true,
            file: None,
            max_kb: Self::DEFAULT_MAX_KB,
        }
    }
}

/// Preferences used by the engines and the CLI.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prefs {
    pub colors: DiffColors,
    /// Text editor font (family + size).
    pub editor_font: EditorFont,
    pub backups: BackupPrefs,
    /// External file change detection on open file views.
    pub disk_changes: DiskChangePrefs,
    /// Next / Previous Difference behaviour at the ends.
    pub next_diff: NextDiffPrefs,
    /// Diagnostic log files.
    pub logging: LoggingPrefs,
    /// Default ANSI code page when detection is inconclusive.
    pub default_code_page: u16,
    /// Tab size fallback when the format does not specify one.
    pub default_tab_size: u32,
    /// Unmodelled subtree retained verbatim.
    pub unknown: Vec<Node>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_change_defaults_check_on_and_auto_reload_off() {
        let prefs = Prefs::default();
        assert!(prefs.disk_changes.check);
        assert!(!prefs.disk_changes.auto_reload);
    }

    #[test]
    fn next_diff_defaults_show_the_panel_and_do_not_wrap() {
        let prefs = Prefs::default();
        assert!(prefs.next_diff.message_panel);
        assert!(!prefs.next_diff.wrap_around);
    }

    #[test]
    fn launch_log_defaults_on_at_the_standard_place_capped_at_256_kb() {
        let logging = Prefs::default().logging;
        assert!(logging.launch_log);
        assert_eq!(logging.file, None);
        assert_eq!(logging.max_kb, 256);
    }
}
