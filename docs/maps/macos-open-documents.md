# macOS 外部调用入口：LaunchServices“打开文档”事件 → Matcha 比较标签页

> 本地图描述 2026-12-11 之后（提交 `d7ea2d3`）的现状。行号以该提交为准；代码挪动后以函数名搜索为准。
> 来龙去脉见交接卡 [2026-12-11-macos-p4v-open-documents-pairing](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md)。

## 它是什么

macOS 上，P4V、Finder“打开方式”、`open -a Matcha.app a b` 都不通过命令行参数把文件交给 Matcha，而是由 LaunchServices 发“打开文档”Apple Event（下称 **odoc**，`kCoreEventClass='aevt'` / `kAEOpenDocuments='odoc'`）。这块东西负责：

1. **让系统肯投递**：Matcha.app 的 `Info.plist` 声明能打开任意文件和文件夹（`tools/xtask/src/main.rs:155–:164`）。
2. **在进程里接住 odoc**：`apps/bcompare/src/mac_open.rs` 在 `applicationWillFinishLaunching` 时向 `NSAppleEventManager` 注册处理器，把事件里的文件 URL 转成路径。
3. **把拆开投递的文件配回一对**：两个文件不在同一目录时系统发两条单文件 odoc；`Pairing`（`mac_open.rs:40–:63`）3 秒内把它们配成 `[先到, 后到]`。
4. **交给已有的“转交”路径开标签页**：`open_documents`（`apps/bcompare/src/main.rs:480`）把路径包成和“第二个实例转交参数”完全相同的 `Request`，调用 `accept`（`main.rs:494`）→ `RemoteOpen` → UI 线程 `open_remote` 开比较。
5. **诊断**：每次启动的 argv 与每条 odoc 写进 `~/Library/Logs/Matcha/launch.log`（`mac_open.rs:126` → `crates/bc-gui/src/launch_log.rs`；Options › Logging 可关，默认开）。

输入：LaunchServices 发来的 odoc（文件 URL 列表），或命令行参数。
输出：Matcha 窗口里的比较（或合并）标签页；一行行诊断日志。

只在 macOS 编译（`main.rs:43–:44` `#[cfg(target_os = "macos")] mod mac_open;`）。Windows 不经过这里。

### 四条“把文件交给 Matcha”的通道

| 通道 | 谁会这样做 | 文件在哪 | Matcha 现在的表现 |
|---|---|---|---|
| 直接执行 `…/MacOS/matcha a b` | 终端、脚本 | argv | 新进程新窗口开比较（macOS 无单实例） |
| `open -a Matcha.app --args a b`，Matcha **未运行** | 少数工具 | argv | 同上 |
| `open -a Matcha.app --args a b`，Matcha **已运行** | 少数工具 | **被系统丢弃** | 只把窗口提到前台（Matcha 无能为力） |
| `open -a Matcha.app a b`（**P4V 实测**）、Finder 打开方式 | P4V、Finder | odoc 事件（可能拆成多条） | 本地图描述的路径：开比较标签页 |

### 容易混淆的东西

| 名字 | 是什么 | 不是什么 |
|---|---|---|
| odoc 事件 | LaunchServices 发给 app 的 Apple Event，文件列表在 `keyDirectObject('----')` 参数里 | 不是命令行参数；冷启动时 argv 为空 |
| `CFBundleDocumentTypes` | Info.plist 里“我能打开哪些文件”的声明；没有它系统直接弹“X cannot open files in the Y format” | 不是“默认打开程序”；`LSHandlerRank=Alternate` 保证不抢默认 |
| `Handler`（ObjC 类 `MatchaOpenDocumentsHandler`） | 本模块自定义的 NSObject 子类，既是通知观察者，也是 odoc 处理器 | 不是 `NSApplication` 的 delegate（delegate 归 winit 的 `WinitApplicationDelegate`） |
| `Pairing` | 把两条单文件 odoc 配成一对 | 不收集 3 个以上的文件；不按路径判断左右 |
| `open_documents` | odoc → `Request` → `accept` 的适配函数 | 不是单实例转交：没有管道、没有第二个进程 |
| 单实例（`bc-instance`） | Windows 上：互斥体 + 命名管道，后来的进程把参数转交给常驻进程 | **macOS 上是空实现**：`claim` 总返回 Primary（`crates/bc-instance/src/lib.rs:155–:159`），`connect` 返回 Unsupported（`:194–:200`），每个进程都自己开窗口 |
| “已运行时开新标签页” | macOS 上靠 **LaunchServices 把 odoc 投给已在运行的 Matcha.app 进程** | 不是靠 `bc-instance` |
| `launch.log` | `~/Library/Logs/Matcha/launch.log`，诊断日志；Options › Logging 可关、可改位置和大小上限（默认开、256 KB，`logging.launch-log*`），写入在 `crates/bc-gui/src/launch_log.rs` | 不是崩溃日志；只记 `start` 和 `odoc` 两类行 |

## 为什么是现在这样

| 决定 | 更直觉的做法 | 取舍 | 谁定的 |
|---|---|---|---|
| 声明 `public.item`、`Viewer`、`LSHandlerRank=Alternate` | 学 Beyond Compare 用 `CFBundleTypeExtensions=["*"]` | `public.item` 是现代 UTI 写法，覆盖文件和文件夹；`Alternate` 只进“打开方式”列表、不抢默认 | AI（[交接卡](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md) 决定 1） |
| 订阅 `NSApplicationWillFinishLaunchingNotification`，再用 `NSAppleEventManager` 覆盖 odoc 处理器 | 实现 `application:openURLs:` delegate 方法 | delegate 归 winit（`WinitApplicationDelegate` 只实现 didFinishLaunching/willTerminate），类在 `eframe::run_native` 内部注册后立即 `run`，没有插手时机；通知可由任何对象订阅，Apple 文档规定的覆盖时机正是 willFinishLaunching——启动携带的 odoc 在它之后、didFinishLaunching 之前派发 | AI（决定 2） |
| `msg_send!` 直接传 `u32` FourCharCode | 用 `objc2-foundation` 的强类型方法 | 强类型版需要 `objc2-core-services` 特性和额外 crate | AI（决定 3） |
| odoc 走 `accept` + `Responder::new(io::sink())` | 在 `mac_open` 里直接构造 `RemoteOpen` | 复用全部解析／路由（2 = 比较，3/4 = 合并，同一对路径复用已开标签页）；代价是解析错误被静默吞掉 | AI（决定 4） |
| 所有 `run_gui` 路径都安装处理器（含 `/solo`、开发运行） | 只在单实例 Primary 时装 | macOS 上每个进程都是 Primary，都可能收到 odoc；没有通道时自建 channel | AI（决定 5） |
| 配对：3 秒、先到为左、孤立单文件不开东西 | 收集静默窗口内所有文件再一次交出 | 实测间隔 13–183 ms；P4V Diff 只有两个文件；收集法会给每次 Diff 加固定延迟。**代价：P4V Merge（4 个文件）会被配错**，待拍板 | AI（决定 6），合并问题待你拍板 |
| 诊断日志常开 | 环境变量开关 | 一次小文件追加写；这次问题就是靠它定位的 | AI（决定 7），待你拍板 |

## 模块关系

```mermaid
flowchart LR
    subgraph pkg["打包 tools/xtask"]
        IP["info_plist()<br/>CFBundleDocumentTypes"]
    end
    subgraph app["apps/bcompare"]
        MAIN["main.rs<br/>main / run_gui / single_instance"]
        OD["main.rs<br/>open_documents"]
        ACC["main.rs<br/>accept"]
        MO["mac_open.rs<br/>install / Handler / Pairing / trace"]
    end
    subgraph gui["crates/bc-gui"]
        RM["remote.rs<br/>RemoteSender / RemoteInbox / RemoteOpen"]
        APP["app.rs<br/>MatchaApp::poll_remote / open_remote"]
    end
    subgraph sys["macOS"]
        LS["LaunchServices"]
        AEM["NSAppleEventManager"]
        NC["NSNotificationCenter"]
    end
    IP -->|"写进 Matcha.app"| LS
    MAIN -->|"install(回调)"| MO
    MO -->|"addObserver"| NC
    MO -->|"setEventHandler odoc"| AEM
    LS -->|"odoc"| AEM
    AEM -->|"handleOpenDocuments"| MO
    MO -->|"on_open(paths)"| OD
    OD --> ACC
    ACC -->|"RemoteSender::send"| RM
    RM -->|"RemoteInbox::drain"| APP
```

## 主路径：P4V Diff，Matcha 未运行（冷启动）

真实场景：P4V 对 `audit-flowgraph.js` 做 Diff。P4V 执行
`/usr/bin/open -a /Applications/Matcha.app /tmp/sun(p4v)/…/audit-flowgraph#1.js /Users/sun/Perforce/…/audit-flowgraph.js`。

```mermaid
sequenceDiagram
    participant P4V
    participant LS as LaunchServices
    participant M as main()
    participant RG as run_gui
    participant MO as mac_open (Handler)
    participant AK as AppKit/winit
    participant OD as open_documents/accept
    participant UI as MatchaApp

    P4V->>LS: /usr/bin/open -a Matcha.app L R
    LS->>LS: 查 CFBundleDocumentTypes（public.item 命中）
    LS->>M: 启动 MacOS/matcha，argv 为空
    M->>M: trace("start ppid=1 args=[]")
    M->>M: route → Route::SingleInstance → single_instance
    M->>RG: Primary：channel()，sender 克隆给监听，(sender, inbox) 交 run_gui
    RG->>MO: install(回调持有 sender)
    MO->>MO: 建 Handler，订阅 WillFinishLaunching
    RG->>AK: bc_gui::run_with_remote(options, Some(inbox))
    AK->>MO: applicationWillFinishLaunching 通知
    MO->>AK: setEventHandler(odoc → handleOpenDocuments)
    LS->>MO: odoc [L]
    MO->>MO: trace("odoc [L]")；Pairing.push → None（挂起 L）
    LS->>MO: odoc [R]（+183 ms）
    MO->>MO: trace("odoc [R]")；Pairing.push → Some([L, R])
    MO->>OD: on_open([L, R])
    OD->>OD: Request{cwd, args:[L,R], wait:false} → accept
    OD->>OD: CliArgs::parse_in → Invocation::Files(L, R)
    OD->>UI: RemoteSender::send(RemoteOpen{left:L, right:R})（UI 未建，排队）
    AK->>UI: didFinishLaunching → 建窗口，attach_remote → request_repaint
    UI->>UI: logic → poll_remote → drain → open_remote
    UI->>UI: comparison_view(L, R) → open_tab；Focus
```

逐跳：

| # | 位置 | 传了什么 / 状态怎么变 |
|---|---|---|
| 1 | `tools/xtask/src/main.rs:155–:164` | 打包时写入 `CFBundleDocumentTypes`；`lsregister` 后 LaunchServices 认为 Matcha 能开 `public.item`。缺了它，第 2 跳就弹“cannot open files in the … format”，Matcha 根本不会启动 |
| 2 | （系统） | P4V 的 `open -a` 让 LaunchServices 启动 `Contents/MacOS/matcha`，**argv 为空**，父进程是 launchd（ppid=1） |
| 3 | `apps/bcompare/src/main.rs:75–:80` | `mac_open::trace` 记 `start ppid=1 args=[]` |
| 4 | `apps/bcompare/src/routing.rs:185–:197` | 没有参数、没有开发开关 → `Route::SingleInstance`（routing 测试 `routed(&[]) == SingleInstance`，`routing.rs:400`） |
| 5 | `apps/bcompare/src/main.rs:174–:180` → `:415` | `single_instance(launch, args=[], wait=false)`；macOS 上 `bc_instance::claim` 恒为 Primary（`crates/bc-instance/src/lib.rs:155–:159`） |
| 6 | `apps/bcompare/src/main.rs:425–:431` | `bc_gui::remote::channel()` 得到 `(sender, inbox)`；`sender.clone()` 给 `bc_instance::serve`（macOS 上是空实现，立即 `Ok`），原件和 inbox 一起交 `run_gui` |
| 7 | `apps/bcompare/src/main.rs:389–:399` | `run_gui`：macOS 分支 `mac_open::install(move \|paths\| open_documents(&sender, paths))`，`remote = Some(inbox)` |
| 8 | `apps/bcompare/src/mac_open.rs:105–:121` | 建 `Handler`（ivars：回调 + `RefCell<Pairing>`），订阅 `NSApplicationWillFinishLaunchingNotification`，`mem::forget` 常驻 |
| 9 | `crates/bc-gui/src/lib.rs:114–:125` | `eframe::run_native`：winit 建事件循环、设自己的 delegate、`[NSApp run]` → `finishLaunching` |
| 10 | `apps/bcompare/src/mac_open.rs:73–:84` | 收到 willFinishLaunching 通知：`NSAppleEventManager setEventHandler:self andSelector:handleOpenDocuments:withReplyEvent: forEventClass:'aevt' andEventID:'odoc'`，覆盖 AppKit 默认处理器 |
| 11 | `apps/bcompare/src/mac_open.rs:88–:99` → `:151–:172` | 第一条 odoc：取 `'----'` 参数 → 列表 1 项 → `fileURLValue().path()` → `["/private/tmp/sun(p4v)/…#1.js"]`（注意 `/tmp` 被解析成 `/private/tmp`） |
| 12 | `apps/bcompare/src/mac_open.rs:94` | `trace("odoc [L]")` |
| 13 | `apps/bcompare/src/mac_open.rs:48–:62` | `Pairing.push(now, [L])`：单文件、无挂起 → `pending = Some((now, L))`，返回 `None` |
| 14 | 同上 | 第二条 odoc（+183 ms）：单文件、有挂起且 ≤ 3 s → 返回 `Some([L, R])`，`pending` 已被 `take()` 清空 |
| 15 | `apps/bcompare/src/mac_open.rs:96–:98` → `main.rs:480–:490` | 回调 → `open_documents`：`Request { cwd: 进程 cwd（LaunchServices 启动时为 /）, args: [L, R], wait: false }`，`Responder::new(io::sink())` |
| 16 | `apps/bcompare/src/main.rs:494–:546` | `accept`：`CliArgs::parse_in` → 两个绝对路径；在 unix 上 `/` 开头且不是已知开关的参数按路径处理（`crates/bc-script/src/cli.rs:596`）→ `Invocation::Files(L, R)`；`comparison_pair` → `(Some(L), Some(R))`；`sender.send(RemoteOpen{…, done: None})`；回复 0 写进 sink |
| 17 | `crates/bc-gui/src/remote.rs:44–:50` | `send`：进 mpsc；此时 UI 还没建，`waker` 为空，不唤醒——请求排队 |
| 18 | `crates/bc-gui/src/lib.rs:121` → `crates/bc-gui/src/app.rs:441–:444` → `remote.rs:61–:64` | 窗口建好后 `attach_remote`：记下 `egui::Context`，`request_repaint()`，排队的请求下一帧被处理 |
| 19 | `crates/bc-gui/src/app.rs:1579–:1581` → `:446–:451` | 每帧 `logic` → `poll_remote` → `drain` → `open_remote` |
| 20 | `crates/bc-gui/src/app.rs:505–:531` | 不是已开的同一对 → `comparison_view(ctx, home::routed(L, R))` → `open_tab`；最后 `Minimized(false)` + `Focus`（`:539–:540`） |

### 分支：Matcha 已运行（热）

第 2–10 跳不发生：LaunchServices 把 odoc 直接投给正在运行的 Matcha.app 进程（处理器已装好）。第 11–20 跳相同，只是第 17 跳 `waker` 已有 context，`send` 立即 `request_repaint()` 唤醒 UI。实测两条 odoc 间隔 13 ms，同一进程新开标签页。

### 分支：同一目录的两个文件 / Finder 一次选中两个

系统只发**一条** odoc，列表里两项（`descriptor_paths` 走 `1..=count`，`mac_open.rs:142–:146`）。`Pairing.push` 收到 2 个文件 → 清掉挂起、原样交出（`:49–:52`）。

### 失败路径：修复前发生了什么（用于理解症状）

```mermaid
flowchart TD
    A["P4V: open -a Matcha.app L R"] --> B{"Info.plist 有<br/>CFBundleDocumentTypes?"}
    B -- "没有（254f32a 之前）" --> C["系统弹框：Matcha cannot open files<br/>in the “Markdown” format；Matcha 不启动"]
    B -- 有 --> D{"进程里有<br/>odoc 处理器?"}
    D -- "没有" --> E["文件被丢弃：只开 Home"]
    D -- 有 --> F{"L、R 同一目录?"}
    F -- 是 --> G["一条 odoc [L, R] → 比较"]
    F -- "否（P4V 必然如此）" --> H{"有 Pairing?<br/>（d7ea2d3 之后）"}
    H -- "没有（d7ea2d3 之前）" --> I["两条单文件 odoc，各自 accept：<br/>Invocation::Single → open_remote 的 _ 分支<br/>只发 Focus → 只看到 Home"]
    H -- 有 --> J["配成 [L, R] → 比较"]
```

单文件为什么只提前台：`CliArgs` 对一个路径解析成 `Invocation::Single`（`crates/bc-script/src/cli.rs:209`），`comparison_pair` 只认 `Files`/`Folders`（`apps/bcompare/src/routing.rs:323–:328`），于是 `RemoteOpen{left: None, right: None}` 进 `open_remote` 的 `_` 分支（`crates/bc-gui/src/app.rs:533–:537`），之后只有 `Focus`（`:540`）。

## Pairing 的状态

```mermaid
stateDiagram-v2
    [*] --> Empty
    Empty --> Pending: 单文件 P（记下时间）
    Pending --> Empty: 单文件 Q，距 P ≤ 3 s / 交出 [P, Q]
    Pending --> Pending: 单文件 Q，距 P > 3 s / 丢弃 P，改挂 Q
    Pending --> Empty: ≥2 个文件的事件 / 原样交出，丢弃 P
    Empty --> Empty: ≥2 个文件的事件 / 原样交出
    Empty --> Empty: 空事件 / 忽略
    Pending --> Empty: 空事件 / 丢弃 P
```

代码：`apps/bcompare/src/mac_open.rs:48–:62`；测试 `:198` 起三个 `Pairing` 测试。
注意最后一条：空事件也走 `paths.len() != 1` 分支，会清掉挂起的一半（`:49–:51`）。实际上 `handle_open_documents` 不会因为空事件提前返回。

## 不变量

1. **Info.plist 必须声明文档类型。** 破坏后：系统在 Matcha 启动前弹“cannot open files in the … format”。保护：xtask 测试断言 `CFBundleDocumentTypes`、`public.item`、`Alternate`（`tools/xtask/src/main.rs:380–:382`）。改 Info.plist 后已安装的 app 要 `lsregister -f` 才生效。
2. **odoc 处理器必须在 `applicationWillFinishLaunching` 时（或之后、启动 odoc 派发之前）注册。** 早于它可能被 AppKit 的默认处理器覆盖；晚于 didFinishLaunching 会漏掉启动时那条 odoc。保护：只靠 `install` 在 `run_with_remote` 之前调用（`main.rs:396–:399`）。
3. **`Handler` 对象必须活到进程结束。** 通知中心和 Apple Event 管理器都不持有强引用；被释放后收到事件会访问野指针。保护：`std::mem::forget(handler)`（`mac_open.rs:121`）。
4. **`install` 每个进程只调一次。** 调两次会注册两个观察者，后注册的那个最终成为 odoc 处理器，前一个的 `Pairing` 永远收不到事件（不会出错，但浪费）。现状：`run_gui` 每进程只调用一次。
5. **odoc 回调在主线程上运行，不能阻塞。** 它在 AppKit 事件分发里执行；`accept` 只做解析和一次 `mpsc::send`。如果以后在回调里做 IO 或等待，会卡住整个界面。
6. **左右顺序 = 事件到达顺序 = `open` 的参数顺序。** P4V `%1`（depot 版本）在左。这一条**依赖系统行为**，没有文档保证（交接卡“尚未验证的假设”第 3 条）。
7. **非 macOS 平台行为不变。** `run_gui` 的非 macOS 分支只取 inbox（`main.rs:401–:402`）。

## 待决与未验证

（每条解决后删除。）

- **待拍板：P4V Merge 在 macOS 上会被配成两个比较。** [交接卡](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md)“需要我拍板的事”第 1 条。
- **未验证：“不同目录 → 拆开”的确切规则。** 同上“尚未验证的假设”第 2 条。
- **未验证：拆开后的顺序总等于参数顺序。** 同上第 3 条。
- **未验证：3 秒窗口内 Finder 单文件 + P4V Diff 会误配。** 同上第 4 条。
- **未验证：Windows 构建。** 同上第 5 条。
- **未验证：Finder“打开方式”列表。** 同上第 6 条。

## 怎么亲眼看到它工作

**看日志（最快）**

```sh
: > ~/Library/Logs/Matcha/launch.log
# 在 P4V 里点一次 Diff，或：
/usr/bin/open -a /Applications/Matcha.app /tmp/x/a.txt ~/b.txt
cat ~/Library/Logs/Matcha/launch.log
```

预期（冷启动、不同目录）：

```
<时间> pid=<N> start ppid=1 args=[]
<时间> pid=<N> odoc ["/private/tmp/x/a.txt"]
<时间> pid=<N> odoc ["/Users/<你>/b.txt"]
```

搜这些原文判断走了哪条通道：`args=[]` + `odoc` = 文档事件；`args=["…", "…"]` 且没有 `odoc` = 命令行参数；只有 `start`、没有 `odoc` = 文件没投进来（查 Info.plist / lsregister）。

**看 P4V 实际执行了什么**

```sh
cat > /tmp/watch.sh <<'EOF'
#!/bin/sh
out=/tmp/watch.log; : > "$out"
end=$(( $(date +%s) + 900 ))
while [ "$(date +%s)" -lt "$end" ]; do
  ps -axo pid=,ppid=,args= | grep -E '(/usr/bin/open|MacOS/matcha|[ /]open )' | grep -v grep >> "$out"
  sleep 0.05
done
EOF
chmod +x /tmp/watch.sh && /tmp/watch.sh &
# 先自己 open -a 一次确认能记录，再在 P4V 里操作
sort -u /tmp/watch.log
```

预期：`… /usr/bin/open -a /Applications/Matcha.app <%1> <%2>`。

**看系统是否认得文档类型**

```sh
plutil -p /Applications/Matcha.app/Contents/Info.plist | grep -A8 CFBundleDocumentTypes
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f /Applications/Matcha.app
```

**跑测试**

```sh
cargo test -p bcompare --bin matcha mac_open   # 预期 5 passed
cargo test -p xtask                            # 预期 4 passed
```

**下断点**（`rust-lldb` 附加到 `/Applications/Matcha.app/Contents/MacOS/matcha`，或在 debug 版上运行；注意 debug 版不是 .app，收不到 odoc——要把 debug 二进制拷进一个 .app 包里或用 `cargo xtask dist --debug` 后安装）：

- `mac_open::Pairing::push` —— 条件 `paths.len() == 1`，看 `pending` 的变化；
- `matcha::open_documents` —— 看最终交出的 `paths` 顺序；
- `bc_gui::app::MatchaApp::open_remote` —— 看 `left`/`right` 是否都为 `Some`。

## 相关文档

- 功能文档：[`docs/features/gui-shell.md`](../features/gui-shell.md)“macOS 打开文档事件”一条；P4V 合并配置：[`docs/features/text-merge.md`](../features/text-merge.md)“P4V 配置”。
- 单实例协议（Windows）：`crates/bc-instance`。
- 打包与安装：[`.agents/skills/matcha-publish/SKILL.md`](../../.agents/skills/matcha-publish/SKILL.md)。

## 相关交接卡

- 2026-12-11 [macos-p4v-open-documents-pairing](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md)：P4V 报“cannot open files in the Markdown format”与“只开主页”两轮排障；声明文档类型、接管 odoc、配对拆开的单文件事件、加启动诊断日志。
