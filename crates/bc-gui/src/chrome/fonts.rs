//! System font installation for the shared Matcha chrome.
//!
//! Font files are deliberately loaded at runtime. This keeps the binary small and
//! lets the UI use the platform's own faces: Segoe UI / Consolas / Microsoft YaHei
//! on Windows, SF Pro / Menlo / PingFang SC on macOS ([`FontPlan::platform`]).

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use std::path::{Path, PathBuf};

const UI_FONT: &str = "matcha-system-message";
const UI_BOLD_FONT: &str = "matcha-system-message-bold";
const EDITOR_FONT: &str = "matcha-consolas";
const EDITOR_BOLD_FONT: &str = "matcha-consolas-bold";
const CJK_FONT: &str = "matcha-microsoft-yahei";
/// The CJK fallback as used inside the editor chain: same file as [`CJK_FONT`],
/// tweaked (see [`editor_cjk_tweak`]) to sit on the editor font's baseline.
const EDITOR_CJK_FONT: &str = "matcha-editor-cjk";
/// Named family for emphasized UI text (dialog titles, section headings).
pub const STRONG_FAMILY: &str = "matcha-strong";
/// Named family for bold editor text (syntax keywords): Consolas Bold, same advance as Consolas.
pub const EDITOR_BOLD_FAMILY: &str = "matcha-editor-bold";

/// The paths used by the loader, kept separate to make fallback behavior testable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontPlan {
    pub ui: PathBuf,
    /// TTC member of [`Self::ui`] (Microsoft YaHei UI is member 1).
    pub ui_index: u32,
    pub ui_bold: PathBuf,
    pub ui_bold_index: u32,
    /// The UI faces are one variable font (SF Pro): regular / bold are `wght`
    /// 400 / 600 instances at text optical size.
    pub ui_variable: bool,
    pub editor: PathBuf,
    /// TTC member of [`Self::editor`].
    pub editor_index: u32,
    /// Empty = no bold face (bold editor text uses the regular face).
    pub editor_bold: PathBuf,
    pub editor_bold_index: u32,
    /// The bold face is [`Self::editor_bold`] rendered at `wght` 700 (variable font).
    pub editor_bold_wght: bool,
    pub cjk: PathBuf,
    /// TTC member of [`Self::cjk`] (PingFang.ttc holds HK/MO/TC/SC × weights).
    pub cjk_index: u32,
}

impl FontPlan {
    pub fn from_dir(dir: impl AsRef<Path>) -> Self {
        let dir = dir.as_ref();
        Self {
            ui: dir.join("segoeui.ttf"),
            ui_index: 0,
            ui_bold: dir.join("segoeuib.ttf"),
            ui_bold_index: 0,
            ui_variable: false,
            editor: dir.join("consola.ttf"),
            editor_index: 0,
            editor_bold: dir.join("consolab.ttf"),
            editor_bold_index: 0,
            editor_bold_wght: false,
            cjk: dir.join("msyh.ttc"),
            cjk_index: 0,
        }
    }

    /// macOS system faces: SF Pro (variable) for the UI, Menlo for the editor,
    /// PingFang SC for Chinese (Hiragino Sans GB / Heiti SC when PingFang's
    /// downloadable asset is absent).
    pub fn macos() -> Self {
        let sys = Path::new(MACOS_FONTS);
        let (cjk, cjk_index) = macos_cjk();
        Self {
            ui: sys.join("SFNS.ttf"),
            ui_index: 0,
            ui_bold: sys.join("SFNS.ttf"),
            ui_bold_index: 0,
            ui_variable: true,
            editor: sys.join("Menlo.ttc"),
            editor_index: 0,
            editor_bold: sys.join("Menlo.ttc"),
            editor_bold_index: 1,
            editor_bold_wght: false,
            cjk,
            cjk_index,
        }
    }

    /// The plan for the running platform (non-Windows, non-macOS targets keep
    /// the Windows names, i.e. egui's bundled fallbacks).
    pub fn platform() -> Self {
        if cfg!(target_os = "macos") {
            Self::macos()
        } else {
            Self::from_dir(windows_font_dir())
        }
    }

    /// Use the installed `family` for the editor (Options › Appearance). The
    /// default Consolas skips the font scan; an unknown family keeps the
    /// current editor faces.
    pub fn with_editor_family(mut self, family: &str) -> Self {
        let default = bc_session::prefs::EditorFont::DEFAULT_FAMILY;
        if family.eq_ignore_ascii_case(default) && self.editor.is_file() {
            return self;
        }
        if let Some(found) = super::font_catalog::find(family) {
            self.editor = found.regular.path.clone();
            self.editor_index = found.regular.index;
            let bold = found
                .bold
                .clone()
                .or_else(|| found.variable_weight.then(|| found.regular.clone()));
            self.editor_bold_wght = found.bold.is_none() && bold.is_some();
            (self.editor_bold, self.editor_bold_index) =
                bold.map_or((PathBuf::new(), 0), |b| (b.path, b.index));
        }
        self
    }

    fn entries(&self) -> [(&'static str, &Path, u32); 5] {
        [
            (UI_FONT, self.ui.as_path(), self.ui_index),
            (UI_BOLD_FONT, self.ui_bold.as_path(), self.ui_bold_index),
            (EDITOR_FONT, self.editor.as_path(), self.editor_index),
            (
                EDITOR_BOLD_FONT,
                self.editor_bold.as_path(),
                self.editor_bold_index,
            ),
            (CJK_FONT, self.cjk.as_path(), self.cjk_index),
        ]
    }
}

const MACOS_FONTS: &str = "/System/Library/Fonts";

/// PingFang SC Regular, else Hiragino Sans GB W3, else Heiti SC Light.
///
/// PingFang ships as a MobileAsset (`/System/Library/AssetsV2/
/// com_apple_MobileAsset_FontN/<hash>.asset/AssetData/PingFang.ttc`), so its
/// path is discovered; the TTC member is matched by family name and weight.
fn macos_cjk() -> (PathBuf, u32) {
    let assets = Path::new("/System/Library/AssetsV2");
    let mut roots: Vec<PathBuf> = std::fs::read_dir(assets)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("com_apple_MobileAsset_Font"))
        })
        .collect();
    // Newest asset generation first (Font8 before Font7).
    roots.sort_by(|a, b| b.cmp(a));
    for root in roots {
        for asset in std::fs::read_dir(&root).into_iter().flatten().flatten() {
            let path = asset.path().join("AssetData").join("PingFang.ttc");
            if let Some(index) = super::font_catalog::face_index(&path, "PingFang SC", 400) {
                return (path, index);
            }
        }
    }
    let sys = Path::new(MACOS_FONTS);
    let hiragino = sys.join("Hiragino Sans GB.ttc");
    if hiragino.is_file() {
        return (hiragino, 0);
    }
    (sys.join("STHeiti Light.ttc"), 1)
}

fn windows_font_dir() -> PathBuf {
    std::env::var_os("WINDIR")
        .or_else(|| std::env::var_os("windir"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts")
}

/// System font lookup and font-file reads, started off the UI thread by
/// [`prefetch`] so they overlap window creation.
type Resolved = (Option<SystemFont>, FontDefinitions);
static PREFETCH: std::sync::Mutex<Option<std::thread::JoinHandle<Resolved>>> =
    std::sync::Mutex::new(None);

/// The system part of the plan (UI fonts) as resolved at start-up; editor
/// family changes re-plan from here without repeating the SPI query.
static BASE: std::sync::Mutex<Option<(FontPlan, Option<SystemFont>)>> = std::sync::Mutex::new(None);

/// Start resolving the system fonts (and the saved editor `family`) in the
/// background; [`install`] joins it.
pub fn prefetch(family: String) {
    if let Ok(handle) = std::thread::Builder::new()
        .name("matcha-fonts".into())
        .spawn(move || resolve(&family))
    {
        *PREFETCH.lock().unwrap() = Some(handle);
    }
}

fn resolve(family: &str) -> Resolved {
    let mut plan = FontPlan::platform();
    let t = std::time::Instant::now();
    let system = system_message_font();
    crate::perf::span("fonts:system-query", t);
    if let Some(font) = &system {
        plan.ui = font.path.clone();
        if font.family == "Microsoft YaHei UI" {
            plan.ui_bold = windows_font_dir().join("msyhbd.ttc");
            // 微软雅黑 TTC 索引 0 是 Microsoft YaHei，索引 1 是 UI 家族。
            plan.ui_index = 1;
            plan.ui_bold_index = 1;
        }
    }
    *BASE.lock().unwrap_or_else(|e| e.into_inner()) = Some((plan.clone(), system.clone()));
    let definitions = definitions(&plan.with_editor_family(family));
    (system, definitions)
}

/// [`load`], timed.
fn definitions(plan: &FontPlan) -> FontDefinitions {
    let t = std::time::Instant::now();
    let definitions = load(plan);
    crate::perf::span("fonts:load-files", t);
    definitions
}

/// Switch the editor font family at run time (Options › Appearance › Editor font).
pub fn set_editor_family(ctx: &egui::Context, family: &str) {
    let base = BASE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let plan = base.map_or_else(FontPlan::platform, |(plan, _)| plan);
    ctx.set_fonts(definitions(&plan.with_editor_family(family)));
}

/// Install system fonts, preserving egui's bundled fonts as the final fallback.
pub fn install(ctx: &egui::Context, family: &str) {
    let t = std::time::Instant::now();
    let prefetched = PREFETCH.lock().unwrap().take();
    let (system, definitions) = prefetched
        .and_then(|handle| handle.join().ok())
        .unwrap_or_else(|| resolve(family));
    crate::perf::span("fonts:resolved", t);
    // 诊断只在计时运行（`MATCHA_PERF` / `MATCHA_TABLE_PERF`）输出：命令行用户的终端里不应出现。
    if crate::perf::enabled() {
        if let Some(font) = &system {
            eprintln!(
                "matcha.font message={:?} size_px={} path={}",
                font.family,
                font.size_px,
                font.path.display()
            );
        } else {
            eprintln!("matcha.font: no system message font; using the platform plan");
        }
    }
    ctx.set_fonts(definitions);
    set_sizes(
        ctx,
        system.as_ref().map_or(super::theme::UI_SIZE, |f| f.size_px),
    );
}

#[derive(Clone, Debug)]
struct SystemFont {
    family: String,
    path: PathBuf,
    size_px: f32,
}

#[cfg(not(windows))]
fn system_message_font() -> Option<SystemFont> {
    None
}

/// SPI 消息字体与其注册的字体文件：进程内 Win32 调用（`bc_shell::message_font`，
/// bc-gui 保持 forbid(unsafe_code)），不启动任何外部进程。
#[cfg(windows)]
fn system_message_font() -> Option<SystemFont> {
    let font = bc_shell::message_font()?;
    if !(6.0..=96.0).contains(&font.height_px) {
        return None;
    }
    Some(SystemFont {
        family: font.family,
        path: font.path,
        size_px: font.height_px,
    })
}

/// Install a supplied plan. This is public for deterministic integration tests.
pub fn load(plan: &FontPlan) -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    let mut missing = Vec::new();

    for (name, path, index) in plan.entries() {
        if path.as_os_str().is_empty() {
            continue;
        }
        match std::fs::read(path) {
            Ok(bytes) => {
                let mut data = FontData::from_owned(bytes);
                data.index = index;
                if name == EDITOR_BOLD_FONT && plan.editor_bold_wght {
                    data.tweak.coords =
                        egui::epaint::text::VariationCoords::new([(b"wght", 700.0)]);
                }
                if plan.ui_variable && (name == UI_FONT || name == UI_BOLD_FONT) {
                    let wght = if name == UI_BOLD_FONT { 600.0 } else { 400.0 };
                    // SF Pro defaults to its display optical size (28); UI text is
                    // ~13 pt, so use the smallest (text) cut with its looser spacing.
                    data.tweak.coords = egui::epaint::text::VariationCoords::new([
                        (b"opsz", 17.0),
                        (b"wght", wght),
                    ]);
                }
                definitions.font_data.insert(name.to_owned(), data.into());
            }
            Err(_) => missing.push(path.display().to_string()),
        }
    }
    // 编辑器字体过高（Menlo 等）时整体上移，让下伸部（g/p/y）留在行内；粗体同量平移以共用基线。
    let fit = definitions
        .font_data
        .get(EDITOR_FONT)
        .and_then(|editor| editor_fit(editor));
    if let Some((factor, offset)) = fit {
        for key in [EDITOR_FONT, EDITOR_BOLD_FONT] {
            if let Some(data) = definitions.font_data.get_mut(key) {
                let tweak = &mut std::sync::Arc::make_mut(data).tweak;
                tweak.y_offset_factor += factor;
                tweak.y_offset += offset;
            }
        }
    }
    // 编辑器链里的 CJK 回退：同一字体文件（共享字节），按编辑器字体缩放并对齐基线。
    if let Some(cjk) = definitions.font_data.get(CJK_FONT) {
        let mut data = FontData::clone(cjk);
        if let Some(tweak) = definitions
            .font_data
            .get(EDITOR_FONT)
            .and_then(|editor| editor_cjk_tweak(editor, &data))
        {
            data.tweak = tweak;
            if let Some((factor, offset)) = fit {
                // `y_offset_factor` is multiplied by size × scale.
                data.tweak.y_offset_factor += factor / data.tweak.scale;
                data.tweak.y_offset += offset;
            }
        }
        definitions
            .font_data
            .insert(EDITOR_CJK_FONT.to_owned(), data.into());
    }

    let mut proportional = Vec::new();
    if definitions.font_data.contains_key(UI_FONT) {
        proportional.push(UI_FONT.to_owned());
    }
    if definitions.font_data.contains_key(UI_BOLD_FONT) {
        proportional.push(UI_BOLD_FONT.to_owned());
    }
    if definitions.font_data.contains_key(CJK_FONT) {
        proportional.push(CJK_FONT.to_owned());
    }
    proportional.extend(
        definitions
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default(),
    );

    let mut monospace = Vec::new();
    if definitions.font_data.contains_key(EDITOR_FONT) {
        monospace.push(EDITOR_FONT.to_owned());
    }
    if definitions.font_data.contains_key(EDITOR_CJK_FONT) {
        monospace.push(EDITOR_CJK_FONT.to_owned());
    }
    monospace.extend(
        definitions
            .families
            .get(&FontFamily::Monospace)
            .cloned()
            .unwrap_or_default(),
    );
    // Named "strong" family for titles: bold face first, then the regular chain.
    let mut strong = Vec::new();
    if definitions.font_data.contains_key(UI_BOLD_FONT) {
        strong.push(UI_BOLD_FONT.to_owned());
    }
    strong.extend(proportional.iter().cloned());
    definitions
        .families
        .insert(FontFamily::Name(STRONG_FAMILY.into()), strong);
    // Bold editor family: Consolas Bold first, then the regular monospace chain.
    let mut editor_bold = Vec::new();
    if definitions.font_data.contains_key(EDITOR_BOLD_FONT) {
        editor_bold.push(EDITOR_BOLD_FONT.to_owned());
    }
    editor_bold.extend(monospace.iter().cloned());
    definitions
        .families
        .insert(FontFamily::Name(EDITOR_BOLD_FAMILY.into()), editor_bold);
    definitions
        .families
        .insert(FontFamily::Proportional, proportional);
    definitions
        .families
        .insert(FontFamily::Monospace, monospace);

    static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !missing.is_empty() && !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        eprintln!(
            "matcha: system font fallback for {} missing file(s): {}",
            missing.len(),
            missing.join(", ")
        );
    }
    definitions
}

/// Vertical metrics in em units: (ascent, descent as a positive depth, line gap),
/// read the same way epaint reads them.
fn em_metrics(data: &FontData) -> Option<(f32, f32, f32)> {
    let m = unscaled_metrics(&font_ref(data)?);
    let upm = f32::from(m.units_per_em);
    (upm > 0.0).then(|| (m.ascent / upm, -m.descent / upm, m.leading / upm))
}

/// Top inset of editor text inside its row (`text/render.rs` draws each line's
/// galley at row top + 2 px).
const EDITOR_TEXT_TOP: f32 = 2.0;
/// Space kept between the lowest descender and the next row.
const EDITOR_FIT_MARGIN: f32 = 0.5;

/// Shift for editor faces whose ascent + descenders do not fit the editor row
/// (`font size + (15 − EDITOR_SIZE)` px, laid out for Consolas): Menlo/Hack put
/// the baseline at 0.93 em, so with the 2 px top inset `g`/`p`/`y` hang ~2 px
/// into the next row, whose background then hides them.
///
/// Returns `(y_offset_factor, y_offset)` moving the glyphs up just enough that
/// the deepest descender ends [`EDITOR_FIT_MARGIN`] above the row bottom at
/// every size; `None` when the face already fits (Consolas).
fn editor_fit(editor: &FontData) -> Option<(f32, f32)> {
    let (ascent, _, _) = em_metrics(editor)?;
    let descent = "gjpqy"
        .chars()
        .filter_map(|c| ink_bounds(editor, c))
        .map(|(bottom, _)| -bottom)
        .fold(0.0_f32, f32::max);
    fit_offset(ascent, descent)
}

/// [`editor_fit`] on em metrics: ink bottom at size `s` is
/// `TOP + (ascent + descent)·s` against a row of `s + extra`.
fn fit_offset(ascent: f32, descent: f32) -> Option<(f32, f32)> {
    let size = super::theme::EDITOR_SIZE;
    let extra = super::theme::EDITOR_LINE_HEIGHT - size;
    let overflow = EDITOR_TEXT_TOP + (ascent + descent) * size - (size + extra);
    if overflow <= 0.0 {
        return None;
    }
    let factor = (1.0 - ascent - descent).min(0.0);
    Some((factor, extra - EDITOR_TEXT_TOP - EDITOR_FIT_MARGIN))
}

/// Minimum ideograph ink height in editor cap heights (CJK fallback sizing).
const CJK_INK_PER_CAP: f32 = 1.2;

fn unscaled_metrics(font: &skrifa::FontRef<'_>) -> skrifa::metrics::Metrics {
    use skrifa::MetadataProvider;
    font.metrics(
        skrifa::instance::Size::unscaled(),
        skrifa::instance::LocationRef::default(),
    )
}

fn font_ref(data: &FontData) -> Option<skrifa::FontRef<'_>> {
    skrifa::FontRef::from_index((*data.font).as_ref(), data.index).ok()
}

/// Cap height in em (OS/2), if the face records it.
fn cap_height(data: &FontData) -> Option<f32> {
    let m = unscaled_metrics(&font_ref(data)?);
    Some(m.cap_height? / f32::from(m.units_per_em))
}

/// `(bottom, top)` of `c`'s ink relative to the baseline, in em.
fn ink_bounds(data: &FontData, c: char) -> Option<(f32, f32)> {
    use skrifa::MetadataProvider;
    let font = font_ref(data)?;
    let upm = f32::from(unscaled_metrics(&font).units_per_em);
    let bounds = font
        .glyph_metrics(
            skrifa::instance::Size::unscaled(),
            skrifa::instance::LocationRef::default(),
        )
        .bounds(font.charmap().map(c)?)?;
    Some((bounds.y_min / upm, bounds.y_max / upm))
}

/// Ink height of `中` in em.
fn ideograph_ink(data: &FontData) -> Option<f32> {
    ink_bounds(data, '中').map(|(bottom, top)| top - bottom)
}

/// GDI-style font linking for the editor's CJK fallback: scale the fallback so
/// its line height (ascent + descent + gap) matches the editor font's
/// (Microsoft YaHei 1.32 em vs Consolas 1.17 em, so unscaled ideographs dwarf
/// Latin text and spill below the row), then shift it so both baselines
/// coincide. egui otherwise centres a taller fallback's line box on the
/// primary's, which drops ideographs ~2 px below the Latin baseline and clips
/// their bottoms on 15 px rows.
fn editor_cjk_tweak(editor: &FontData, cjk: &FontData) -> Option<egui::epaint::text::FontTweak> {
    let (ea, ed, eg) = em_metrics(editor)?;
    let (ca, cd, cg) = em_metrics(cjk)?;
    if ca + cd + cg <= 0.0 {
        return None;
    }
    let line_scale = (ea + ed + eg) / (ca + cd + cg);
    // A tall CJK line box (PingFang 1.4 em next to Menlo 1.16 em) would shrink
    // ideographs to barely cap height; keep their ink at least
    // [`CJK_INK_PER_CAP`] × the editor's cap height.
    let ink_scale = match (cap_height(editor), ideograph_ink(cjk)) {
        (Some(cap), Some(ink)) if ink > 0.0 => CJK_INK_PER_CAP * cap / ink,
        _ => 0.0,
    };
    let scale = line_scale.max(ink_scale).clamp(0.5, 1.0);
    // epaint's baseline for a fallback glyph, in units of the font size:
    //   fallback ascent + (primary height - fallback height) / 2
    let natural = ca * scale + 0.5 * ((ea + ed + eg) - (ca + cd + cg) * scale);
    Some(egui::epaint::text::FontTweak {
        scale,
        // `y_offset_factor` is multiplied by size × scale.
        y_offset_factor: (ea - natural) / scale,
        ..Default::default()
    })
}

/// 按同一字号 token 安装字体；DPI 默认由 eframe 管理。
pub fn install_from_plan(ctx: &egui::Context, plan: &FontPlan) {
    ctx.set_fonts(load(plan));
    set_sizes(ctx, super::theme::UI_SIZE);
}

fn set_sizes(ctx: &egui::Context, ui_size: f32) {
    ctx.all_styles_mut(|style| {
        for text_style in [TextStyle::Body, TextStyle::Button] {
            style
                .text_styles
                .insert(text_style, FontId::proportional(ui_size));
        }
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(ui_size - 1.5));
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::monospace(super::theme::EDITOR_SIZE),
        );
    });
}

/// 快照固定物理像素与逻辑像素一一对应；普通模式不覆盖系统 DPI。
pub fn snapshot_scale(ctx: &egui::Context) {
    ctx.set_pixels_per_point(1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_font_paths_are_safe_and_order_is_stable() {
        let plan = FontPlan::from_dir(Path::new("target/matcha-font-test-does-not-exist"));
        let ctx = egui::Context::default();
        install_from_plan(&ctx, &plan);
        let fonts = load(&plan);
        let proportional = fonts.families.get(&FontFamily::Proportional).unwrap();
        let monospace = fonts.families.get(&FontFamily::Monospace).unwrap();
        assert!(proportional.iter().all(|name| name != UI_FONT));
        assert!(monospace.iter().all(|name| name != EDITOR_FONT));
        assert!(!proportional.is_empty());
        assert!(!monospace.is_empty());
    }

    #[test]
    fn installed_families_prefer_system_fonts_before_bundled_fallbacks() {
        // 使用 egui 自带的有效字体字节构造固定输入，测试不依赖宿主 Windows。
        let bundled = FontDefinitions::default();
        let bytes = bundled.font_data.values().next().unwrap().font.clone();
        let dir = std::env::temp_dir().join(format!("matcha-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let plan = FontPlan::from_dir(&dir);
        for (_, path, _) in plan.entries() {
            std::fs::write(path, bytes.as_ref()).unwrap();
        }
        let fonts = load(&plan);
        assert_eq!(
            &fonts.families[&FontFamily::Proportional][..3],
            &[UI_FONT, UI_BOLD_FONT, CJK_FONT]
        );
        assert_eq!(
            &fonts.families[&FontFamily::Monospace][..2],
            &[EDITOR_FONT, EDITOR_CJK_FONT]
        );
        assert!(fonts.families[&FontFamily::Monospace].len() > 2);
        assert_eq!(
            &fonts.families[&FontFamily::Name(EDITOR_BOLD_FAMILY.into())][..2],
            &[EDITOR_BOLD_FONT, EDITOR_FONT]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plan_names_windows_fonts() {
        let plan = FontPlan::from_dir(r"C:\Windows\Fonts");
        assert_eq!(plan.ui.file_name().unwrap(), "segoeui.ttf");
        assert_eq!(plan.ui_bold.file_name().unwrap(), "segoeuib.ttf");
        assert_eq!(plan.editor.file_name().unwrap(), "consola.ttf");
        assert_eq!(plan.editor_bold.file_name().unwrap(), "consolab.ttf");
        assert_eq!(plan.cjk.file_name().unwrap(), "msyh.ttc");
    }

    #[test]
    fn editor_fit_lifts_tall_faces_only() {
        // Consolas-like (ascent 0.743, descender 0.21): already fits.
        assert_eq!(fit_offset(0.743, 0.21), None);
        // Menlo (ascent 0.928, `g` 0.215): lifted so the descender ends 0.5 px
        // above the row bottom at the default size and at 36 pt.
        let (factor, offset) = fit_offset(0.928, 0.215).unwrap();
        for size in [super::super::theme::EDITOR_SIZE, 48.0] {
            let row = size + (15.0 - super::super::theme::EDITOR_SIZE);
            let bottom = EDITOR_TEXT_TOP + (0.928 + 0.215) * size + factor * size + offset;
            assert!(
                (bottom - (row - EDITOR_FIT_MARGIN)).abs() < 1e-3,
                "{size}: {bottom}"
            );
            // Cap tops (0.729 em) stay inside the row.
            assert!(bottom - (0.215 + 0.729) * size > 0.0);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_plan_uses_installed_system_faces() {
        let plan = FontPlan::macos();
        for path in [
            &plan.ui,
            &plan.ui_bold,
            &plan.editor,
            &plan.editor_bold,
            &plan.cjk,
        ] {
            assert!(path.is_file(), "{}", path.display());
        }
        assert!(plan.ui_variable);
        let fonts = load(&plan);
        for key in [
            UI_FONT,
            EDITOR_FONT,
            EDITOR_BOLD_FONT,
            CJK_FONT,
            EDITOR_CJK_FONT,
        ] {
            assert!(fonts.font_data.contains_key(key), "{key}");
        }
        // Chinese resolves through the CJK face, and Menlo gets lifted.
        let ctx = egui::Context::default();
        install_from_plan(&ctx, &plan);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        ctx.fonts_mut(|f| {
            assert!(f.has_glyphs(&FontId::proportional(13.0), "中文汉字"));
            assert!(f.has_glyphs(&FontId::monospace(13.0), "中文汉字"));
        });
        assert!(fonts.font_data[EDITOR_FONT].tweak.y_offset_factor < 0.0);
    }
}
