//! macOS：接收 LaunchServices 投来的“打开文档”Apple Event（`kAEOpenDocuments`）。
//!
//! P4V 的 Diff 应用填 `/Applications/Matcha.app`、Finder 的“打开方式”、`open -a Matcha a b`
//! 都不经命令行参数，而是启动（或激活）Matcha.app 后发一个 odoc 事件，文件列表在事件里。
//! Info.plist 的 `CFBundleDocumentTypes` 让系统肯投递（否则直接弹“Matcha cannot open files
//! in the … format”），这里把事件里的文件交给回调，由调用方按普通参数开比较标签页。
//!
//! 安装时机：Apple 规定在 `applicationWillFinishLaunching` 里覆盖 NSApplication 的默认 odoc
//! 处理器——启动时携带的 odoc 正好在它之后、`applicationDidFinishLaunching` 之前派发。
//! winit 自己占着 NSApplication delegate，所以这里改为订阅该通知，不碰 winit/eframe 内部。
//!
//! 配对：P4V 实际执行 `/usr/bin/open -a Matcha.app <左> <右>`，两个文件不在同一目录时系统把它们
//! 拆成**两个**各含一个文件的 odoc（实测相隔约 90 ms）。所以单文件事件先记下，[`PAIR_WINDOW`]
//! 内到来的下一个单文件事件与它配成左右一对（先到为左）；一次带两个以上文件的事件直接交出。
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, sel, AllocAnyThread, DefinedClass};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter, NSString,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// `kCoreEventClass` / `kAEOpenDocuments` / `keyDirectObject`（FourCharCode）。
const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
const OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

type OnOpen = Box<dyn Fn(Vec<PathBuf>)>;

/// 两个单文件 odoc 之间允许的最大间隔（冷启动时第一个事件要等进程起来，留足余量）。
const PAIR_WINDOW: Duration = Duration::from_secs(3);

pub struct Ivars {
    on_open: OnOpen,
    pairing: RefCell<Pairing>,
}

/// 把拆开投递的单文件事件配成一对。
#[derive(Default)]
struct Pairing {
    pending: Option<(Instant, PathBuf)>,
}

impl Pairing {
    /// 收到一次事件的文件；返回要打开的参数（`None` = 先等另一半）。
    fn push(&mut self, now: Instant, mut paths: Vec<PathBuf>) -> Option<Vec<PathBuf>> {
        if paths.len() != 1 {
            self.pending = None;
            return (!paths.is_empty()).then_some(paths);
        }
        let path = paths.remove(0);
        match self.pending.take() {
            Some((at, first)) if now.duration_since(at) <= PAIR_WINDOW => Some(vec![first, path]),
            // 只有一个文件（Finder 单独打开一个）无从比较：系统已把 Matcha 提到前台，只记下等另一半。
            _ => {
                self.pending = Some((now, path));
                None
            }
        }
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "MatchaOpenDocumentsHandler"]
    #[ivars = Ivars]
    struct Handler;

    impl Handler {
        #[unsafe(method(applicationWillFinishLaunching:))]
        fn will_finish_launching(&self, _note: &NSNotification) {
            let manager = NSAppleEventManager::sharedAppleEventManager();
            let handler: &AnyObject = self;
            unsafe {
                let _: () = msg_send![
                    &*manager,
                    setEventHandler: handler,
                    andSelector: sel!(handleOpenDocuments:withReplyEvent:),
                    forEventClass: CORE_EVENT_CLASS,
                    andEventID: OPEN_DOCUMENTS
                ];
            }
        }

        #[unsafe(method(handleOpenDocuments:withReplyEvent:))]
        fn handle_open_documents(
            &self,
            event: &NSAppleEventDescriptor,
            _reply: &NSAppleEventDescriptor,
        ) {
            let paths = event_paths(event);
            trace(&format!("odoc {paths:?}"));
            let ready = self.ivars().pairing.borrow_mut().push(Instant::now(), paths);
            if let Some(paths) = ready {
                (self.ivars().on_open)(paths);
            }
        }
    }
);

/// 订阅 `NSApplicationWillFinishLaunchingNotification`，届时接管 odoc。须在事件循环启动前、
/// 主线程调用；处理器常驻到进程结束。`on_open` 在主线程上被调用，参数按事件里的顺序。
pub fn install(on_open: impl Fn(Vec<PathBuf>) + 'static) {
    let handler = Handler::alloc().set_ivars(Ivars {
        on_open: Box::new(on_open),
        pairing: RefCell::default(),
    });
    let handler: Retained<Handler> = unsafe { msg_send![super(handler), init] };
    let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
            &handler,
            sel!(applicationWillFinishLaunching:),
            Some(&name),
            None,
        );
    }
    // 通知中心与 Apple Event 管理器都不持有强引用。
    std::mem::forget(handler);
}

/// 启动与打开文档事件的诊断记录：`~/Library/Logs/Matcha/launch.log`（超过 256 KB 从头写）。
/// 排查 P4V / Finder 交给 Matcha 的到底是命令行参数还是 odoc、交了几个文件。
pub fn trace(line: &str) {
    use std::io::Write;
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let dir = PathBuf::from(home).join("Library/Logs/Matcha");
    let path = dir.join("launch.log");
    let fresh = std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024);
    let file = std::fs::create_dir_all(&dir).and_then(|()| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(!fresh)
            .write(true)
            .truncate(fresh)
            .open(&path)
    });
    if let Ok(mut file) = file {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        let _ = writeln!(file, "{secs:.3} pid={} {line}", std::process::id());
    }
}

/// odoc 事件的直接参数：文件 URL 列表（只有一个文件时也可能是单个描述符）。
fn event_paths(event: &NSAppleEventDescriptor) -> Vec<PathBuf> {
    let list: Option<Retained<NSAppleEventDescriptor>> =
        unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
    list.map(|list| descriptor_paths(&list)).unwrap_or_default()
}

fn descriptor_paths(list: &NSAppleEventDescriptor) -> Vec<PathBuf> {
    let count = list.numberOfItems();
    if count <= 0 {
        return file_path(list).into_iter().collect();
    }
    // Apple Event 列表从 1 开始编号。
    (1..=count)
        .filter_map(|i| list.descriptorAtIndex(i))
        .filter_map(|item| file_path(&item))
        .collect()
}

fn file_path(item: &NSAppleEventDescriptor) -> Option<PathBuf> {
    let path = item.fileURLValue()?.path()?;
    Some(PathBuf::from(path.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::NSURL;

    fn file_descriptor(path: &str) -> Retained<NSAppleEventDescriptor> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        NSAppleEventDescriptor::descriptorWithFileURL(&url)
    }

    #[test]
    fn reads_every_file_of_an_open_documents_list_in_order() {
        let list = NSAppleEventDescriptor::listDescriptor();
        list.insertDescriptor_atIndex(&file_descriptor("/tmp/INDEX#1.md"), 0);
        list.insertDescriptor_atIndex(&file_descriptor("/tmp/b dir/INDEX.md"), 0);
        assert_eq!(
            descriptor_paths(&list),
            [
                PathBuf::from("/tmp/INDEX#1.md"),
                PathBuf::from("/tmp/b dir/INDEX.md")
            ]
        );
    }

    #[test]
    fn single_file_events_from_p4v_pair_up_left_then_right() {
        // P4V：`open -a Matcha.app <depot 临时文件> <工作区文件>`，两个目录不同 → 两个 odoc。
        let left = PathBuf::from("/private/tmp/sun(p4v)/depot/SKILL#1.md");
        let right = PathBuf::from("/Users/sun/Perforce/ws/SKILL.md");
        let t0 = Instant::now();
        let mut pairing = Pairing::default();
        assert_eq!(pairing.push(t0, vec![left.clone()]), None);
        assert_eq!(
            pairing.push(t0 + Duration::from_millis(90), vec![right.clone()]),
            Some(vec![left, right])
        );
        // 配对后清空：下一次比较重新开始。
        assert_eq!(
            pairing.push(t0 + Duration::from_secs(4), vec!["/a".into()]),
            None
        );
    }

    #[test]
    fn a_stale_single_file_does_not_pair_with_a_later_one() {
        let t0 = Instant::now();
        let mut pairing = Pairing::default();
        assert_eq!(pairing.push(t0, vec!["/old".into()]), None);
        let later = t0 + PAIR_WINDOW + Duration::from_millis(1);
        assert_eq!(pairing.push(later, vec!["/a".into()]), None);
        assert_eq!(
            pairing.push(later + Duration::from_millis(50), vec!["/b".into()]),
            Some(vec!["/a".into(), "/b".into()])
        );
    }

    #[test]
    fn a_multi_file_event_opens_at_once_and_drops_a_pending_half() {
        let t0 = Instant::now();
        let mut pairing = Pairing::default();
        assert_eq!(pairing.push(t0, vec!["/x".into()]), None);
        let both: Vec<PathBuf> = vec!["/a".into(), "/b".into()];
        assert_eq!(pairing.push(t0, both.clone()), Some(both));
        assert_eq!(pairing.push(t0, vec!["/c".into()]), None);
        assert_eq!(pairing.push(t0, vec![]), None);
    }

    #[test]
    fn a_single_file_descriptor_is_one_path() {
        assert_eq!(
            descriptor_paths(&file_descriptor("/tmp/a.txt")),
            [PathBuf::from("/tmp/a.txt")]
        );
    }
}
