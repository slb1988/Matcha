//! Saving over a file that has the read-only attribute.
//!
//! The attribute does not stop editing inside Matcha (P4V revision diffs write
//! both temp files read-only, yet copying a block across is the whole point).
//! It only matters when the edit is written back: saving asks first, and on
//! confirmation clears the attribute and saves. "Disable editing" (Session
//! Settings / File properties) is a separate, user-chosen switch that still
//! blocks every edit.
use crate::chrome::{
    controls::Role,
    modal::{self, Modal, Tone},
};
use eframe::egui;
use std::path::Path;

/// Whether the existing file at `path` has the read-only attribute.
pub fn has_attribute(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly())
}

/// Clear the read-only attribute so the file can be overwritten.
pub fn clear_attribute(path: &Path) -> std::io::Result<()> {
    let mut permissions = std::fs::metadata(path)?.permissions();
    // Windows：清除只读属性；Unix 上同样只是恢复属主可写，不放宽到所有人。
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    std::fs::set_permissions(path, permissions)
}

/// Confirmation for saving side `side` to the read-only `path`.
/// `Some(true)` = clear the attribute and save, `Some(false)` = cancel,
/// `None` = still open.
pub fn confirm(ctx: &egui::Context, id: &str, side: usize, path: &Path) -> Option<bool> {
    let badge = if side == 0 { "LEFT" } else { "RIGHT" };
    Modal::new(id, Tone::Warning, "Save over a read-only file?")
        .message(
            "This file has the read-only attribute. Saving clears the attribute \
             and overwrites the file.",
        )
        .items([modal::file_item(badge, path)])
        .action("Cancel", Role::Secondary)
        .action("Clear Read-only and Save", Role::Primary)
        .cancel(0)
        .show(ctx)
        .map(|choice| choice == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribute_round_trip() {
        let dir = std::env::temp_dir().join(format!("matcha-ro-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ro.txt");
        std::fs::write(&path, "x").unwrap();
        assert!(!has_attribute(&path));
        let mut p = std::fs::metadata(&path).unwrap().permissions();
        p.set_readonly(true);
        std::fs::set_permissions(&path, p).unwrap();
        assert!(has_attribute(&path));
        clear_attribute(&path).unwrap();
        assert!(!has_attribute(&path));
        assert!(!has_attribute(&dir.join("missing.txt")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
