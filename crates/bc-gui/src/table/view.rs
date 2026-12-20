use super::{
    cache::{Cache, Filter},
    find::FindPanel,
    grid::{self, Cursor, GridAction, GridState, ROW_HEIGHT},
    settings_panel::{Draft, SettingsPanel},
    worker::{AlignJob, LoadJob, Output, Prepared, ProjectJob, ScanJob, Worker},
};
use crate::text::projection::{DisplayFilter, Projection};
use bc_core::{edit::EditStack, CoreError};
use bc_engine_table::{
    compare::Importance,
    jobs::{TableAlignJob, TableRealignJob},
    sheets::SheetPairs,
    source::ReadOptions,
    Sheet, TableMap, TableRules,
};
use bc_session::prefs::Prefs;
use eframe::egui;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
/// Left / right (side-by-side) and top / bottom (stacked) pane splits, persisted.
const TABLE_SPLIT_X: crate::chrome::splitter::Split =
    crate::chrome::splitter::Split::ratio("table.split.x", 0.5);
const TABLE_SPLIT_Y: crate::chrome::splitter::Split =
    crate::chrome::splitter::Split::ratio("table.split.y", 0.5).min(100.0, 100.0);

#[derive(Debug, Clone)]
pub enum TableAction {
    /// 切到 Home 标签页（不关闭本会话）。
    Home,
    /// 关闭本标签页（未保存编辑已确认）。
    Close,
    /// Session > New Tab。
    NewTab,
    Exit,
    /// Session › Compare Files Using：原位以另一类视图重开。
    Using(crate::using::Reopen),
    /// Session › Save Session（`as_new` = Save Session As…）。
    SaveSession { as_new: bool },
}
#[derive(Clone)]
pub(super) enum Pending {
    Close,
    Exit,
    Reload,
    Open(usize, PathBuf),
    Clipboard(usize, String),
    Settings(Box<Draft>),
    /// Compare Files Using：以另一类视图重开。
    Using(bc_formats::route::FileView),
}
/// A destructive load staged on the worker: files/options/rules/pairs of the
/// running session are replaced only after the load succeeds; a failure keeps
/// the previous comparison untouched.
pub(super) enum Staged {
    Reload,
    /// side, new path, whether the in-memory other side is preserved, routed options
    Open(usize, PathBuf, bool, ReadOptions),
    Settings(Box<Draft>),
    /// Load the replacement side sheet for a preserved pair being visited.
    PairSide(usize),
}
#[derive(Clone, Copy)]
pub(super) enum FileMode {
    Open(usize),
    Save(usize),
    Export(usize),
    Summary(bool),
}
pub(super) struct PathDialog {
    pub mode: FileMode,
    pub path: String,
}
#[derive(Clone)]
pub(super) struct CellEditor {
    pub side: usize,
    pub source: Cursor,
    pub display: Cursor,
    pub original: String,
    pub original_cell: bc_engine_table::Cell,
    pub text: String,
    pub focus: bool,
}
impl CellEditor {
    pub fn changed(&self) -> bool {
        self.text != self.original
    }
}
pub(super) struct Pair {
    pub map: TableMap,
    pub history: [EditStack; 2],
    pub cache: Cache,
    pub projection: Projection,
    /// A preserved pair whose replacement side sheet is still loading:
    /// (side, sheet index) to fetch before it can be compared.
    pub pending_side: Option<(usize, usize)>,
}
#[derive(Default, Clone)]
pub struct FileInfo {
    pub path: Option<PathBuf>,
    pub target: Option<PathBuf>,
    pub byte_len: u64,
    pub load_time: Duration,
    /// Disable editing（会话设置）：阻止该侧的一切改动。
    pub readonly: bool,
    /// 文件带只读属性：不阻止改动，保存时确认清除（`readonly_save`）。
    pub read_only_attr: bool,
    pub clipboard_dirty: bool,
    /// 磁盘变化检测的基准（见 `disk_watch`）。
    pub disk: crate::disk_watch::Tracked,
}
pub struct TableCompareView {
    pub(super) pair: Option<Pair>,
    pub(super) cached: HashMap<usize, Pair>,
    pub(super) active_pair: usize,
    pub(super) names: [Vec<String>; 2],
    pub(super) pairs: SheetPairs,
    pub(super) states: Vec<Option<Importance>>,
    pub(super) summaries: Vec<Option<[bc_engine_table::map::TableStatistics; 3]>>,
    pub files: [FileInfo; 2],
    /// 从应用收到比较参数到首个完整可交互帧的端到端耗时。
    pub(crate) startup_load_time: Option<Duration>,
    pub(super) options: [ReadOptions; 2],
    pub(super) default_rules: TableRules,
    pub(super) left_source: bool,
    pub(super) worker: Option<Worker>,
    pub(super) staged: Option<Staged>,
    pub(super) held_output: Option<Result<Output, bc_jobs::JobError>>,
    pub(super) scan: Option<Worker>,
    /// A completed scan attempt that failed; cleared by the next user action
    /// (cancel), so pending sheets never look Same and never busy-restart.
    pub(super) scan_failed: bool,
    pub(super) expected_rules: Option<TableRules>,
    pub(super) edited_at: Option<Instant>,
    pub(super) grid: GridState,
    pub(super) filter: Filter,
    pub(super) hide_same: bool,
    pub(super) show_details: bool,
    pub(super) show_info: bool,
    pub(super) show_thumbnail: bool,
    pub(super) show_toolbar: bool,
    pub(super) find: FindPanel,
    pub(super) settings: SettingsPanel,
    pub(super) editor: Option<CellEditor>,
    pub(super) dialog: Option<PathDialog>,
    pub(super) pending: Option<Pending>,
    /// 等待确认「保存到只读属性文件」的一侧。
    pub(super) readonly_save: Option<usize>,
    pub(super) action: Option<TableAction>,
    pub(super) message: String,
    /// 「Difference not found.」面板（状态栏上方）。
    pub(super) not_found: crate::chrome::message_panel::NotFoundPanel,
    /// Options › Next Difference（每帧 `ui()` 开头从偏好同步）。
    pub(super) next_diff: bc_session::prefs::NextDiffPrefs,
    pub(super) show_statistics: bool,
    pub(super) goto: [usize; 2],
    pub(super) align_with: Option<(usize, usize)>,
    pub(super) clipboard_side: Option<usize>,
    pub(super) paste_requested: bool,
    pub(super) focus_grid: Option<usize>,
    /// Sticky "grid owns the keyboard" intent: set on grid clicks, cleared by
    /// clicks outside the panes, Escape, or opening Find. egui's own focus
    /// cannot carry this: its arrow-key focus navigation would move focus off
    /// the pane after one press (and `set_focus_lock_filter` cannot be armed
    /// before the first frame of focus), freezing arrow navigation.
    pub(super) key_focus: bool,
    pub(super) menus: Vec<crate::chrome::menubar::MenuSpec>,
    pub(super) show_goto: bool,
    pub(super) path_edits: [String; 2],
    pub(super) path_sources: [Option<PathBuf>; 2],
    pub(super) labels: [super::chrome_ui::FileLabels; 2],
    /// Snapshot scenes reproduce the reference "path selected on open" state.
    pub(super) snapshot_select_paths: bool,
    /// 打开/切换工作表/换一侧文件后，比较首次就绪时自动落到第一个差异格
    /// （一次性；编辑过或光标已移动则作废）。
    pub(super) land_on_first_diff: bool,
    /// 等待回答的「File changed on disk, reload?」。
    pub(super) disk_prompt: Option<crate::disk_watch::DiskPrompt>,
    /// 待按磁盘重载的各侧（一次只跑一个单侧加载，否则后一个会取消前一个）。
    pub(super) disk_queue: Vec<usize>,
    /// 磁盘重载前的光标与滚动位置，全部重载完成后恢复。
    pub(super) disk_keep: Option<(Cursor, egui::Vec2)>,
}
impl TableCompareView {
    pub(super) fn blank() -> Self {
        Self {
            pair: None,
            cached: HashMap::new(),
            active_pair: 0,
            names: [Vec::new(), Vec::new()],
            pairs: Default::default(),
            states: Vec::new(),
            summaries: Vec::new(),
            files: Default::default(),
            startup_load_time: None,
            options: Default::default(),
            default_rules: Default::default(),
            left_source: true,
            worker: None,
            staged: None,
            held_output: None,
            scan: None,
            scan_failed: false,
            expected_rules: None,
            edited_at: None,
            grid: GridState {
                row_numbers: true,
                ..Default::default()
            },
            filter: Filter::All,
            hide_same: false,
            show_details: true,
            show_info: true,
            show_thumbnail: true,
            show_toolbar: true,
            find: Default::default(),
            settings: Default::default(),
            editor: None,
            dialog: None,
            pending: None,
            readonly_save: None,
            action: None,
            message: String::new(),
            not_found: Default::default(),
            next_diff: Default::default(),
            show_statistics: false,
            goto: [1, 1],
            align_with: None,
            clipboard_side: None,
            paste_requested: false,
            focus_grid: None,
            key_focus: false,
            menus: Vec::new(),
            show_goto: false,
            path_edits: Default::default(),
            path_sources: Default::default(),
            labels: Default::default(),
            snapshot_select_paths: false,
            land_on_first_diff: true,
            disk_prompt: None,
            disk_queue: Vec::new(),
            disk_keep: None,
        }
    }
    /// 空会话：两侧无文件、无比较；路径栏提交经 `Pending::Open` 逐侧暂存加载
    /// （一侧为空时按空表比较，与已打开会话换文件同一路径）。
    pub fn empty() -> Self {
        Self::blank()
    }
    /// 预填一侧文件（空会话拖入单个文件时）。
    pub fn open_path(&mut self, side: usize, path: PathBuf) {
        self.request(Pending::Open(side, path));
    }
    pub fn open(left: &Path, right: &Path) -> Result<Self, CoreError> {
        Self::open_with_registry(left, right, &super::formats::load_registry()?)
    }
    pub(crate) fn open_with_registry(
        left: &Path,
        right: &Path,
        registry: &bc_formats::registry::FormatRegistry,
    ) -> Result<Self, CoreError> {
        let mut view = Self::blank();
        for (side, path) in [left, right].iter().enumerate() {
            let metadata = std::fs::metadata(path)?;
            if !metadata.is_file() {
                return Err(CoreError::Invalid("Choose two files".into()));
            }
            view.files[side].path = Some((*path).into());
            view.files[side].read_only_attr = metadata.permissions().readonly();
            view.options[side] = super::formats::options(path, registry)?;
        }
        view.reload();
        Ok(view)
    }
    pub fn from_sheets(left: Sheet, right: Sheet, rules: TableRules) -> Self {
        Self::from_stores(
            bc_engine_table::SheetStore::Dense(left),
            bc_engine_table::SheetStore::Dense(right),
            rules,
        )
    }
    /// Store-bridged constructor: dense default path, or the experimental
    /// demand-backed stores when MATCHA_TABLE_CSV_LAZY loaded the sources.
    pub fn from_stores(
        left: bc_engine_table::SheetStore,
        right: bc_engine_table::SheetStore,
        rules: TableRules,
    ) -> Self {
        let mut view = Self::blank();
        view.names = [vec![left.name()], vec![right.name()]];
        view.pairs = SheetPairs(vec![bc_engine_table::sheets::SheetPair {
            left: Some(0),
            right: Some(0),
        }]);
        view.states = vec![None];
        view.summaries = vec![None];
        view.default_rules = rules.clone();
        let job = TableAlignJob {
            left: left.clone(),
            right: right.clone(),
            rules,
            overrides: Default::default(),
        };
        view.worker = Some(Worker::spawn(Box::new(AlignJob {
            job: Box::new(job),
            left,
            right,
        })));
        view
    }
    pub fn paths(&self) -> [Option<PathBuf>; 2] {
        [self.files[0].path.clone(), self.files[1].path.clone()]
    }
    pub fn is_dirty(&self) -> bool {
        self.editor.as_ref().is_some_and(CellEditor::changed)
            || self.files.iter().any(|f| f.clipboard_dirty)
            || self
                .pair
                .iter()
                .chain(self.cached.values())
                .any(|p| p.history.iter().any(EditStack::is_dirty))
    }
    pub fn is_ready(&self) -> bool {
        self.worker.is_none()
            && self.held_output.is_none()
            && self.edited_at.is_none()
            && self.pair.as_ref().is_some_and(|p| !p.map.is_stale())
    }
    pub(crate) fn set_startup_load_time(&mut self, duration: Duration) {
        self.startup_load_time = Some(duration);
    }
    pub fn row_count(&self) -> usize {
        self.pair.as_ref().map_or(0, |p| p.projection.len())
    }
    /// Statistics of the active pair (launch-perf fingerprinting).
    pub fn statistics(&self) -> Option<bc_engine_table::map::TableStatistics> {
        self.pair.as_ref().map(|p| p.cache.statistics)
    }
    pub fn top_row(&self, _height: f32) -> usize {
        (self.grid.scroll.y / ROW_HEIGHT).max(0.0) as usize
    }
    pub fn scroll_to_row(&mut self, row: usize) {
        self.grid.scroll.y = row.min(self.row_count().saturating_sub(1)) as f32 * ROW_HEIGHT;
    }
    pub fn scroll_to_column(&mut self, column: usize) {
        if let Some(d) = self.grid.columns.iter().position(|&c| c == column) {
            self.grid.scroll.x = self.grid.offsets[d];
        }
    }
    pub fn index_bytes(&self) -> usize {
        self.pair.as_ref().map_or(0, |p| {
            p.map.output().data.compact_row_bytes() + p.map.output().data.state_bytes()
        })
    }
    pub fn rows_drawn(&self) -> usize {
        self.grid.rows_drawn
    }
    pub fn cells_drawn(&self) -> usize {
        self.grid.cells_drawn
    }
    /// 关闭标签页：有未提交/未保存编辑时先弹确认，确认后产出 [`TableAction::Close`]。
    pub fn request_close(&mut self) {
        self.request(Pending::Close);
    }
    /// 确认框是否打开（标签页关闭/退出流程据此识别"取消"）。
    pub fn prompt_open(&self) -> bool {
        self.pending.is_some()
    }
    pub fn request_exit(&mut self) {
        self.request(Pending::Exit);
    }
    pub(super) fn cancel(&mut self) {
        self.align_with = None;
        self.cancel_comparison();
        drop(self.scan.take());
        // A user action is the retry path for a failed sheet scan.
        self.scan_failed = false;
    }
    pub(super) fn cancel_comparison(&mut self) {
        drop(self.worker.take());
        self.staged = None;
        self.held_output = None;
        self.edited_at = None;
        self.expected_rules = None;
    }
    pub(super) fn reload(&mut self) {
        self.cancel();
        // Staged: the running comparison, names and options stay until the
        // worker finishes; a failed reload keeps the previous session.
        let mut rules = self.default_rules.clone();
        rules.columns.0.clear();
        self.staged = Some(Staged::Reload);
        self.worker = Some(Worker::spawn(Box::new(LoadJob {
            paths: self.paths(),
            options: self.options.clone(),
            rules,
            pair: None,
            left_source: self.left_source,
            memory: [None, None],
            fixed_pairs: None,
        })));
        self.message = "Loading and comparing in background…".into();
        crate::perf::mark("view:reload-spawned");
    }
    pub(super) fn install(&mut self, prepared: Prepared) -> Result<(), CoreError> {
        let Prepared {
            left,
            right,
            output,
            cache,
        } = prepared;
        if self.pair.is_some() {
            self.install_aligned(output, cache)
        } else {
            let t = std::time::Instant::now();
            let mut map = TableMap::from_stores(left, right, output)?;
            map.set_deferred_edits(true);
            crate::perf::span("view:install-from-output", t);
            let t = std::time::Instant::now();
            let projection = cache.project(self.filter);
            crate::perf::span("view:install-project", t);
            self.pair = Some(Pair {
                map,
                history: [EditStack::new(), EditStack::new()],
                cache,
                projection,
                pending_side: None,
            });
            let t = std::time::Instant::now();
            self.finish_install();
            crate::perf::span("view:finish-install", t);
            Ok(())
        }
    }
    /// Publish a worker result into the live pair: revisions must match the
    /// current sheets (a single-side replacement swaps its sheet in first).
    pub(super) fn install_aligned(
        &mut self,
        output: bc_engine_table::map::TableAlignOutput,
        cache: Cache,
    ) -> Result<(), CoreError> {
        let pair = self
            .pair
            .as_mut()
            .ok_or_else(|| CoreError::Invalid("Table is loading".into()))?;
        if self
            .expected_rules
            .as_ref()
            .is_some_and(|r| *r != *pair.map.rules())
            || output.revisions
                != (
                    pair.map.left.borrow().revision(),
                    pair.map.right.borrow().revision(),
                )
        {
            return Err(CoreError::Invalid("stale table result discarded".into()));
        }
        // Auto column/key discovery resolves the exact requested draft on the worker.
        *pair.map.rules_mut() = output.rules.clone();
        pair.map.set_alignment(output)?;
        pair.cache = cache;
        pair.projection = pair.cache.project(self.filter);
        self.finish_install();
        Ok(())
    }
    fn finish_install(&mut self) {
        self.edited_at = None;
        self.expected_rules = None;
        self.refresh_grid();
        if let Some(p) = &self.pair {
            if self.active_pair < self.states.len() {
                self.states[self.active_pair] =
                    Some(p.map.output().data.importance(p.map.rules().layers, false));
            }
        }
        self.summaries.resize(self.states.len(), None);
        if let Some(p) = &self.pair {
            if self.active_pair < self.summaries.len() {
                self.summaries[self.active_pair] = Some(p.cache.summaries);
            }
        }
        self.message = "Comparison complete".into();
    }
    fn maybe_spawn_scan(&mut self) {
        // Never scan mid-transaction: a scan spawned with the outgoing
        // paths/pairing has no generation guard and could publish into the
        // committed structure by index.
        if self.staged.is_some() {
            return;
        }
        // Only pairs this ScanJob can publish for — non-active and not cached —
        // justify a scan; retained pending cached pairs must not loop the
        // scanner, and a failed scan waits for a user action (cancel clears it).
        let fillable =
            self.states.iter().enumerate().any(|(i, s)| {
                s.is_none() && i != self.active_pair && !self.cached.contains_key(&i)
            });
        if self.pairs.0.len() > 1 && self.scan.is_none() && !self.scan_failed && fillable {
            self.scan = Some(Worker::spawn(Box::new(ScanJob {
                paths: self.paths(),
                options: self.options.clone(),
                pairs: self.pairs.clone(),
                rules: self.default_rules.clone(),
            })));
        }
    }
    pub fn poll(&mut self) {
        // Do not move comparison coordinates underneath an uncommitted cell edit.
        if self.held_output.is_none() {
            if let Some(result) = self.worker.as_mut().and_then(Worker::poll) {
                self.worker = None;
                self.held_output = Some(result);
                crate::perf::mark("view:worker-finished");
            }
        }
        let result = if self.editor.is_none() {
            self.held_output.take()
        } else {
            None
        };
        if let Some(result) = result {
            self.worker = None;
            match result {
                Ok(Output::Loaded(loaded)) => {
                    let loaded = *loaded;
                    let staged = self.staged.take();
                    // 载入了哪几侧的磁盘文件：它们的磁盘基准随之更新。
                    let from_disk: Vec<usize> = match &staged {
                        Some(Staged::Open(s, ..)) => vec![*s],
                        Some(Staged::PairSide(_)) => Vec::new(),
                        _ => vec![0, 1],
                    };
                    // Open commits its own names/pairs and re-hangs cached pairs;
                    // the other full replacements reset the whole structure here.
                    let full = matches!(staged, Some(Staged::Reload | Staged::Settings(_)))
                        || (staged.is_none() && self.names[0].is_empty());
                    if full {
                        self.names = loaded.names.clone();
                        self.pairs = loaded.pairs.clone();
                        self.states = vec![None; self.pairs.0.len()];
                        self.summaries = vec![None; self.pairs.0.len()];
                        self.cached.clear();
                        self.grid.scroll = egui::Vec2::ZERO;
                        self.grid.details_scroll_x = 0.0;
                        self.grid.clear_details_widths();
                    }
                    match staged {
                        Some(Staged::PairSide(s)) => {
                            // Visiting a preserved pair whose replacement side
                            // sheet just arrived: swap it in and realign.
                            let super::worker::Prepared {
                                left,
                                right,
                                output,
                                cache,
                            } = loaded.prepared;
                            if self.pair.is_some() {
                                {
                                    let p = self.pair.as_mut().unwrap();
                                    p.map.replace_store(
                                        super::commands::side(s),
                                        if s == 0 { left } else { right },
                                    );
                                }
                                match self.install_aligned(output, cache) {
                                    Ok(()) => {
                                        // Only a successful publish clears the
                                        // flag; failure keeps it for retry.
                                        if let Some(p) = &mut self.pair {
                                            p.pending_side = None;
                                        }
                                    }
                                    Err(e) => self.message = e.to_string(),
                                }
                            } else if let Err(e) = self.install(super::worker::Prepared {
                                left,
                                right,
                                output,
                                cache,
                            }) {
                                self.message = e.to_string();
                            }
                        }
                        Some(Staged::Open(s, path, preserve, options)) => {
                            self.commit_open_side(s, path, preserve, options, loaded);
                        }
                        Some(Staged::Settings(draft)) => {
                            self.default_rules = draft.rules.clone();
                            self.default_rules.left_is_source = draft.left_source;
                            self.options = draft.options;
                            self.left_source = draft.left_source;
                            for s in 0..2 {
                                self.files[s].readonly = draft.readonly[s];
                                self.files[s].path = (!draft.paths[s].is_empty())
                                    .then(|| draft.paths[s].clone().into());
                                self.files[s].target = None;
                                self.files[s].clipboard_dirty = false;
                                self.files[s].byte_len = loaded.bytes[s];
                                self.files[s].load_time = loaded.times[s];
                            }
                            self.pair = None;
                            // The worker resolved the active pair exactly (the
                            // fixed manual pairing or a re-derived pairing for
                            // changed sources); always publish it.
                            self.active_pair =
                                loaded.active.min(self.pairs.0.len().saturating_sub(1));
                            if let Err(e) = self.install(loaded.prepared) {
                                self.message = e.to_string();
                            }
                        }
                        other => {
                            if matches!(other, Some(Staged::Reload)) {
                                self.pair = None;
                                self.active_pair = 0;
                                self.default_rules.columns.0.clear();
                            }
                            for s in 0..2 {
                                self.files[s].byte_len = loaded.bytes[s];
                                self.files[s].load_time = loaded.times[s];
                            }
                            if let Err(e) = self.install(loaded.prepared) {
                                self.message = e.to_string();
                            }
                        }
                    }
                    for s in from_disk {
                        let path = self.files[s].path.clone();
                        self.files[s].disk.reset(path.as_deref());
                    }
                }
                Ok(Output::Aligned(prepared)) => {
                    if let Err(e) = self.install(*prepared) {
                        self.message = e.to_string();
                    }
                }
                Ok(Output::Projected(cache, revisions, rules, fit_all)) => {
                    if let Some(p) = &mut self.pair {
                        if revisions
                            == (
                                p.map.left.borrow().revision(),
                                p.map.right.borrow().revision(),
                            )
                            && rules == *p.map.rules()
                        {
                            p.cache = *cache;
                            if fit_all {
                                self.grid.widths = p.cache.widths.clone();
                                self.grid.details_widths.clear();
                            }
                            p.projection = p.cache.project(self.filter);
                        }
                    }
                    self.refresh_grid();
                }
                Ok(Output::Scanned(_)) => {}
                Err(bc_jobs::JobError::Cancelled) => {
                    self.staged = None;
                }
                Err(e) => {
                    self.message = e.to_string();
                    self.edited_at = None;
                    // A failed staged load keeps the previous session untouched.
                    self.staged = None;
                    self.land_on_first_diff = false;
                }
            }
        }
        self.continue_disk_reload();
        if self.land_on_first_diff
            && self.disk_keep.is_none()
            && self.editor.is_none()
            && self.is_ready()
        {
            self.land_on_first_diff = false;
            if self.grid.cursor == Cursor::default() {
                if let Some(cursor) = self.first_difference() {
                    self.goto_cell(cursor);
                }
            }
        }
        self.maybe_spawn_scan();
        if let Some(result) = self.scan.as_mut().and_then(Worker::poll) {
            self.scan = None;
            match result {
                Ok(Output::Scanned(states)) => {
                    for (i, state) in states.into_iter().enumerate() {
                        if i != self.active_pair
                            && !self.cached.contains_key(&i)
                            && i < self.states.len()
                        {
                            self.states[i] = Some(
                                state[super::cache::layer_index(self.default_rules.layers)]
                                    .importance(),
                            );
                            self.summaries.resize(self.states.len(), None);
                            self.summaries[i] = Some(state);
                        }
                    }
                }
                Ok(_) => {}
                Err(bc_jobs::JobError::Cancelled) => {}
                Err(e) => {
                    // Honest pending dots plus an explicit message; the next
                    // user action (tab switch/Reload/…) allows the retry.
                    self.scan_failed = true;
                    self.message =
                        format!("Sheet scan failed: {e}; switch sheets or Reload to retry");
                }
            }
        }
        if self.worker.is_none()
            && self.editor.is_none()
            && self.held_output.is_none()
            && self
                .edited_at
                .is_some_and(|t| t.elapsed() >= Duration::from_millis(350))
        {
            if let Some(p) = &self.pair {
                self.expected_rules = Some(p.map.rules().clone());
                self.worker = Some(Worker::spawn(Box::new(AlignJob {
                    job: Box::new(TableRealignJob::from_map(&p.map)),
                    left: p.map.left.borrow().clone(),
                    right: p.map.right.borrow().clone(),
                })));
            }
        }
    }
    /// 第一个差异行的第一个改动格（与 Next Difference 同口径）；整行都相同时
    /// （如只有行序差异）落在首个可见列。
    pub(super) fn first_difference(&self) -> Option<Cursor> {
        let p = self.pair.as_ref()?;
        let row = *p.cache.diff_rows.first()?;
        let column = (0..p.map.column_count())
            .find(|&c| {
                p.map
                    .cell_importance(row, c)
                    .is_some_and(|i| i != bc_engine_table::compare::Importance::Same)
            })
            .or_else(|| self.grid.columns.first().copied())
            .unwrap_or(0);
        Some(Cursor { row, column })
    }
    pub(super) fn edited(&mut self) {
        self.land_on_first_diff = false;
        self.align_with = None;
        if let Some(w) = &self.worker {
            w.cancel();
        }
        self.edited_at = Some(Instant::now());
        self.find.last = None;
        if let Some(p) = &mut self.pair {
            let rows = p
                .map
                .left
                .borrow()
                .row_count()
                .max(p.map.right.borrow().row_count());
            p.projection = Projection::build(rows, &[], DisplayFilter::All, 0, &[]);
            self.grid
                .rebuild_columns(p.map.rules().columns.0.len(), &[], false);
        }
        self.message = "Edited — background realignment pending".into();
    }
    /// (Re)start the background load of the active pair's pending replacement
    /// side sheet. Shared by select_sheet, Swap, Recompare and projection so a
    /// placeholder is never compared or reported as ready.
    pub(super) fn load_pending_pair(&mut self) {
        let Some((s, _sheet)) = self.pair.as_ref().and_then(|p| p.pending_side) else {
            return;
        };
        let index = self.active_pair;
        let p = self.pair.as_ref().unwrap();
        let other = 1 - s;
        let mut memory = [None, None];
        memory[other] = Some(super::worker::MemorySheet {
            sheet: if other == 0 {
                p.map.left.borrow().clone()
            } else {
                p.map.right.borrow().clone()
            },
            names: self.names[other].clone(),
            index: if other == 0 {
                self.pairs.0[index].left
            } else {
                self.pairs.0[index].right
            }
            .unwrap_or(0),
        });
        let mut rules = self.default_rules.clone();
        rules.columns.0.clear();
        self.staged = Some(Staged::PairSide(s));
        self.worker = Some(Worker::spawn(Box::new(LoadJob {
            paths: self.paths(),
            options: self.options.clone(),
            rules,
            pair: Some(self.pairs.0[index].clone()),
            left_source: self.left_source,
            memory,
            fixed_pairs: Some(self.pairs.clone()),
        })));
        self.message = "Loading the replaced side's sheet…".into();
    }
    /// 键列标注：自动/手动推断结果带比较列名，如 `id（自动）`；无表头行的
    /// 侧退化为 Excel 列字母（与网格表头一致）。
    pub(super) fn keys_description(&self) -> String {
        let Some(p) = &self.pair else {
            return String::new();
        };
        let rules = p.map.rules();
        let label = rules.keys.label();
        let name_of = |side: usize, i: Option<usize>, c: usize| -> Option<String> {
            let sheet = if side == 0 {
                p.map.left.borrow()
            } else {
                p.map.right.borrow()
            };
            i.map(|i| {
                if bc_engine_table::TableData::headers(&*sheet).is_some() {
                    sheet.column_name(i)
                } else {
                    super::grid::column_letter(c)
                }
            })
        };
        match &rules.keys {
            bc_engine_table::rules::KeySelection::Automatic { .. }
            | bc_engine_table::rules::KeySelection::Manual(_) => {
                let names = rules
                    .key_columns()
                    .iter()
                    .map(|&c| {
                        let column = &rules.columns.0[c];
                        name_of(0, column.left, c)
                            .or_else(|| name_of(1, column.right, c))
                            .unwrap_or_else(|| format!("Column {}", c + 1))
                    })
                    .collect::<Vec<_>>()
                    .join("+");
                if names.is_empty() {
                    label.into()
                } else {
                    format!("{names}（{label}）")
                }
            }
            _ => label.into(),
        }
    }
    pub(super) fn recompare(&mut self) {
        self.cancel();
        if self.pair.as_ref().is_some_and(|p| p.pending_side.is_some()) {
            // A pending placeholder is never compared: restart the side load.
            self.load_pending_pair();
            return;
        }
        if let Some(p) = &self.pair {
            self.expected_rules = Some(p.map.rules().clone());
            self.worker = Some(Worker::spawn(Box::new(AlignJob {
                job: Box::new(TableAlignJob::from_map(&p.map)),
                left: p.map.left.borrow().clone(),
                right: p.map.right.borrow().clone(),
            })));
        }
    }
    pub(super) fn refresh_grid(&mut self) {
        if let Some(p) = &mut self.pair {
            if self.grid.widths.len() != p.cache.widths.len() {
                self.grid.widths = p.cache.widths.clone();
                self.grid.details_widths.clear();
            }
            self.grid.rebuild_columns(
                p.map.rules().columns.0.len(),
                &p.cache.different_columns,
                self.hide_same,
            );
            self.grid.cursor.row = self.grid.cursor.row.min(p.cache.total.saturating_sub(1));
            self.grid.cursor.column = self
                .grid
                .cursor
                .column
                .min(p.map.column_count().saturating_sub(1));
        }
    }
    pub(super) fn project(&mut self) {
        self.project_with_fit(false);
    }
    pub(super) fn project_with_fit(&mut self, fit_all: bool) {
        // Sheet scans return raw statistics for all three layers. A display-only
        // change must not cancel them and leave unvisited sheet tabs pending.
        self.cancel_comparison();
        if let Some(p) = &self.pair {
            let rules = p.map.rules().clone();
            self.default_rules.layers = rules.layers;
            self.default_rules.ignore_unimportant = rules.ignore_unimportant;
            for (i, summary) in self.summaries.iter().enumerate() {
                if let Some(summary) = summary {
                    self.states[i] =
                        Some(summary[super::cache::layer_index(rules.layers)].importance());
                }
            }
            for (&i, p) in &self.cached {
                p.map.rules_mut().layers = rules.layers;
                p.map.rules_mut().ignore_unimportant = rules.ignore_unimportant;
                // A stale or still-loading pair keeps its pending dot; never
                // publish a state computed from an outdated snapshot.
                if i < self.states.len() && !p.map.is_stale() && p.pending_side.is_none() {
                    self.states[i] = Some(p.map.output().data.importance(rules.layers, false));
                }
            }
            if self.active_pair < self.states.len() && p.pending_side.is_none() {
                self.states[self.active_pair] =
                    Some(p.map.output().data.importance(rules.layers, false));
            }
            if p.pending_side.is_some() {
                // A display-layer change does not compare a placeholder; the
                // replacement side load restarts with the updated rules.
                self.load_pending_pair();
                return;
            }
            if p.map.is_stale() {
                self.recompare();
                return;
            }
            let mut output = p.map.output();
            output.rules = rules;
            self.worker = Some(Worker::spawn(Box::new(ProjectJob {
                fit_all,
                output,
                left: p.map.left.borrow().clone(),
                right: p.map.right.borrow().clone(),
            })));
        }
    }
    pub(super) fn select_sheet(&mut self, index: usize) {
        if index == self.active_pair || index >= self.pairs.0.len() {
            return;
        }
        self.cancel();
        if let Some(p) = self.pair.take() {
            self.cached.insert(self.active_pair, p);
        }
        self.active_pair = index;
        self.land_on_first_diff = true;
        self.grid = GridState {
            row_numbers: self.grid.row_numbers,
            whitespace: self.grid.whitespace,
            stacked: self.grid.stacked,
            ..Default::default()
        };
        if let Some(p) = self.cached.remove(&index) {
            let pending = p.pending_side;
            self.pair = Some(p);
            self.refresh_grid();
            if pending.is_some() {
                // A preserved pair whose replacement side sheet has not loaded
                // yet: fetch it in the background, then replace + realign.
                self.load_pending_pair();
            } else if self.pair.as_ref().is_some_and(|p| p.map.is_stale()) {
                self.recompare();
            } else {
                self.project();
            }
        } else {
            let mut rules = self.default_rules.clone();
            rules.columns.0.clear();
            rules.keys = bc_engine_table::rules::KeySelection::Automatic {
                columns: Vec::new(),
                score: 0.0,
            };
            self.worker = Some(Worker::spawn(Box::new(LoadJob {
                paths: self.paths(),
                options: self.options.clone(),
                rules,
                pair: Some(self.pairs.0[index].clone()),
                left_source: self.left_source,
                memory: [None, None],
                // The current pairing (possibly manually arranged) is the
                // source of truth for tab indices; never re-derive it here.
                fixed_pairs: Some(self.pairs.clone()),
            })));
        }
    }
    pub(super) fn goto_cell(&mut self, mut cursor: Cursor) {
        if let Some(pair) = &mut self.pair {
            let stale = pair.map.is_stale();
            let count = if stale {
                pair.map
                    .left
                    .borrow()
                    .row_count()
                    .max(pair.map.right.borrow().row_count())
            } else {
                pair.cache.total
            };
            if count == 0 {
                self.message = "Table has no rows".into();
                return;
            }
            let columns = pair.map.rules().columns.0.len();
            cursor.row = cursor.row.min(count - 1);
            cursor.column = cursor.column.min(columns.saturating_sub(1));
            let display = pair.projection.display_for(cursor.row);
            if super::cache::projected(&pair.projection, display) != Some(cursor.row) {
                self.filter = Filter::All;
                pair.projection = if stale {
                    Projection::build(count, &[], DisplayFilter::All, 0, &[])
                } else {
                    pair.cache.project(self.filter)
                };
            }
            if self.hide_same && !self.grid.columns.contains(&cursor.column) {
                self.hide_same = false;
                self.grid.rebuild_columns(columns, &[], false);
            }
            self.grid.cursor = cursor;
            self.grid.anchor = None;
            self.grid.scroll.y = pair.projection.display_for(cursor.row) as f32 * ROW_HEIGHT;
            if let Some(d) = self.grid.columns.iter().position(|&c| c == cursor.column) {
                self.grid.scroll.x = self.grid.offsets[d];
            }
            self.message = format!("Row {}, column {}", cursor.row + 1, cursor.column + 1);
        }
    }
    pub(super) fn go_to(&mut self) {
        if !self.is_ready() || self.editor.is_some() {
            self.message = "Wait for comparison / finish editing before Go To".into();
            return;
        }
        let pair = self.pair.as_ref().unwrap();
        let (rows, columns) = (pair.map.row_count(), pair.map.column_count());
        if rows == 0 || columns == 0 {
            self.message = "Table has no cells".into();
            return;
        }
        let cursor = Cursor {
            row: self.goto[0].saturating_sub(1).min(rows - 1),
            column: self.goto[1].saturating_sub(1).min(columns - 1),
        };
        self.goto_cell(cursor);
        self.goto = [cursor.row + 1, cursor.column + 1];
        self.focus_grid = Some(self.grid.active);
    }
    pub(super) fn settings_open(&mut self) {
        if let Some(pair) = &self.pair {
            self.settings.draft = Some(Draft {
                rules: pair.map.rules().clone(),
                options: self.options.clone(),
                pairs: self.pairs.clone(),
                paths: self
                    .paths()
                    .map(|p| p.map_or(String::new(), |p| p.display().to_string())),
                readonly: [self.files[0].readonly, self.files[1].readonly],
                left_source: self.left_source,
            });
            self.settings.open = true;
        }
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, prefs: &mut Prefs) -> Option<TableAction> {
        self.poll();
        let ctx = ui.ctx().clone();
        self.refresh_labels();
        if self.worker.is_some() || self.scan.is_some() || self.edited_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        let blocked = self.pending.is_some() || self.dialog.is_some() || self.editor.is_some();
        if blocked {
            ui.disable();
        }
        self.restore_grid_focus(&ctx);
        self.next_diff = prefs.next_diff;
        self.not_found.begin_frame(&ctx);
        if !blocked && !self.settings.open {
            self.shortcuts(&ctx, prefs);
        }
        self.keyboard(&ctx, prefs);
        ui.spacing_mut().item_spacing.y = 0.0;
        self.chrome_top(ui, prefs);
        if let Some(action) = self.find.ui(ui) {
            if let Err(e) = self.find_action(action) {
                self.message = e.to_string();
            }
        }
        if self.editor.is_none() && self.pending.is_none() {
            let key_hint = self.keys_description();
            if let Some(draft) = self.settings.ui(&ctx, &self.names, &key_hint) {
                self.request(Pending::Settings(Box::new(draft)));
            }
        }
        self.goto_window(&ctx);
        self.grid.rows_drawn = 0;
        self.grid.cells_drawn = 0;
        self.grid.edit_target = self.editor.as_ref().map(|e| (e.side, e.display));
        self.grid.edit_rect = None;
        // Mouse wheel over the grid scrolls immediately (egui's wheel
        // smoothing reads as lag on Windows Line-unit notches); gated like
        // `keyboard` on modal/editor state.
        grid::wheel(
            &ctx,
            &mut self.grid,
            self.editor.is_none() && self.pending.is_none() && self.dialog.is_none(),
        );
        // Reference layout below the toolbar: 52 px thumbnail column, two
        // panes (path bar 26 + info 27 + header/grid + pane status 19), the
        // 81 px details strip and the 25 px status bar.
        let available = ui.available_rect_before_wrap();
        let status = egui::Rect::from_min_max(
            egui::pos2(available.left(), available.bottom() - 25.0),
            available.max,
        );
        // Workbooks with several sheets: a tab strip between the grids and the
        // status bar (single-sheet sources such as CSV show none).
        let sheet_strip = if self.pairs.0.len() > 1 {
            crate::chrome::sheet_tabs::HEIGHT
        } else {
            0.0
        };
        // 「Difference not found.」面板紧贴状态栏上方，其余区域上移让出高度。
        let notice = egui::Rect::from_min_max(
            egui::pos2(available.left(), status.top() - self.not_found.height()),
            egui::pos2(available.right(), status.top()),
        );
        let tabs_rect = egui::Rect::from_min_max(
            egui::pos2(available.left(), notice.top() - sheet_strip),
            egui::pos2(available.right(), notice.top()),
        );
        let thumb = if self.show_thumbnail { 52.0 } else { 0.0 };
        let details_height = if self.show_details && self.pair.is_some() {
            super::details::HEIGHT
        } else {
            0.0
        };
        let details = egui::Rect::from_min_max(
            egui::pos2(available.left() + thumb, tabs_rect.top() - details_height),
            egui::pos2(available.right(), tabs_rect.top()),
        );
        if sheet_strip > 0.0 {
            let tab_states = self
                .states
                .iter()
                .map(|s| s.map(|s| s.projected(self.default_rules.ignore_unimportant)))
                .collect::<Vec<_>>();
            if let Some(index) = super::sheet_tabs::ui(
                ui,
                tabs_rect,
                &self.names,
                &self.pairs,
                &tab_states,
                self.active_pair,
                &prefs.colors,
            ) {
                self.select_sheet(index);
            }
        }
        let body =
            egui::Rect::from_min_max(available.min, egui::pos2(available.right(), details.top()));
        let panes = egui::Rect::from_min_max(body.min + egui::vec2(thumb, 0.0), body.max);
        let mut grid_action = None;
        let mut menu_owners: Vec<(usize, egui::Response)> = Vec::with_capacity(2);
        let mut nav_target = None;
        if let Some(p) = &self.pair {
            if self.show_thumbnail {
                nav_target = super::details::thumbnail(
                    ui,
                    egui::Rect::from_min_max(body.min, egui::pos2(panes.left(), body.bottom())),
                    &p.cache.bins,
                    p.cache.total,
                    self.grid.visible.clone(),
                    &prefs.colors,
                );
            }
        }
        let width = TABLE_SPLIT_X.first(panes.width());
        let half = TABLE_SPLIT_Y.first(panes.height() - 4.0);
        for s in 0..2 {
            let rect = if self.grid.stacked {
                if s == 0 {
                    egui::Rect::from_min_size(panes.min, egui::vec2(panes.width(), half))
                } else {
                    egui::Rect::from_min_max(panes.min + egui::vec2(0.0, half + 4.0), panes.max)
                }
            } else if s == 0 {
                egui::Rect::from_min_size(panes.min, egui::vec2(width, panes.height()))
            } else {
                egui::Rect::from_min_max(panes.min + egui::vec2(width + 4.0, 0.0), panes.max)
            };
            let header = if self.show_info { 53.0 } else { 0.0 };
            if self.show_info {
                self.file_header(ui, rect, s, prefs);
            }
            let pane_status =
                egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 19.0), rect.max);
            let grid_rect = egui::Rect::from_min_max(
                rect.min + egui::vec2(0.0, header),
                egui::pos2(rect.right(), pane_status.top()),
            );
            if let Some(p) = &self.pair {
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .id_salt(("table-pane", s))
                        .max_rect(grid_rect),
                    |ui| {
                        ui.set_clip_rect(grid_rect.intersect(ui.clip_rect()));
                        let (a, response) = grid::pane(
                            ui,
                            grid_rect,
                            &p.map,
                            &p.projection,
                            &mut self.grid,
                            s,
                            &p.cache.different_columns,
                            &prefs.colors,
                        );
                        if a.is_some() {
                            grid_action = a;
                        }
                        menu_owners.push((s, response));
                    },
                );
            } else if s == 0 && (self.worker.is_some() || self.paths() != [None, None]) {
                // 空会话（两侧都未选文件、也没有在加载）保持空白窗格。
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(grid_rect.shrink(8.0)),
                    |ui| {
                        if self.worker.is_none() {
                            // Initial load failed: show the error with an explicit
                            // retry entry instead of spinning forever.
                            ui.label(format!("Load failed: {}", self.message));
                            if crate::chrome::widgets::button(ui, "Retry load").clicked() {
                                self.reload();
                            }
                        } else {
                            ui.spinner();
                            ui.label("Loading table sources on worker…");
                        }
                    },
                );
            }
            self.pane_status(ui, pane_status, s);
        }
        let mut details_action = None;
        if details_height > 0.0 {
            if let Some(p) = &self.pair {
                let (action, rows) = super::details::ui(
                    ui,
                    details,
                    &p.map,
                    &mut self.grid,
                    &p.cache.different_columns,
                    &prefs.colors,
                );
                details_action = action;
                let [left, right] = rows;
                menu_owners.push((0, left));
                menu_owners.push((1, right));
            }
        }
        self.not_found.paint(ui, notice);
        self.status_bar(ui, status);
        ui.allocate_rect(available, egui::Sense::hover());
        // 窗格分隔线（4 px 缝中央）：并排左右拖、上下布局上下拖；位置持久化，双击复位。
        if self.grid.stacked {
            crate::chrome::splitter::horizontal_line(
                ui,
                &TABLE_SPLIT_Y,
                "table",
                panes.top() + half + 2.0,
                panes.x_range(),
                egui::Rangef::new(panes.top(), panes.bottom() - 4.0),
            );
        } else {
            crate::chrome::splitter::vertical_line(
                ui,
                &TABLE_SPLIT_X,
                "table",
                panes.left() + width + 2.0,
                panes.y_range(),
                panes.x_range(),
            );
        }
        if let Some(row) = nav_target {
            self.goto_cell(Cursor {
                row,
                column: self.grid.cursor.column,
            });
        }
        if let Some(action) = grid_action {
            self.grid_action(action);
        }
        // Text Details clicks act like the same click in the pane above: the
        // keyboard goes to that side's grid, which scrolls the cell into view.
        if let Some(action) = details_action {
            let side = match action {
                GridAction::Select(s, ..) | GridAction::Edit(s, _) | GridAction::Context(s, _) => s,
            };
            self.grid_action(action);
            self.focus_grid = Some(side);
            self.ensure_cursor_visible();
        }
        // 网格右键菜单（参考 table-context）：作用于被点击的窗格与选区。
        for (s, owner) in menu_owners {
            if let Some(action) =
                crate::chrome::popup::context_menu(&owner, || self.context_items(s))
            {
                self.grid.active = s;
                self.focus_grid = Some(s);
                self.command(&action, &ctx, prefs);
            }
        }
        self.dialogs(&ctx, prefs);
        self.restore_grid_focus(&ctx);
        // A drop while a confirmation, dialog, cell editor or the settings
        // draft is open would overwrite that pending state; ignore it.
        if let Some((side, path)) = crate::chrome::drop::dropped_on(
            &ctx,
            crate::chrome::drop::panes(&self.grid.pane_rects),
            self.grid.active,
        )
        .filter(|_| !blocked && !self.settings.open)
        {
            self.request(Pending::Open(side, path));
        }
        self.action.take()
    }
    /// Snapshot scenes: the reference shows the header row as data with
    /// lettered columns and aligns rows without a key column. The GUI worker
    /// already defaults to that lettered/data look (only an explicit "Column
    /// names" setting promotes row 0); snapshots pin it explicitly, while
    /// inferred keys remain Matcha's own default outside snapshots.
    pub fn snapshot_options(&mut self) {
        for options in &mut self.options {
            options.header = Some(bc_formats::model::HeaderMode::Data);
        }
        // Reference rows pair positionally (no inferred key column).
        self.default_rules.keys = bc_engine_table::rules::KeySelection::Manual(Vec::new());
        self.default_rules.strategy = bc_core::align::AlignStrategy::None;
        self.reload();
    }
    /// Deterministic state of the table snapshot scenes.
    pub fn snapshot_preset(&mut self, scene: &str) {
        self.scroll_to_row(0);
        self.grid.active = 0;
        self.grid.anchor = None;
        if scene == "table-cursor-on-diff" {
            // Reference operation: click the left grid's differing cell (C3).
            self.grid.cursor = Cursor { row: 2, column: 2 };
            self.grid.selection_visible = true;
        } else {
            self.grid.cursor = Cursor::default();
            self.snapshot_select_paths = true;
        }
        if scene == "dlg-table-session-settings" {
            self.settings_open();
            self.settings.placement = Some(crate::chrome::dialog::Placement::ClientOnly);
        }
    }
    fn restore_grid_focus(&mut self, ctx: &egui::Context) {
        if self.editor.is_none() && self.pending.is_none() && self.dialog.is_none() {
            if let Some(side) = self.focus_grid.take() {
                ctx.memory_mut(|m| m.request_focus(egui::Id::unique(("table_grid_focus", side))));
                // Every "focus the grid" flow (go-to, navigate, sort, edit
                // commit/cancel, ...) also hands it the keyboard.
                self.key_focus = true;
            }
        }
    }
}
impl TableCompareView {
    /// 某侧是否有未保存编辑（单元格草稿、剪贴板内容、任一工作表对的编辑历史）。
    fn side_dirty(&self, s: usize) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|e| e.side == s && e.changed())
            || self.files[s].clipboard_dirty
            || self
                .pair
                .iter()
                .chain(self.cached.values())
                .any(|p| p.history[s].is_dirty())
    }
    /// 推进磁盘重载队列：一次一个单侧加载；全部完成且比较就绪后恢复位置。
    pub(super) fn continue_disk_reload(&mut self) {
        if self.staged.is_some() || self.held_output.is_some() {
            return;
        }
        if !self.disk_queue.is_empty() {
            let s = self.disk_queue.remove(0);
            if let Some(path) = self.files[s].path.clone() {
                self.editor = None;
                self.perform(Pending::Open(s, path));
            }
            return;
        }
        if self.disk_keep.is_some() && self.editor.is_none() && self.is_ready() {
            let (cursor, scroll) = self.disk_keep.take().unwrap();
            self.land_on_first_diff = false;
            self.goto_cell(cursor);
            let last = self.row_count().saturating_sub(1) as f32 * ROW_HEIGHT;
            self.grid.scroll = egui::vec2(scroll.x, scroll.y.min(last));
        }
    }
}
impl crate::disk_watch::DiskTracked for TableCompareView {
    fn disk_sides(&self) -> Vec<crate::disk_watch::TrackedSide> {
        // 加载中（含排队的磁盘重载）不检查，免得与正在进行的加载交错。
        if self.staged.is_some() || !self.disk_queue.is_empty() {
            return Vec::new();
        }
        (0..2)
            .filter_map(|s| {
                Some(crate::disk_watch::TrackedSide {
                    side: s,
                    path: self.files[s].path.clone()?,
                    dirty: self.side_dirty(s),
                })
            })
            .collect()
    }
    fn disk_state(&mut self, side: usize) -> &mut crate::disk_watch::Tracked {
        &mut self.files[side].disk
    }
    fn disk_prompt(&mut self) -> &mut Option<crate::disk_watch::DiskPrompt> {
        &mut self.disk_prompt
    }
    fn disk_reload(&mut self, side: usize) -> Result<(), String> {
        if self.files[side].path.is_none() {
            return Err("no source file to reload".into());
        }
        if self.disk_keep.is_none() {
            self.disk_keep = Some((self.grid.cursor, self.grid.scroll));
        }
        if !self.disk_queue.contains(&side) {
            self.disk_queue.push(side);
        }
        self.continue_disk_reload();
        Ok(())
    }
    fn disk_message(&mut self, message: String) {
        self.message = message;
    }
}
