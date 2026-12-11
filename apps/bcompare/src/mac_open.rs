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
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, sel, AllocAnyThread, DefinedClass};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter, NSString,
};
use std::path::PathBuf;

/// `kCoreEventClass` / `kAEOpenDocuments` / `keyDirectObject`（FourCharCode）。
const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
const OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

type OnOpen = Box<dyn Fn(Vec<PathBuf>)>;

pub struct Ivars {
    on_open: OnOpen,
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
            if !paths.is_empty() {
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
    fn a_single_file_descriptor_is_one_path() {
        assert_eq!(
            descriptor_paths(&file_descriptor("/tmp/a.txt")),
            [PathBuf::from("/tmp/a.txt")]
        );
    }
}
