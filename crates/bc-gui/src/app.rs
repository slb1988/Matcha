//! 应用接线：标签页容器（每页一个 View）与各视图 action 分支——文本、表格、
//! 文件夹比较与文件夹同步。只有活动页绘制；关闭/退出经各视图自己的保存确认。
#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
use crate::{
    bench::{BenchState, Step},
    bench_dir::DirBench,
    chrome::{
        icons::Icon,
        tabstrip::{self, CloseGroup, TabEvent, TabSpec},
    },
    dir_view::DirCompareView,
    hex::{HexAction, HexCompareView},
    home::{HomeAction, HomeView, SessionKind},
    merge::{MergeAction, MergeView},
    remote::{Completion, Outcome, RemoteInbox, RemoteOpen},
    sync_view::SyncView,
    table::{TableAction, TableCompareView},
    table_merge::TableMergeView,
    text::{TextCompareView, ViewAction},
    LaunchOptions,
};
use bc_session::prefs::Prefs;
use eframe::egui;
use std::{path::PathBuf, time::Instant};

pub enum View {
    Home(HomeView),
    TextCompare(Box<TextCompareView>),
    TableCompare(Box<TableCompareView>),
    HexCompare(Box<HexCompareView>),
    FolderCompare(Box<DirCompareView>),
    FolderSync(Box<SyncView>),
    TextMerge(Box<MergeView>),
    TableMerge(Box<TableMergeView>),
}
impl View {
    fn kind(&self) -> &'static str {
        match self {
            View::Home(_) => "Home",
            View::TextCompare(_) => "Text Compare",
            View::TableCompare(_) => "Table Compare",
            View::HexCompare(_) => "Hex Compare",
            View::FolderCompare(_) => "Folder Compare",
            View::FolderSync(_) => "Folder Sync",
            View::TextMerge(_) => "Text Merge",
            View::TableMerge(_) => "Table Merge",
        }
    }
    /// 会话结果码：合并页为 0 / 14 / 101（见 `MergeView::result_code`），其余恒为 0。
    fn result_code(&self) -> i32 {
        match self {
            View::TextMerge(v) => v.result_code(),
            View::TableMerge(v) => v.result_code(),
            _ => 0,
        }
    }
    fn is_load_time_ready(&self) -> bool {
        match self {
            View::TextCompare(v) => v.is_ready(),
            View::TableCompare(v) => v.is_ready(),
            View::HexCompare(v) => v.is_ready(),
            _ => false,
        }
    }
    fn set_startup_load_time(&mut self, duration: std::time::Duration) {
        match self {
            View::TextCompare(v) => v.set_startup_load_time(duration),
            View::TableCompare(v) => v.set_startup_load_time(duration),
            View::HexCompare(v) => v.set_startup_load_time(duration),
            _ => {}
        }
    }
    fn icon(&self) -> Icon {
        match self {
            View::Home(_) => Icon::Home,
            View::TextCompare(_) => Icon::File,
            View::TableCompare(_) => Icon::Structure,
            View::HexCompare(_) => Icon::File,
            View::FolderCompare(_) => Icon::Folder,
            View::FolderSync(_) => Icon::Sync,
            View::TextMerge(_) => Icon::Files,
            View::TableMerge(_) => Icon::Structure,
        }
    }
    /// 两侧显示名（文件名，无文件名时用整条路径）；空会话两侧皆为 None。
    fn side_names(&self) -> [Option<String>; 2] {
        fn name(path: &std::path::Path) -> String {
            path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        }
        let texts = |texts: [String; 2]| {
            texts.map(|t| (!t.trim().is_empty()).then(|| name(std::path::Path::new(t.trim()))))
        };
        match self {
            View::Home(_) => [None, None],
            View::TextCompare(v) => v.paths().map(|p| p.as_deref().map(name)),
            View::TableCompare(v) => v.paths().map(|p| p.as_deref().map(name)),
            View::HexCompare(v) => v.paths().map(|p| p.as_deref().map(name)),
            View::FolderCompare(v) => texts(v.path_texts()),
            View::FolderSync(v) => texts(v.folder.path_texts()),
            View::TextMerge(v) => v.paths().map(|p| p.as_deref().map(name)),
            View::TableMerge(v) => v.paths().map(|p| p.as_deref().map(name)),
        }
    }
    /// 比较视图当前打开的两侧路径（合并、Home 与缺一侧的空会话为 None）。
    fn compared_paths(&self) -> Option<[PathBuf; 2]> {
        let files = |[l, r]: [Option<PathBuf>; 2]| Some([l?, r?]);
        match self {
            View::TextCompare(v) => files(v.paths()),
            View::TableCompare(v) => files(v.paths()),
            View::HexCompare(v) => files(v.paths()),
            View::FolderCompare(v) => Some(v.paths()),
            View::FolderSync(v) => Some(v.folder.paths()),
            View::Home(_) | View::TextMerge(_) | View::TableMerge(_) => None,
        }
    }
    /// 记入 Home Auto-saved 的会话：类型与两侧路径（两侧都已加载才有）。
    fn recent_entry(&self) -> Option<(SessionKind, PathBuf, PathBuf)> {
        let files = |kind, [l, r]: [Option<PathBuf>; 2]| Some((kind, l?, r?));
        let folders = |kind, paths: Option<[PathBuf; 2]>| paths.map(|[l, r]| (kind, l, r));
        match self {
            View::TextCompare(v) => files(SessionKind::TextCompare, v.paths()),
            View::TableCompare(v) => files(SessionKind::TableCompare, v.paths()),
            View::HexCompare(v) => files(SessionKind::HexCompare, v.paths()),
            View::FolderCompare(v) => folders(SessionKind::FolderCompare, v.loaded_paths()),
            View::FolderSync(v) => folders(SessionKind::FolderSync, v.folder.loaded_paths()),
            View::Home(_) | View::TextMerge(_) | View::TableMerge(_) => None,
        }
    }
    /// 标签页标题：会话为 "左 <--> 右"，空会话为类型名。
    fn caption(&self) -> String {
        match self.side_names() {
            [None, None] => self.kind().into(),
            [l, r] => format!(
                "{} <--> {}",
                l.as_deref().unwrap_or("Untitled"),
                r.as_deref().unwrap_or("Untitled")
            ),
        }
    }
    fn window_title(&self) -> String {
        match (self, self.side_names()) {
            (View::Home(_), _) | (_, [None, None]) => format!("{} - Matcha", self.kind()),
            _ => format!("{} - {} - Matcha", self.caption(), self.kind()),
        }
    }
    /// 关闭会丢失的未保存编辑（文件夹视图为其内嵌文本窗口）。
    fn is_dirty(&self) -> bool {
        match self {
            View::Home(_) => false,
            View::TextCompare(v) => v.is_dirty(),
            View::TableCompare(v) => v.is_dirty(),
            View::HexCompare(v) => v.is_dirty(),
            View::FolderCompare(v) => v.text_dirty(),
            View::FolderSync(v) => v.folder.text_dirty(),
            View::TextMerge(v) => v.is_dirty(),
            View::TableMerge(v) => v.is_dirty(),
        }
    }
    fn prompt_open(&self) -> bool {
        match self {
            View::Home(_) => false,
            View::TextCompare(v) => v.prompt_open(),
            View::TableCompare(v) => v.prompt_open(),
            View::HexCompare(v) => v.prompt_open(),
            View::FolderCompare(v) => v.prompt_open(),
            View::FolderSync(v) => v.folder.prompt_open(),
            View::TextMerge(v) => v.prompt_open(),
            View::TableMerge(v) => v.prompt_open(),
        }
    }
    /// 退出前的保存确认（沿用各视图原有的 Exit 确认）。
    fn request_exit(&mut self) {
        match self {
            View::Home(_) => {}
            View::TextCompare(v) => v.request_exit(),
            View::TableCompare(v) => v.request_exit(),
            View::HexCompare(v) => v.request_exit(),
            View::FolderCompare(v) => {
                v.request_text_close(true);
            }
            View::FolderSync(v) => {
                v.folder.request_text_close(true);
            }
            View::TextMerge(v) => v.request_exit(),
            View::TableMerge(v) => v.request_exit(),
        }
    }
    /// 关闭标签页前的保存确认；确认后视图回报 Close。
    fn request_close(&mut self) {
        match self {
            View::Home(_) => {}
            View::TextCompare(v) => v.request_close(),
            View::TableCompare(v) => v.request_close(),
            View::HexCompare(v) => v.request_close(),
            View::FolderCompare(v) => v.request_tab_close(),
            View::FolderSync(v) => v.folder.request_tab_close(),
            View::TextMerge(v) => v.request_close(),
            View::TableMerge(v) => v.request_close(),
        }
    }
}
/// 批量关闭标记跟随标签而非下标，等待确认时新开的页不参与。
#[derive(Clone, Copy, PartialEq, Eq)]
enum BatchClose {
    None,
    Queued,
    Prompting,
}

/// 一个标签页及其在退出流程中的状态。
pub struct Tab {
    pub view: View,
    id: egui::Id,
    batch: BatchClose,
    /// 退出流程已向本页发出保存确认。
    exit_asked: bool,
    /// 本页已确认可以退出（保存或放弃）。
    exit_cleared: bool,
    /// 转交来的等待型会话：本页关闭（或随应用退出）时通知等待方。
    on_close: Option<Completion>,
    /// 已保存会话的名称（Save Session 直接覆盖它；标签标题显示它）。
    pub session: Option<String>,
    /// 上次检查过的 [`View::recent_entry`]：变化时才记入最近比较。
    recorded: Option<(SessionKind, PathBuf, PathBuf)>,
}
impl Tab {
    fn new(view: View) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        // 菜单打开时即使前面的页被快捷键关闭，也不能把操作转给相邻页。
        static NEXT_TAB: AtomicU64 = AtomicU64::new(0);
        Self {
            view,
            id: egui::Id::unique(("matcha-tab", NEXT_TAB.fetch_add(1, Ordering::Relaxed))),
            batch: BatchClose::None,
            exit_asked: false,
            exit_cleared: false,
            on_close: None,
            session: None,
            recorded: None,
        }
    }
    fn caption(&self) -> String {
        self.session.clone().unwrap_or_else(|| self.view.caption())
    }
    fn window_title(&self) -> String {
        match &self.session {
            Some(name) => format!("{name} - {} - Matcha", self.view.kind()),
            None => self.view.window_title(),
        }
    }
}
impl Drop for Tab {
    fn drop(&mut self) {
        // 关页、原位换类型以外的丢弃（含应用退出）都算会话结束。
        if let Some(done) = self.on_close.take() {
            done(Outcome::Closed(self.view.result_code()));
        }
    }
}
/// 本帧活动页产生的标签页级命令，在绘制结束后统一执行。
enum TabCommand {
    Home,
    NewTab,
    Close,
    /// 开始退出；`true` 表示活动页已自行确认。
    Exit(bool),
    Open(View),
    Replace(View),
}
pub struct MatchaApp {
    tabs: Vec<Tab>,
    active: usize,
    /// 退出流程进行中：逐个脏标签页弹保存确认。
    exiting: bool,
    window_title: String,
    bench: Option<BenchState>,
    bench_dir: Option<DirBench>,
    prefs: Prefs,
    /// Preferences as last installed and saved; a different `prefs` (Options OK /
    /// Apply, View > Text display) is applied and persisted at the end of the frame.
    saved_prefs: Prefs,
    last_update_ms: f64,
    frame_cpu_ms: Option<f64>,
    exit_confirmed: bool,
    screenshot: Option<std::path::PathBuf>,
    snapshot: Option<String>,
    snapshot_capture: Option<std::sync::Arc<crate::snapshot::Capture>>,
    snapshot_preset_applied: bool,
    chrome_demo: crate::snapshot::ChromeDemo,
    capture_requested: bool,
    table_perf_reported: bool,
    /// 初始比较从进程收到参数开始计时，首个完整可交互帧后冻结。
    load_started: Option<Instant>,
    frame_log: Option<crate::perf::FrameLog>,
    /// 单实例转交的请求队列（仅常驻实例有）。
    remote: Option<RemoteInbox>,
    /// Home 的 Tools > Options（比较视图各自持有自己的对话框）。
    options: crate::dialogs::options::OptionsDialog,
    /// Session › Save Session As… 的起名对话框。
    save_dialog: crate::dialogs::save_session::SaveSessionDialog,
    /// 起名对话框要保存的会话：(标签页下标, 打开时的标签页数, 会话)；标签页变化即作废。
    save_target: Option<(usize, usize, bc_session::Session)>,
    /// 上一帧窗口是否有焦点（false→true 时检查磁盘变化）。
    window_focused: bool,
    /// 上次检查磁盘变化时的活动标签页（切换标签页时再检查）。
    disk_checked_tab: Option<usize>,
}
/// 判断"同一文件"用的路径键：能解析就取规范路径（消除相对路径、`..`、8.3 短名），
/// 否则取绝对路径；Windows 上不区分大小写。
fn same_file_key(path: &std::path::Path) -> PathBuf {
    let path = std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf());
    if cfg!(windows) {
        PathBuf::from(path.to_string_lossy().to_lowercase())
    } else {
        path
    }
}
impl MatchaApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        options: LaunchOptions,
        capture_result: crate::snapshot::CaptureResult,
    ) -> Self {
        let launch_started = crate::perf::t0();
        crate::perf::mark("app:new-enter");
        crate::chrome::theme::apply(&cc.egui_ctx);
        Self::configure_input(&cc.egui_ctx);
        // 已保存的偏好（编辑器字体等）；快照/基准模式下为默认值。
        let prefs = crate::settings::load();
        crate::chrome::fonts::install(&cc.egui_ctx, &prefs.editor_font.family);
        let snapshot_capture = options
            .snapshot_out
            .as_ref()
            .filter(|_| options.snapshot.is_some())
            .map(|path| {
                crate::chrome::fonts::snapshot_scale(&cc.egui_ctx);
                cc.egui_ctx.all_styles_mut(|style| {
                    style.animation_time = 0.0;
                    style.visuals.text_cursor.blink = false;
                });
                crate::snapshot::Capture::install(
                    &cc.egui_ctx,
                    path.clone(),
                    options
                        .window_size
                        .unwrap_or(crate::snapshot::DEFAULT_WINDOW_SIZE),
                    capture_result,
                )
            });
        crate::perf::mark("app:fonts-installed");
        let view = Self::launch_view(&cc.egui_ctx, &options);
        let bench = match (&view, options.bench) {
            (View::TextCompare(_), Some(b)) | (View::TableCompare(_), Some(b)) => {
                Some(BenchState::new(b))
            }
            (_, Some(_)) => {
                eprintln!("--bench requires two readable files");
                None
            }
            _ => None,
        };
        let bench_dir = options.bench_dir.then(DirBench::default);
        crate::perf::mark("app:view-created");
        let mut app = Self::with_view(view);
        if !matches!(app.tabs[0].view, View::Home(_)) {
            app.tabs[0].session = options.session.clone();
        }
        app.saved_prefs = prefs.clone();
        app.prefs = prefs;
        app.bench = bench;
        app.bench_dir = bench_dir;
        app.screenshot = options.screenshot;
        app.snapshot = options.snapshot;
        app.snapshot_capture = snapshot_capture;
        app.load_started = matches!(
            &app.tabs[0].view,
            View::TextCompare(_) | View::TableCompare(_) | View::HexCompare(_)
        )
        .then_some(launch_started);
        app
    }
    /// Persist preferences changed in any Options dialog (Home's or a view's) and
    /// install a newly chosen editor font family.
    fn save_prefs(&mut self, ctx: &egui::Context) {
        if self.prefs == self.saved_prefs {
            return;
        }
        let family = &self.prefs.editor_font.family;
        if !family.eq_ignore_ascii_case(&self.saved_prefs.editor_font.family) {
            crate::chrome::fonts::set_editor_family(ctx, family);
        }
        crate::settings::save(&self.prefs);
        self.saved_prefs = self.prefs.clone();
    }
    /// 单标签页的应用（启动、快照、基准与测试共用）。
    /// 输入相关的全局设置：关闭 egui 的键盘缩放（Ctrl+0 / Ctrl+= / Ctrl+−），
    /// 让 Ctrl+0 / Shift+Ctrl+0 只用于书签 0，界面缩放恒为 1。
    pub(crate) fn configure_input(ctx: &egui::Context) {
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
    }
    pub fn with_view(view: View) -> Self {
        Self {
            tabs: vec![Tab::new(view)],
            active: 0,
            exiting: false,
            window_title: String::new(),
            bench: None,
            bench_dir: None,
            prefs: Prefs::default(),
            saved_prefs: Prefs::default(),
            last_update_ms: 0.0,
            frame_cpu_ms: None,
            exit_confirmed: false,
            screenshot: None,
            snapshot: None,
            snapshot_capture: None,
            snapshot_preset_applied: false,
            chrome_demo: Default::default(),
            capture_requested: false,
            table_perf_reported: false,
            load_started: None,
            frame_log: crate::perf::frames_enabled().then(Default::default),
            remote: None,
            options: Default::default(),
            save_dialog: Default::default(),
            save_target: None,
            window_focused: false,
            disk_checked_tab: None,
        }
    }
    /// 窗口重新获得焦点或切换了标签页时，检查活动文件视图两侧的文件是否在磁盘上被改过
    /// （`docs/features/disk-change-reload.md`）。合并视图与文件夹视图本身不参与；
    /// 文件夹视图里打开的文件对窗口参与。
    fn check_disk_changes(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.focused);
        let regained = focused && !self.window_focused;
        self.window_focused = focused;
        let switched = self.disk_checked_tab != Some(self.active);
        self.disk_checked_tab = Some(self.active);
        if !(regained || switched) || self.snapshot.is_some() {
            return;
        }
        let prefs = self.prefs.disk_changes;
        use crate::disk_watch::check;
        match self.view_mut() {
            View::TextCompare(v) => check(v.as_mut(), &prefs),
            View::TableCompare(v) => check(v.as_mut(), &prefs),
            View::HexCompare(v) => check(v.as_mut(), &prefs),
            View::FolderCompare(v) => {
                if let Some(text) = v.file_view_mut() {
                    check(text, &prefs);
                }
            }
            _ => {}
        }
    }
    /// 把"启动标签页"的结果交给 `slot`：该页关闭（或随应用退出）时写入其结果码；合并
    /// 调用在启动时就没能打开则立即写入 100。进程以它作为退出码。
    pub fn watch_launch(&mut self, slot: crate::remote::ResultSlot, merge_requested: bool) {
        let failed = bc_script::ExitCode::UnknownError.code();
        if merge_requested && !matches!(self.tabs[0].view, View::TextMerge(_) | View::TableMerge(_))
        {
            *slot.lock().unwrap() = Some(failed);
            return;
        }
        self.tabs[0].on_close = Some(Box::new(move |outcome| {
            *slot.lock().unwrap() = Some(match outcome {
                Outcome::Closed(code) => code,
                Outcome::Failed(_) => failed,
            });
        }));
    }
    /// 接入转交队列。
    pub fn attach_remote(&mut self, ctx: &egui::Context, inbox: RemoteInbox) {
        inbox.attach(ctx);
        self.remote = Some(inbox);
    }
    /// 处理已到达的转交请求（`App::logic` 每帧调用，窗口最小化时也会调用）。
    pub fn poll_remote(&mut self, ctx: &egui::Context) {
        let requests = self.remote.as_ref().map(RemoteInbox::drain);
        for request in requests.into_iter().flatten() {
            self.open_remote(ctx, request);
        }
    }
    /// 转交请求：两侧路径齐全则开新比较标签页（已有同一对路径的标签页时改为激活它；
    /// 打不开时回 Home 显示错误），然后把窗口提到前台；没有路径时只提到前台。
    pub fn open_remote(&mut self, ctx: &egui::Context, request: RemoteOpen) {
        let RemoteOpen {
            left,
            right,
            merge,
            session,
            done,
        } = request;
        if let Some(name) = session {
            let load_started = Instant::now();
            match Self::saved_view(ctx, &name) {
                Ok(view) => {
                    self.load_started = Some(load_started);
                    self.open_handoff(view, done);
                    self.tabs[self.active].session = Some(name);
                }
                Err(message) => {
                    self.go_home();
                    if let View::Home(home) = self.view_mut() {
                        home.set_error(format!("Cannot open: {message}"));
                    }
                    if let Some(done) = done {
                        done(Outcome::Failed(message));
                    }
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            return;
        }
        if let Some(launch) = merge {
            match Self::merge_view(*launch) {
                Ok(view) => self.open_handoff(view, done),
                Err(message) => {
                    self.go_home();
                    if let View::Home(home) = self.view_mut() {
                        home.set_error(format!("Cannot open: {message}"));
                    }
                    if let Some(done) = done {
                        done(Outcome::Failed(message));
                    }
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            return;
        }
        match (left, right) {
            (Some(left), Some(right)) if self.reuse_comparison(&left, &right) => {
                if let Some(done) = done {
                    self.chain_on_close(self.active, done);
                }
            }
            (Some(left), Some(right)) => {
                let load_started = Instant::now();
                match Self::comparison_view(ctx, crate::home::routed(left, right)) {
                    Some(Ok(view)) => {
                        self.load_started = Some(load_started);
                        self.open_handoff(view, done);
                    },
                    error => {
                        let message = match error {
                            Some(Err(e)) => e,
                            _ => "unsupported comparison".into(),
                        };
                        self.go_home();
                        if let View::Home(home) = self.view_mut() {
                            home.set_error(format!("Cannot open: {message}"));
                        }
                        if let Some(done) = done {
                            done(Outcome::Failed(message));
                        }
                    }
                }
            }
            _ => {
                if let Some(done) = done {
                    done(Outcome::Closed(0));
                }
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    /// 转交来的会话开标签页并挂上等待方。窗口里只有一个 Home 页时（Finder / P4V 经
    /// odoc 拉起本进程、或常驻实例空闲在 Home）直接替换它，于是只看一个比较时 Esc
    /// 一次即关页退出，不用再多关一次 Home；其余情况追加新标签页。
    fn open_handoff(&mut self, view: View, done: Option<Completion>) {
        self.bench = None;
        if self.tabs.len() == 1 && matches!(self.tabs[0].view, View::Home(_)) {
            // 旧 Home 页随替换丢弃：若挂着启动结果槽，按 Home 的结果码 0 写入。
            self.tabs[0] = Tab::new(view);
            self.activate(0);
        } else {
            self.open_tab(view);
        }
        self.tabs[self.active].on_close = done;
    }
    /// 转交的比较与某个已打开标签页的两侧路径相同（同一文件对、同左右顺序）时激活
    /// 该页而不再开新页，并在下一帧按 Options › Disk Changes 检查两侧是否已在磁盘上
    /// 变化（P4V 等工具会重写同名临时文件）。返回是否复用了已有标签页。
    fn reuse_comparison(&mut self, left: &std::path::Path, right: &std::path::Path) -> bool {
        let wanted = [same_file_key(left), same_file_key(right)];
        let Some(index) = self.tabs.iter().position(|t| {
            t.view
                .compared_paths()
                .is_some_and(|[l, r]| [same_file_key(&l), same_file_key(&r)] == wanted)
        }) else {
            return false;
        };
        self.bench = None;
        self.activate(index);
        self.disk_checked_tab = None;
        true
    }
    /// 给标签页再挂一个关闭回调：已有的先通知，再通知新的等待方。
    fn chain_on_close(&mut self, index: usize, done: Completion) {
        let tab = &mut self.tabs[index];
        tab.on_close = Some(match tab.on_close.take() {
            Some(first) => Box::new(move |outcome: Outcome| {
                first(outcome.clone());
                done(outcome);
            }),
            None => done,
        });
    }
    /// 已保存会话的视图。
    fn saved_view(ctx: &egui::Context, name: &str) -> Result<View, String> {
        let session = crate::sessions::find(name)
            .ok_or_else(|| format!("no saved session named {name:?}"))?;
        crate::sessions::open_view(ctx, &session)
    }
    /// Home 双击已保存会话：新标签页打开，失败把错误写回 Home。
    fn open_saved(&mut self, ctx: &egui::Context, name: String) {
        let load_started = Instant::now();
        match Self::saved_view(ctx, &name) {
            Ok(view) => {
                self.load_started = Some(load_started);
                self.open_tab(view);
                self.tabs[self.active].session = Some(name);
            }
            Err(e) => {
                if let View::Home(home) = self.view_mut() {
                    home.set_error(format!("Cannot open: {e}"));
                }
            }
        }
    }
    /// Session › Save Session（`as_new` = Save Session As…）：已命名的标签页直接覆盖，
    /// 否则弹起名对话框（默认名为标签标题 "左 <--> 右"）。
    pub fn save_session(&mut self, as_new: bool) {
        let tab = &self.tabs[self.active];
        let current = tab.session.clone();
        let Some(session) = crate::sessions::from_view(&tab.view, current.as_deref().unwrap_or(""))
        else {
            return;
        };
        let suggested = tab.caption();
        if current.is_some() && !as_new {
            match crate::sessions::store(session.clone()) {
                Ok(()) => return,
                Err(e) => {
                    self.ask_session_name(suggested, session);
                    self.save_dialog.error = Some(e);
                    return;
                }
            }
        }
        self.ask_session_name(suggested, session);
    }
    fn ask_session_name(&mut self, suggested: String, session: bc_session::Session) {
        let existing = crate::sessions::load()
            .root
            .all_sessions()
            .into_iter()
            .filter_map(|s| s.name.clone())
            .collect();
        self.save_target = Some((self.active, self.tabs.len(), session));
        self.save_dialog.show(suggested, existing);
    }
    /// 起名对话框确认：写入会话库，成功后标签页记住该名称。
    fn finish_save(&mut self, name: String) {
        let Some((tab, count, mut session)) = self.save_target.take() else {
            return;
        };
        session.name = Some(name.clone());
        match crate::sessions::store(session.clone()) {
            Ok(()) => {
                self.save_dialog.open = false;
                self.tabs[tab].session = Some(name);
            }
            Err(e) => {
                self.save_dialog.error = Some(e);
                self.save_target = Some((tab, count, session));
            }
        }
    }
    /// 起名对话框：标签页已关闭或切换时作废，否则绘制并处理确认。
    fn save_dialog_ui(&mut self, ctx: &egui::Context) {
        if !self.save_dialog.open {
            self.save_target = None;
            return;
        }
        let stale = self
            .save_target
            .as_ref()
            .is_none_or(|(tab, count, _)| *tab != self.active || *count != self.tabs.len());
        if stale {
            self.save_dialog.open = false;
            self.save_target = None;
            return;
        }
        if let Some(name) = self.save_dialog.ui(ctx) {
            self.finish_save(name);
        }
    }
    /// 合并视图：`launch.table` 为表格合并，否则文本合并。
    fn merge_view(launch: crate::merge::MergeLaunch) -> Result<View, String> {
        if launch.table {
            TableMergeView::open(launch).map(|v| View::TableMerge(Box::new(v)))
        } else {
            MergeView::open(launch).map(|v| View::TextMerge(Box::new(v)))
        }
    }
    /// 命令行给了两个路径时直接打开比较（唯一标签页，不附带 Home）；否则为 Home。
    fn launch_view(ctx: &egui::Context, options: &LaunchOptions) -> View {
        let home = HomeView::new;
        if let Some(name) = &options.session {
            return Self::saved_view(ctx, name).unwrap_or_else(|e| {
                let mut home = home();
                home.set_error(format!("Cannot open: {e}"));
                View::Home(home)
            });
        }
        // 合并调用：表格合并（路由已按格式判定）或文本合并。
        if let Some(launch) = &options.merge {
            return match Self::merge_view(launch.clone()) {
                Ok(view) => view,
                Err(e) => {
                    let mut home = home();
                    home.set_error(format!("Cannot open: {e}"));
                    View::Home(home)
                }
            };
        }
        // `/fv=` 强制会话类型（仅文件对；其它类型继续走格式路由）。
        if let (Some(l), Some(r)) = (&options.left, &options.right) {
            let forced = match options.force_view {
                Some(bc_session::SessionKind::HexCompare) => Some("hex"),
                Some(bc_session::SessionKind::TextCompare) => Some("text"),
                Some(bc_session::SessionKind::TableCompare) => Some("table"),
                _ => None,
            };
            if let Some(which) = forced {
                let opened = match which {
                    "hex" => HexCompareView::open(l, r).map(|v| View::HexCompare(Box::new(v))),
                    "table" => {
                        TableCompareView::open(l, r).map(|v| View::TableCompare(Box::new(v)))
                    }
                    _ => TextCompareView::open(l, r).map(|v| View::TextCompare(Box::new(v))),
                };
                return match opened {
                    Ok(view) => view,
                    Err(e) => {
                        let mut home = home();
                        home.set_error(format!("Cannot open: {e}"));
                        View::Home(home)
                    }
                };
            }
        }
        // 文件对的会话类型统一由 `bc_formats::route` 判定（表格 → 十六进制 → 文本）。
        use bc_formats::route::FileView;
        let file_view = match (&options.left, &options.right) {
            _ if options.bench_table => FileView::Table,
            (Some(l), Some(r)) if !(l.is_dir() && r.is_dir()) => crate::home::file_view(l, r),
            _ => FileView::Text,
        };
        match (&options.left, &options.right) {
            (Some(l), Some(r))
                if l.is_dir()
                    && r.is_dir()
                    && options.snapshot.as_deref() == Some("folder-sync") =>
            {
                View::FolderSync(Box::new(SyncView::open(ctx, l, r)))
            }
            (Some(l), Some(r)) if l.is_dir() && r.is_dir() => View::FolderCompare(Box::new(
                DirCompareView::open(ctx, l, r, false, options.bench_dir),
            )),
            (Some(l), Some(r)) if file_view == FileView::Hex => match HexCompareView::open(l, r) {
                Ok(v) => View::HexCompare(Box::new(v)),
                Err(e) => {
                    let mut home = home();
                    home.set_error(format!("Cannot open: {e}"));
                    View::Home(home)
                }
            },
            (Some(l), Some(r)) if file_view == FileView::Table => {
                match TableCompareView::open(l, r) {
                    Ok(mut v) => {
                        if options.snapshot.is_some() {
                            v.snapshot_options();
                        }
                        View::TableCompare(Box::new(v))
                    }
                    Err(e) => {
                        let mut home = home();
                        home.set_error(format!("Cannot open: {e}"));
                        View::Home(home)
                    }
                }
            }
            (Some(l), Some(r)) => match TextCompareView::open(l, r) {
                Ok(mut v) => {
                    if options.snapshot.is_some() {
                        v.snapshot_rules();
                    }
                    View::TextCompare(Box::new(v))
                }
                Err(e) => {
                    let mut home = home();
                    home.set_error(format!("Cannot open: {e}"));
                    View::Home(home)
                }
            },
            _ => View::Home(home()),
        }
    }
    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }
    pub fn active_tab(&self) -> usize {
        self.active
    }
    pub fn active_view(&self) -> &View {
        &self.tabs[self.active].view
    }
    fn view_mut(&mut self) -> &mut View {
        &mut self.tabs[self.active].view
    }
    fn activate(&mut self, index: usize) {
        self.active = index.min(self.tabs.len() - 1);
        // 其他标签页可能刚记录了新的最近比较。
        if let View::Home(home) = self.view_mut() {
            home.refresh_recent();
        }
    }
    /// 各标签页的会话一旦两侧都已加载（或换了路径/类型）就记入 Home Auto-saved：
    /// 覆盖命令行、Home、已保存会话、路径栏输入、Compare Files Using 等所有入口。
    /// 截图与基准运行不记录。
    fn record_recent(&mut self) {
        if self.snapshot.is_some() || self.bench.is_some() || self.bench_dir.is_some() {
            return;
        }
        for tab in &mut self.tabs {
            let entry = tab.view.recent_entry();
            if entry.is_none() || entry == tab.recorded {
                continue;
            }
            tab.recorded = entry;
            if let Some((kind, left, right)) = &tab.recorded {
                let folders = matches!(kind, SessionKind::FolderCompare | SessionKind::FolderSync);
                // 加载失败的文件夹路径（拼错、不存在）不记。
                if !folders || (left.is_dir() && right.is_dir()) {
                    HomeView::record(*kind, left, right);
                }
            }
        }
    }
    /// 追加一个标签页并激活。
    pub fn open_tab(&mut self, view: View) {
        self.tabs.push(Tab::new(view));
        self.activate(self.tabs.len() - 1);
    }
    /// Home：激活已有的 Home 页；没有时在最前插入一个。
    fn go_home(&mut self) {
        match self
            .tabs
            .iter()
            .position(|t| matches!(t.view, View::Home(_)))
        {
            Some(index) => self.activate(index),
            None => {
                self.tabs.insert(0, Tab::new(View::Home(HomeView::new())));
                self.active = 0;
            }
        }
        self.bench = None;
    }
    /// 关闭标签页：有未保存编辑时激活该页并走其保存确认，确认后由视图回报 Close。
    pub fn close_tab(&mut self, ctx: &egui::Context, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        if self.tabs[index].view.is_dirty() {
            if self.tabs[index].batch == BatchClose::Queued {
                self.tabs[index].batch = BatchClose::Prompting;
            }
            self.activate(index);
            self.view_mut().request_close();
        } else {
            self.remove_tab(ctx, index);
        }
    }
    fn queue_close_group(&mut self, index: usize, group: CloseGroup) {
        let home = self
            .tabs
            .iter()
            .position(|t| matches!(t.view, View::Home(_)));
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            let close = match group {
                CloseGroup::Others => i != index,
                CloseGroup::Left => i < index,
                CloseGroup::Right => i > index,
                CloseGroup::All => Some(i) != home,
            };
            if close {
                tab.batch = BatchClose::Queued;
            }
        }
    }

    fn cancel_batch(&mut self) {
        for tab in &mut self.tabs {
            tab.batch = BatchClose::None;
        }
    }

    /// 在视图命令执行后推进：确认会发出 Close 并移除该页；弹框消失但页仍在即取消。
    fn step_batch(&mut self, ctx: &egui::Context) {
        while let Some(i) = self.tabs.iter().position(|t| t.batch != BatchClose::None) {
            if self.tabs[i].batch == BatchClose::Prompting {
                if !self.tabs[i].view.prompt_open() {
                    self.cancel_batch();
                }
                return;
            }
            self.close_tab(ctx, i);
            ctx.request_repaint();
        }
    }

    /// 单独关闭最后一页退出应用；批量关闭最后一页则留在 Home。
    fn remove_tab(&mut self, ctx: &egui::Context, index: usize) {
        if self.tabs.len() == 1 {
            if self.tabs[index].batch != BatchClose::None {
                self.tabs[index] = Tab::new(View::Home(HomeView::new()));
                self.bench = None;
                return;
            }
            self.exit_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.tabs.remove(index);
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        self.activate(self.active);
        self.bench = None;
    }
    fn begin_exit(&mut self, active_confirmed: bool) {
        self.cancel_batch();
        self.exiting = true;
        if active_confirmed {
            self.tabs[self.active].exit_cleared = true;
        }
    }
    /// 退出流程一步：下一个未确认的脏页弹保存确认；用户取消则中止；全部确认后关窗。
    fn step_exit(&mut self, ctx: &egui::Context) {
        let next = self
            .tabs
            .iter()
            .position(|t| !t.exit_cleared && t.view.is_dirty());
        match next {
            None => {
                self.exiting = false;
                self.exit_confirmed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(index) if self.tabs[index].exit_asked => {
                if !self.tabs[index].view.prompt_open() {
                    // 确认框已关而页面仍脏且未放行：用户取消了退出。
                    self.exiting = false;
                    for tab in &mut self.tabs {
                        tab.exit_asked = false;
                        tab.exit_cleared = false;
                    }
                }
            }
            Some(index) => {
                self.activate(index);
                let tab = &mut self.tabs[index];
                tab.exit_asked = true;
                tab.view.request_exit();
            }
        }
    }
    /// 新会话标签页：空会话（可预填左侧）；Home 的会话图标、树节点、菜单与 "+" 共用。
    fn new_session(&mut self, ctx: &egui::Context, kind: SessionKind, left: Option<PathBuf>) {
        let text = |p: &Option<PathBuf>| p.as_ref().map(|p| p.display().to_string());
        let view = match kind {
            SessionKind::FolderCompare | SessionKind::Auto => {
                let mut v = DirCompareView::empty(ctx, false, false);
                if let Some(left) = text(&left) {
                    v.open_paths([left, String::new()]);
                }
                View::FolderCompare(Box::new(v))
            }
            SessionKind::FolderSync => {
                let mut v = SyncView::empty(ctx);
                if let Some(left) = text(&left) {
                    v.folder.open_paths([left, String::new()]);
                }
                View::FolderSync(Box::new(v))
            }
            SessionKind::TextCompare => match TextCompareView::empty() {
                Ok(mut v) => {
                    if let Some(path) = &left {
                        if let Err(e) = v.open_path(0, path) {
                            v.message = e.to_string();
                        }
                    }
                    View::TextCompare(Box::new(v))
                }
                Err(e) => {
                    if let View::Home(home) = self.view_mut() {
                        home.set_error(format!("Cannot open: {e}"));
                    }
                    return;
                }
            },
            SessionKind::TableCompare => {
                let mut v = TableCompareView::empty();
                if let Some(path) = left {
                    v.open_path(0, path);
                }
                View::TableCompare(Box::new(v))
            }
            SessionKind::HexCompare => {
                let mut v = HexCompareView::empty();
                if let Some(path) = &left {
                    if let Err(e) = v.open_path(0, path) {
                        v.message = e.to_string();
                    }
                }
                View::HexCompare(Box::new(v))
            }
        };
        self.open_tab(view);
    }
    /// Session › Compare Files Using：三个文件视图共用，原位以另一类视图重开这对文件。
    fn reopen_using(reopen: crate::using::Reopen) -> Option<TabCommand> {
        use bc_formats::route::FileView;
        let crate::using::Reopen { view, left, right } = reopen;
        let opened = match view {
            FileView::Text => {
                TextCompareView::open(&left, &right).map(|v| View::TextCompare(Box::new(v)))
            }
            FileView::Table => {
                TableCompareView::open(&left, &right).map(|v| View::TableCompare(Box::new(v)))
            }
            FileView::Hex => {
                HexCompareView::open(&left, &right).map(|v| View::HexCompare(Box::new(v)))
            }
        };
        match opened {
            Ok(view) => Some(TabCommand::Replace(view)),
            Err(e) => {
                eprintln!("Cannot open {view:?}: {e}");
                None
            }
        }
    }
    /// Home 打开两侧路径的比较：成功则新开标签页，失败把错误写回 Home。
    fn open_comparison(&mut self, ctx: &egui::Context, action: HomeAction) {
        let load_started = Instant::now();
        let Some(opened) = Self::comparison_view(ctx, action) else {
            return;
        };
        match opened {
            Ok(view) => {
                self.load_started = Some(load_started);
                self.open_tab(view);
            }
            Err(e) => {
                if let View::Home(home) = self.view_mut() {
                    home.set_error(format!("Cannot open: {e}"));
                }
            }
        }
    }
    /// 两侧路径的比较视图；`None` 表示不是打开比较的动作。
    fn comparison_view(ctx: &egui::Context, action: HomeAction) -> Option<Result<View, String>> {
        Some(match action {
            HomeAction::OpenTextCompare { left, right } => TextCompareView::open(&left, &right)
                .map(|v| View::TextCompare(Box::new(v)))
                .map_err(|e| e.to_string()),
            HomeAction::OpenTableCompare { left, right } => TableCompareView::open(&left, &right)
                .map(|v| View::TableCompare(Box::new(v)))
                .map_err(|e| e.to_string()),
            HomeAction::OpenHexCompare { left, right } => HexCompareView::open(&left, &right)
                .map(|v| View::HexCompare(Box::new(v)))
                .map_err(|e| e.to_string()),
            HomeAction::OpenFolderCompare { left, right } => Ok(View::FolderCompare(Box::new(
                DirCompareView::open(ctx, &left, &right, false, false),
            ))),
            HomeAction::OpenFolderSync { left, right } => Ok(View::FolderSync(Box::new(
                SyncView::open(ctx, &left, &right),
            ))),
            _ => return None,
        })
    }
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let mut home = false;
        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                home = crate::chrome::widgets::button(ui, "Home").clicked();
                ui.separator();
                ui.label(self.active_view().kind());
            });
        });
        if home {
            self.go_home();
        }
    }
    /// 文本/表格/文件夹/Home 视图自带 chrome 菜单栏，不再绘制应用顶条。
    fn has_own_chrome(&self) -> bool {
        matches!(
            self.active_view(),
            View::TextCompare(_)
                | View::TableCompare(_)
                | View::HexCompare(_)
                | View::FolderCompare(_)
                | View::FolderSync(_)
                | View::TextMerge(_)
                | View::TableMerge(_)
                | View::Home(_)
        )
    }
    /// 标签条：两页及以上才显示（单会话窗口与参考截图一致，无标签条）。
    fn tab_strip(&mut self, ui: &mut egui::Ui) -> Option<TabEvent> {
        if self.tabs.len() < 2 {
            return None;
        }
        let specs: Vec<TabSpec> = self
            .tabs
            .iter()
            .map(|t| TabSpec {
                id: t.id,
                title: t.caption(),
                icon: Some(t.view.icon()),
            })
            .collect();
        let active = self.active;
        egui::Panel::top("tab_strip")
            .exact_size(tabstrip::HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                tabstrip::show(ui, rect, &specs, active)
            })
            .inner
    }
    /// 一帧：快捷键与标签条 → 活动页绘制 → 执行其命令。
    pub fn frame(&mut self, ui: &mut egui::Ui, frame_cpu: Option<f32>) {
        let started = Instant::now();
        let ctx = ui.ctx().clone();
        self.frame_cpu_ms = frame_cpu.map(|s| s as f64 * 1e3);
        // Snapshot mode closes itself after the capture; never block that on
        // the unsaved-changes guard (scenes may stage dirty state).
        if !self.exit_confirmed
            && self.snapshot.is_none()
            && ctx.input(|i| i.viewport().close_requested())
        {
            // 有未保存编辑的标签页时拦下关闭，逐页走保存确认。
            if self.exiting || self.tabs.iter().any(|t| t.view.is_dirty()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.begin_exit(false);
            }
        }
        if self.exiting {
            self.step_exit(&ctx);
        }
        // Ctrl+T / Ctrl+W 属于标签页容器，先于视图消费，避免视图各自处理。
        let (new_tab, close_tab, save_session) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::T),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::W),
                i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::S,
                ),
            )
        });
        // 转交来的比较可能激活新页；先让用户完成当前保存确认，避免弹框被藏在后台。
        let prompting = self
            .tabs
            .iter()
            .position(|t| t.batch == BatchClose::Prompting);
        if let Some(index) = prompting.filter(|&i| i != self.active) {
            self.activate(index);
        }
        let closing = self.exiting || prompting.is_some();
        if !closing {
            if save_session && !self.save_dialog.open {
                self.save_session(false);
            }
            if new_tab {
                self.open_tab(View::Home(HomeView::new()));
            }
            if close_tab {
                self.close_tab(&ctx, self.active);
            }
        }
        if let View::TextCompare(v) = self.view_mut() {
            v.poll();
        }
        if let View::TableCompare(v) = self.view_mut() {
            v.poll();
        }
        if let View::HexCompare(v) = self.view_mut() {
            v.poll();
        }
        self.check_disk_changes(&ctx);
        // Polling may have completed the comparison just before this frame.
        // Seed the status bar with the current end-to-end time before drawing,
        // then replace it with the exact post-draw value below.
        if let Some(start) = self.load_started {
            if self.active_view().is_load_time_ready() {
                self.view_mut().set_startup_load_time(start.elapsed());
            }
        }
        let benchmark_ready = matches!(self.active_view(), View::TextCompare(v) if v.is_ready())
            || matches!(self.active_view(), View::TableCompare(v) if v.is_ready())
            // Merge aligns synchronously at open: it is ready as soon as it shows.
            || matches!(self.active_view(), View::TextMerge(_) | View::TableMerge(_));
        if benchmark_ready {
            if let (Some(bench), View::TextCompare(view)) =
                (&mut self.bench, &mut self.tabs[self.active].view)
            {
                match bench.next_step(view.row_count()) {
                    Step::Smooth(n) => view.scroll_to_row(view.top_row(view.row_height()) + n),
                    Step::Jump(row) => view.scroll_to_row(row),
                }
            }
        }
        if benchmark_ready {
            if let (Some(bench), View::TableCompare(view)) =
                (&mut self.bench, &mut self.tabs[self.active].view)
            {
                match bench.next_step(view.row_count()) {
                    Step::Smooth(n) => view.scroll_to_row(view.top_row(18.0) + n),
                    Step::Jump(row) => {
                        view.scroll_to_row(row);
                        view.scroll_to_column(row % 10);
                    }
                }
            }
        }
        if benchmark_ready && self.snapshot.is_none() && !self.capture_requested {
            if let Some(path) = self.screenshot.take() {
                ctx.request_screenshot(move |image| {
                    if let Err(error) = crate::bench::save_screenshot(&path, &image) {
                        eprintln!("screenshot: {error}");
                    }
                });
                self.capture_requested = true;
            }
        }
        if let (Some(bench), View::FolderCompare(view)) =
            (&mut self.bench_dir, &mut self.tabs[self.active].view)
        {
            view.poll(&ctx);
            bench.drive(view, &ctx);
        }
        if let Some(scene) = self
            .snapshot
            .as_deref()
            .filter(|s| crate::snapshot::is_demo(s))
        {
            self.chrome_demo.show(ui, scene);
            if let Some(capture) = &self.snapshot_capture {
                capture.set_ready(true);
            }
            return;
        }
        if !self.has_own_chrome() {
            self.top_bar(ui);
        }
        let title = self.tabs[self.active].window_title();
        if self.window_title != title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
        match self.tab_strip(ui) {
            _ if closing => {}
            Some(TabEvent::CloseGroup(index, group)) => self.queue_close_group(index, group),
            Some(TabEvent::Activate(index)) => self.activate(index),
            Some(TabEvent::Close(index)) => self.close_tab(&ctx, index),
            Some(TabEvent::New) => self.open_tab(View::Home(HomeView::new())),
            None => {}
        }
        if self.bench.is_some() || self.bench_dir.is_some() {
            egui::Panel::bottom("performance_status").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("update {:.2} ms", self.last_update_ms));
                    if let Some(cpu) = self.frame_cpu_ms {
                        ui.label(format!("frame cpu {cpu:.2} ms"));
                    }
                    if let View::TextCompare(v) = &self.tabs[self.active].view {
                        ui.label(format!(
                            "rows drawn {} · total rows {}",
                            v.last_stats.rows_drawn,
                            v.row_count()
                        ));
                    }
                    if let View::TableCompare(v) = &self.tabs[self.active].view {
                        ui.label(format!(
                            "rows drawn {} · cells drawn {} · total rows {}",
                            v.rows_drawn(),
                            v.cells_drawn(),
                            v.row_count()
                        ));
                    }
                    if self.bench.is_some() {
                        ui.colored_label(
                            egui::Color32::YELLOW,
                            if benchmark_ready {
                                "benchmark running"
                            } else {
                                "benchmark waiting for alignment"
                            },
                        );
                    }
                });
            });
        }
        let mut home_action = None;
        let mut view_action = None;
        let mut table_action = None;
        let mut hex_action = None;
        let mut merge_action = None;
        let mut folder_switch = None;
        let panel = if self.has_own_chrome() {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(crate::chrome::theme::PANEL_BG))
        } else {
            egui::CentralPanel::default()
        };
        let prefs = &mut self.prefs;
        let home_modal = self.options.open;
        let save_modal = self.save_dialog.open;
        panel.show(ui, |ui| {
            // 起名对话框打开时，底下的会话不响应指针与焦点。
            if save_modal {
                ui.disable();
            }
            match &mut self.tabs[self.active].view {
                View::Home(home) => {
                    if home_modal {
                        ui.disable();
                    }
                    home_action = home.ui(ui);
                }
                View::TextCompare(view) => view_action = view.ui(ui, prefs),
                View::TableCompare(view) => table_action = view.ui(ui, prefs),
                View::HexCompare(view) => {
                    view.set_next_diff(prefs.next_diff);
                    hex_action = view.ui(ui);
                }
                View::FolderCompare(view) => {
                    view.set_next_diff(prefs.next_diff);
                    folder_switch = view.ui(ui);
                }
                View::FolderSync(view) => {
                    view.folder.set_next_diff(prefs.next_diff);
                    folder_switch = view.ui(ui);
                }
                View::TextMerge(view) => merge_action = view.ui(ui, prefs),
                View::TableMerge(view) => merge_action = view.ui(ui, prefs),
            }
        });
        // The status bar above was painted as part of the first ready frame;
        // freeze its duration after that draw and schedule one repaint so the
        // displayed value includes the whole frame.
        if let Some(start) = self.load_started {
            if self.active_view().is_load_time_ready() {
                self.view_mut().set_startup_load_time(start.elapsed());
                self.load_started = None;
                ctx.request_repaint();
            }
        }
        // 有状态栏的视图在右下角放一个大号缩放把手（Home 无状态栏）。
        if !matches!(self.tabs[self.active].view, View::Home(_)) {
            crate::chrome::size_grip::show(&ctx);
        }
        if let Some(capture) = &self.snapshot_capture {
            let mut ready = match &mut self.tabs[self.active].view {
                View::HexCompare(v) => v.is_ready(),
                View::TextCompare(v) => v.is_ready(),
                View::TableCompare(v) => v.is_ready(),
                View::FolderCompare(v) => !v.busy(),
                View::FolderSync(v) => !v.folder.busy() && v.folder.snapshot.sync_stats.is_some(),
                View::TextMerge(_) | View::TableMerge(_) | View::Home(_) => true,
            };
            if ready && !self.snapshot_preset_applied {
                match &mut self.tabs[self.active].view {
                    View::TextCompare(v) => {
                        let scene = self.snapshot.as_deref().unwrap_or_default();
                        v.snapshot_preset(scene);
                        if scene == "text-menu-edit" {
                            crate::chrome::menubar::request_open(&ctx, "Edit");
                        }
                    }
                    View::TableCompare(v) => {
                        v.snapshot_preset(self.snapshot.as_deref().unwrap_or_default())
                    }
                    View::FolderCompare(v) => {
                        v.snapshot_preset(self.snapshot.as_deref().unwrap_or_default())
                    }
                    View::FolderSync(v) => v.snapshot_preset(),
                    View::HexCompare(v) => {
                        v.snapshot_preset(self.snapshot.as_deref().unwrap_or_default())
                    }
                    View::TextMerge(v) => {
                        v.snapshot_preset(self.snapshot.as_deref().unwrap_or_default())
                    }
                    View::TableMerge(v) => {
                        v.snapshot_preset(self.snapshot.as_deref().unwrap_or_default())
                    }
                    _ => {}
                }
                self.snapshot_preset_applied = true;
                ready = false;
            }
            capture.set_ready(ready);
        }
        // The central panel has just drawn the comparison when the view first
        // reports ready: this is the first interactive frame.
        if !self.table_perf_reported && crate::perf::enabled() {
            let ready = match self.active_view() {
                View::TextCompare(v) => v.is_ready(),
                View::TableCompare(v) => v.is_ready(),
                View::FolderCompare(v) => !v.busy(),
                View::Home(_) => true,
                _ => false,
            };
            if ready {
                self.table_perf_reported = true;
                crate::perf::mark("app:first-ready-frame");
                if let View::TableCompare(v) = self.active_view() {
                    if let Some(s) = v.statistics() {
                        eprintln!(
                            "[table-perf] fingerprint rows={} same={} unimportant={} important={} left_only={} right_only={}",
                            v.row_count(), s.same, s.unimportant, s.important, s.left_only, s.right_only
                        );
                    }
                }
                if crate::perf::exit_after_ready() {
                    self.exit_confirmed = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        let mut commands = Vec::new();
        let folder = match self.view_mut() {
            View::FolderCompare(view) => Some(&mut **view),
            View::FolderSync(view) => Some(&mut view.folder),
            _ => None,
        };
        let mut folder_open = None;
        let mut save_request = None;
        if let Some(view) = folder {
            folder_open = view.take_open_request();
            if view.take_exit_request() {
                commands.push(TabCommand::Exit(false));
            }
            if view.take_home_request() {
                commands.push(TabCommand::Home);
            }
            if view.take_new_tab_request() {
                commands.push(TabCommand::NewTab);
            }
            save_request = view.take_save_session_request();
            if view.take_close_request() {
                commands.push(TabCommand::Close);
            }
        }
        match home_action {
            Some(HomeAction::NewSession { kind, left }) => self.new_session(&ctx, kind, left),
            Some(HomeAction::NewTab) => commands.push(TabCommand::NewTab),
            Some(HomeAction::CloseTab) => self.close_tab(&ctx, self.active),
            Some(HomeAction::Exit) => commands.push(TabCommand::Exit(false)),
            Some(HomeAction::Options) => self
                .options
                .show(&self.prefs, crate::chrome::dialog::Placement::Window),
            Some(HomeAction::OpenSession(name)) => self.open_saved(&ctx, name),
            Some(action) => self.open_comparison(&ctx, action),
            None => {}
        }
        // 文件夹比较里打开的表格 / 十六进制文件对：新标签页。
        if let Some(action) = folder_open {
            match Self::comparison_view(&ctx, action) {
                Some(Ok(view)) => self.open_tab(view),
                Some(Err(e)) => match self.view_mut() {
                    View::FolderCompare(v) => v.set_message(format!("Cannot open: {e}")),
                    View::FolderSync(v) => v.folder.set_message(format!("Cannot open: {e}")),
                    _ => {}
                },
                None => {}
            }
        }
        self.options.ui(&ctx, &mut self.prefs);
        self.save_prefs(&ctx);
        match merge_action {
            Some(MergeAction::Home) => commands.push(TabCommand::Home),
            Some(MergeAction::NewTab) => commands.push(TabCommand::NewTab),
            Some(MergeAction::Close) => commands.push(TabCommand::Close),
            // 合并页自己已完成保存确认。
            Some(MergeAction::Exit) => commands.push(TabCommand::Exit(true)),
            None => {}
        }
        if let Some(action) = table_action {
            let command = match action {
                TableAction::Home => Some(TabCommand::Home),
                TableAction::Close => Some(TabCommand::Close),
                TableAction::NewTab => Some(TabCommand::NewTab),
                TableAction::Exit => Some(TabCommand::Exit(true)),
                TableAction::Using(reopen) => Self::reopen_using(reopen),
                TableAction::SaveSession { as_new } => {
                    save_request = Some(as_new);
                    None
                }
            };
            commands.extend(command);
        }
        if let Some(action) = view_action {
            commands.extend(match action {
                ViewAction::Home => Some(TabCommand::Home),
                ViewAction::Close => Some(TabCommand::Close),
                ViewAction::NewTab => Some(TabCommand::NewTab),
                ViewAction::Exit => Some(TabCommand::Exit(true)),
                ViewAction::CompareParentFolders { left, right } => {
                    Some(TabCommand::Open(View::FolderCompare(Box::new(
                        DirCompareView::open(&ctx, &left, &right, false, false),
                    ))))
                }
                // Compare Selection to Clipboard：新标签页比较两段内存文本。
                ViewAction::CompareTexts { left, right } => {
                    match TextCompareView::from_texts(&left, &right) {
                        Ok(v) => Some(TabCommand::Open(View::TextCompare(Box::new(v)))),
                        Err(e) => {
                            eprintln!("Cannot compare selection: {e}");
                            None
                        }
                    }
                }
                ViewAction::Using(reopen) => Self::reopen_using(reopen),
                ViewAction::SaveSession { as_new } => {
                    save_request = Some(as_new);
                    None
                }
            });
        }
        if let Some(action) = hex_action {
            let command = match action {
                HexAction::Home => Some(TabCommand::Home),
                HexAction::Close => Some(TabCommand::Close),
                HexAction::NewTab => Some(TabCommand::NewTab),
                HexAction::Exit => Some(TabCommand::Exit(true)),
                HexAction::Using(reopen) => Self::reopen_using(reopen),
                HexAction::SaveSession { as_new } => {
                    save_request = Some(as_new);
                    None
                }
            };
            commands.extend(command);
        }
        if let Some(as_new) = save_request {
            self.save_session(as_new);
        }
        self.save_dialog_ui(&ctx);
        if let Some((sync, paths)) = folder_switch {
            // 比较/同步互切沿用原位替换（同一会话换类型）。
            commands.push(TabCommand::Replace(if sync {
                View::FolderSync(Box::new(SyncView::open(&ctx, &paths[0], &paths[1])))
            } else {
                View::FolderCompare(Box::new(DirCompareView::open(
                    &ctx, &paths[0], &paths[1], false, false,
                )))
            }));
        }
        for command in commands {
            match command {
                TabCommand::Home => self.go_home(),
                TabCommand::NewTab => self.open_tab(View::Home(HomeView::new())),
                TabCommand::Close => self.remove_tab(&ctx, self.active),
                TabCommand::Exit(confirmed) => self.begin_exit(confirmed),
                TabCommand::Open(view) => {
                    self.bench = None;
                    self.open_tab(view);
                }
                TabCommand::Replace(view) => {
                    self.bench = None;
                    // 同一会话换类型：等待方仍等这个标签页。
                    let done = self.tabs[self.active].on_close.take();
                    self.tabs[self.active] = Tab::new(view);
                    self.tabs[self.active].on_close = done;
                }
            }
        }
        self.step_batch(&ctx);
        self.record_recent();
        // 页面级 Esc：菜单 / 对话框 / 查找条 / 单元格编辑器等弹层已在上方各自
        // 消费 Esc；帧末仍未被消费的 Esc 关闭当前标签页（等价于 Ctrl+W：脏页先弹
        // 保存确认），关闭最后一页即退出进程——多标签时一次 Esc 只关一页。
        if !self.exiting
            && prompting.is_none()
            && self.snapshot.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.close_tab(&ctx, self.active);
        }
        if self.exiting {
            ctx.request_repaint();
        }
        self.last_update_ms = started.elapsed().as_secs_f64() * 1e3;
        if let Some(log) = &mut self.frame_log {
            let view = match &self.tabs[self.active].view {
                View::Home(_) => "home",
                View::TextCompare(_) => "text",
                View::TableCompare(_) => "table",
                View::HexCompare(_) => "hex",
                View::FolderCompare(_) => "folder",
                View::FolderSync(_) => "sync",
                View::TextMerge(_) => "merge",
                View::TableMerge(_) => "table-merge",
            };
            log.record(started, self.last_update_ms as f32, view);
        }
        let mut dir_done = false;
        if let (Some(bench), View::FolderCompare(view)) =
            (&mut self.bench_dir, &self.tabs[self.active].view)
        {
            if bench.record(started.elapsed(), view) {
                println!("{}", bench.summary(view));
                self.exit_confirmed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                dir_done = true;
            } else {
                ctx.request_repaint();
            }
        }
        if dir_done {
            self.bench_dir = None;
        }
        let mut finished = false;
        if benchmark_ready {
            if let (Some(bench), View::TextCompare(view)) =
                (&mut self.bench, &self.tabs[self.active].view)
            {
                bench.record(started.elapsed(), frame_cpu, view.last_stats.rows_drawn);
                if bench.is_done() {
                    println!(
                        "{}",
                        bench.summary(
                            view.files[0].byte_len,
                            view.files[1].byte_len,
                            view.files[0].load_time,
                            view.files[1].load_time,
                            view.index_bytes()
                        )
                    );
                    self.exit_confirmed = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    finished = true;
                }
            }
        }
        if benchmark_ready {
            if let (Some(bench), View::TableCompare(view)) =
                (&mut self.bench, &self.tabs[self.active].view)
            {
                bench.record(started.elapsed(), frame_cpu, view.rows_drawn());
                if bench.is_done() {
                    println!(
                        "{}",
                        bench
                            .summary(
                                view.files[0].byte_len as usize,
                                view.files[1].byte_len as usize,
                                view.files[0].load_time,
                                view.files[1].load_time,
                                view.index_bytes()
                            )
                            .replace("bench.", "bench.table.")
                    );
                    println!("bench.table.last_frame_cells_drawn={}", view.cells_drawn());
                    self.exit_confirmed = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    finished = true;
                }
            }
        }
        if self.bench.is_some() {
            ctx.request_repaint();
        }
        if finished {
            self.bench = None;
        }
    }
}
impl eframe::App for MatchaApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::from(crate::chrome::theme::PANEL_BG).to_array()
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_remote(ctx);
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.snapshot.is_some() {
            input.time = Some(1.0);
            input.events.clear();
            // Whether the OS gives the snapshot window foreground focus varies
            // run to run; egui paints the text caret only in a focused
            // viewport, so pin it to unfocused for byte-stable captures.
            input.focused = false;
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.frame(ui, frame.info().cpu_usage);
    }
}
