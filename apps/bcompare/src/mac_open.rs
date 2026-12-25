//! macOS：接收 LaunchServices 投来的“打开文档”Apple Event（`kAEOpenDocuments`）。
//!
//! Finder / `open -a` 投递的每条 odoc 独立处理。同一次打开可能被拆成多条单文件事件；
//! 并发 Diff 会交错到达，无法从到达顺序或文件名还原请求。绝不跨事件配对。
//! P4V Diff 应通过 /usr/bin/env 执行包内的 matcha，一次调用传入左右两个参数。
//!
//! 安装时机：Apple 规定在 `applicationWillFinishLaunching` 里覆盖 NSApplication 的默认 odoc
//! 处理器——启动时携带的 odoc 正好在它之后、`applicationDidFinishLaunching` 之前派发。
//! winit 自己占着 NSApplication delegate，所以这里改为订阅该通知，不碰 winit/eframe 内部。
use bc_gui::remote::RemoteSender;
use bc_instance::{Request, Responder};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, sel, AllocAnyThread, DefinedClass};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter, NSString,
};

/// `kCoreEventClass` / `kAEOpenDocuments` / `keyDirectObject`（FourCharCode）。
const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
const OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

pub struct Ivars {
    sender: RemoteSender,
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
            let list: Option<Retained<NSAppleEventDescriptor>> =
                unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
            let paths = list.as_deref().and_then(descriptor_paths);
            match &paths {
                Some(paths) => trace(&format!("odoc {paths:?}")),
                None => trace("odoc rejected: invalid document list"),
            }
            open_documents(&self.ivars().sender, paths);
        }
    }
);

/// 订阅 `NSApplicationWillFinishLaunchingNotification`，届时接管 odoc。须在事件循环启动前、
/// 主线程调用；处理器常驻到进程结束。
pub fn install(sender: RemoteSender) {
    let handler = Handler::alloc().set_ivars(Ivars { sender });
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

/// 启动与打开文档事件的诊断记录（`~/Library/Logs/Matcha/launch.log`，Options › Logging 可关）。
/// 排查 P4V / Finder 交给 Matcha 的到底是命令行参数还是 odoc、交了几个文件。
pub fn trace(line: &str) {
    bc_gui::launch_log::trace(line);
}

/// 只把一条事件的完整参数交给 UI。拒绝时切回 Home 解释原因，不能让人把旧页误作新结果。
fn open_documents(sender: &RemoteSender, paths: Option<Vec<String>>) {
    let Some(args) = paths.filter(|paths| (2..=4).contains(&paths.len())) else {
        sender.show_error(
            "Open both files together. For P4V Diff, use:\n\
             Application: /usr/bin/env\n\
             Arguments: /Applications/Matcha.app/Contents/MacOS/matcha %1 %2",
        );
        return;
    };
    let request = Request {
        cwd: std::env::current_dir().unwrap_or_default(),
        args,
        wait: false,
    };
    super::accept(sender, request, Responder::new(std::io::sink()));
}

/// 列表从 1 开始编号。不能跳过坏项，否则三方合并可能悄悄变成两方比较。
fn descriptor_paths(list: &NSAppleEventDescriptor) -> Option<Vec<String>> {
    let count = list.numberOfItems();
    if count <= 0 {
        return file_path(list).map(|path| vec![path]);
    }
    (1..=count)
        .map(|i| list.descriptorAtIndex(i).as_deref().and_then(file_path))
        .collect()
}

fn file_path(item: &NSAppleEventDescriptor) -> Option<String> {
    let url = item.fileURLValue()?;
    if !url.isFileURL() {
        return None;
    }
    let path = url.path()?.to_string();
    std::path::Path::new(&path).is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::NSURL;

    fn file_descriptor(path: &str) -> Retained<NSAppleEventDescriptor> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        NSAppleEventDescriptor::descriptorWithFileURL(&url)
    }

    fn documents(paths: &[&str]) -> Retained<NSAppleEventDescriptor> {
        let list = NSAppleEventDescriptor::listDescriptor();
        for path in paths {
            list.insertDescriptor_atIndex(&file_descriptor(path), 0);
        }
        list
    }

    #[test]
    fn interleaved_single_documents_never_form_a_comparison() {
        let (sender, inbox) = bc_gui::remote::channel();
        // 实际 P4V 到达顺序：A 左、B 左、A 右、B 右。单个描述符与单项列表都不能挂起。
        for path in [
            "/tmp/README#4.md",
            "/tmp/builder#2.md",
            "/ws/README.md",
            "/ws/builder.md",
        ] {
            for item in [file_descriptor(path), documents(&[path])] {
                let paths = descriptor_paths(&item);
                assert_eq!(paths, Some(vec![path.to_owned()]));
                open_documents(&sender, paths);
            }
        }
        let messages = inbox.drain();
        assert_eq!(messages.len(), 8);
        assert!(messages.iter().all(Result::is_err));
    }

    #[test]
    fn complete_events_keep_their_pairs_and_order_even_between_singletons() {
        let (sender, inbox) = bc_gui::remote::channel();
        let pairs = [
            ["/tmp/a/索引#1.md", "/ws/a dir/索引.md"],
            ["/tmp/b/索引#2.md", "/ws/b/索引.md"],
        ];
        for paths in pairs {
            open_documents(
                &sender,
                descriptor_paths(&file_descriptor("/tmp/unrelated")),
            );
            open_documents(&sender, descriptor_paths(&documents(&paths)));
        }
        let mut messages = inbox.drain().into_iter();
        for [left, right] in pairs {
            assert!(messages.next().unwrap().is_err());
            let open = messages.next().unwrap().unwrap();
            assert_eq!(open.left, Some(left.into()));
            assert_eq!(open.right, Some(right.into()));
            assert!(open.merge.is_none());
        }
        assert!(messages.next().is_none());
    }

    #[test]
    fn invalid_descriptor_rejects_the_whole_list_instead_of_shifting_roles() {
        let list = documents(&["/tmp/base", "/tmp/theirs", "/tmp/local"]);
        list.insertDescriptor_atIndex(&NSAppleEventDescriptor::descriptorWithInt32(7), 2);
        assert_eq!(list.numberOfItems(), 3);
        assert_eq!(descriptor_paths(&list), None);
        let (sender, inbox) = bc_gui::remote::channel();
        open_documents(&sender, descriptor_paths(&list));
        open_documents(&sender, descriptor_paths(&documents(&[])));
        open_documents(
            &sender,
            descriptor_paths(&documents(&["/a", "/b", "/c", "/d", "/e"])),
        );
        let messages = inbox.drain();
        assert_eq!(messages.len(), 3);
        assert!(messages.iter().all(Result::is_err));
    }

    #[test]
    fn complete_merge_event_preserves_all_roles() {
        let (sender, inbox) = bc_gui::remote::channel();
        let paths = ["/tmp/base", "/tmp/theirs", "/tmp/mine", "/tmp/out"];
        for count in [3, 4] {
            open_documents(&sender, descriptor_paths(&documents(&paths[..count])));
            let open = inbox.drain().pop().unwrap().unwrap();
            let spec = open.merge.unwrap().spec;
            assert_eq!(spec.center, std::path::Path::new(paths[0]));
            assert_eq!(spec.right, std::path::Path::new(paths[1]));
            assert_eq!(spec.left, std::path::Path::new(paths[2]));
            assert_eq!(spec.output, (count == 4).then(|| paths[3].into()));
        }
    }
}
