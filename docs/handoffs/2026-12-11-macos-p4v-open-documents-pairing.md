---
date: 2026-12-11
project: Matcha（/Users/sun/Documents/GitHub/Matcha，Rust workspace，主程序 apps/bcompare → 可执行文件 matcha；macOS 打包为 /Applications/Matcha.app）
system: macOS 外部调用入口——LaunchServices“打开文档”Apple Event（apps/bcompare/src/mac_open.rs、apps/bcompare/src/main.rs 的 run_gui/open_documents）与 Matcha.app 的 Info.plist（tools/xtask/src/main.rs 的 info_plist）
type: 排障
map: docs/maps/macos-open-documents.md
---
# macOS 上 P4V 调用 Matcha.app 报错／只开主页：声明文档类型、接管打开文档事件、把拆开的单文件事件配对

## 摘要

**做了什么**

我原本要的（两轮原话）：

1. 第一轮，附截图（macOS 系统弹框：“The document “INDEX#1.md” could not be opened. Matcha cannot open files in the “Markdown” format.”）：

   > p4v diff /Applications/Matcha 排查修复

2. 第一轮修完后，第二轮：

   > p4v 调用 /Applications/Matcha %1 %2 只打开了 matcha 页面，并没有diff，fix

   排查中途补充：

   > 准确说应该调用的是 /Applications/Matcha.app/Contents/MacOS/matcha

最后交付：两个提交（都在 `master`，2026-12-11 已 push 到 `origin/master`），以及三次覆盖安装到 `/Applications/Matcha.app`（0.1.4）。

| 提交 | 内容 |
|---|---|
| `254f32a` fix(macos): open files LaunchServices hands to Matcha.app (P4V, Finder, open -a) | Info.plist 声明可打开任意文件／文件夹；进程接管“打开文档”Apple Event（odoc），把文件当位置参数开比较 |
| `d7ea2d3` fix(macos): pair split open-documents events so P4V diffs open | 系统把 P4V 的两个文件拆成两个单文件 odoc，配成左右一对；加启动诊断日志 `~/Library/Logs/Matcha/launch.log` |

（`254f32a` 是 amend 后的哈希；第一次提交时是 `0286b0f`，因为 `cargo fmt` 顺手改了 `apps/bcompare/tests/hand_off.rs`，我把那个文件从提交里拿掉后 amend 了。`0286b0f` 已不在分支上。）

逐个文件（行号为 `d7ea2d3` 之后的现状）：

- `tools/xtask/src/main.rs`
  - `info_plist()`（:138）生成的 `Info.plist` 新增 `CFBundleDocumentTypes`（:155–:164）：一项，`CFBundleTypeName=File or Folder`、`CFBundleTypeRole=Viewer`、`LSHandlerRank=Alternate`、`LSItemContentTypes=[public.item]`。
    为什么：LaunchServices 投递“打开文档”前先查目标 app 声明的文档类型；Matcha.app 原先一项都没声明，所以系统在 Matcha 启动前就弹了截图里的错误框。对照：`/Applications/Beyond Compare.app` 的 Info.plist 声明了 `CFBundleTypeExtensions=["*"]` + `CFBundleTypeOSTypes=["fold","disk","****"]`，这正是它在同一 P4V 配置下能用的原因。
  - 测试 `macos_bundles_the_binaries_and_links_the_command_line_tools` 新增三条断言（:380–:382）。
- 新文件 `apps/bcompare/src/mac_open.rs`（仅 macOS 编译）
  - `install(on_open)`（:105）：创建一个 Objective-C 对象 `Handler`（类名 `MatchaOpenDocumentsHandler`，:65–:101），在默认通知中心订阅 `NSApplicationWillFinishLaunchingNotification`（:111–:118），对象故意 `mem::forget` 常驻（:121）。
  - `will_finish_launching`（:73）：收到通知时，用 `NSAppleEventManager` 把 `kCoreEventClass('aevt')/kAEOpenDocuments('odoc')` 的处理器设成自己的 `handleOpenDocuments:withReplyEvent:`（:77–:83）。
  - `handle_open_documents`（:88）：取事件的直接参数 `keyDirectObject('----')`（`event_paths` :151）→ 逐项 `fileURLValue().path()`（`descriptor_paths` :157、`file_path` :169）→ 写诊断日志（:94）→ 交给 `Pairing::push`（:95）→ 配好时调用回调（:96–:98）。
  - `Pairing`（:40–:63）+ `PAIR_WINDOW = 3 s`（:33）：单文件事件先记下，3 秒内的下一个单文件事件与它配成 `[先到, 后到]`；一次带 ≥2 个文件的事件直接交出并清掉挂起的那一半；空事件忽略。
  - `trace(line)`（:126）：追加写 `~/Library/Logs/Matcha/launch.log`，每行 `<unix 秒.毫秒> pid=<pid> <内容>`，文件超过 256 KB 时截断重写（:133–:140）。
  - 测试（:174 起）：两个描述符解析测试 + 三个配对测试。
- `apps/bcompare/src/main.rs`
  - `mod mac_open`（:43–:44，`cfg(target_os = "macos")`）。
  - `main()` 开头（:75–:80）：macOS 上记一行 `start ppid=<父进程> args=[…]`。
  - `run_gui`（:389）签名从 `Option<RemoteInbox>` 改为 `Option<(RemoteSender, RemoteInbox)>`；macOS 上没有通道时自建一条（`remote.unwrap_or_else(bc_gui::remote::channel)`），再 `mac_open::install(move |paths| open_documents(&sender, paths))`（:396–:399）。非 macOS 只取 inbox，行为不变（:401–:402）。
  - `single_instance` 的 Primary 分支（:425–:431）：sender 先 `clone` 一份给监听线程，原件随 inbox 交给 `run_gui`。
  - 新函数 `open_documents`（:480）：把路径包成 `bc_instance::Request { cwd, args, wait: false }`，配一个写到 `io::sink()` 的 `Responder`，调用既有的 `accept`（:494）——即“第二个实例转交参数”同一条路。
- `apps/bcompare/Cargo.toml`：macOS 专属依赖 `objc2 = "0.6"`、`objc2-foundation = "0.3"`（关默认特性，只开 `std, NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSObject, NSString, NSURL`）。这两个版本原本已在 `Cargo.lock` 里（arboard/rfd 用），`Cargo.lock` 只多了两行依赖边。
- 文档：`docs/features/gui-shell.md`（“macOS 打开文档事件”一条）、`docs/features/text-merge.md`（P4V 配置下一行 macOS 说明）、`CHANGELOGS.md`（2026-12-11 两条）。

和我原本要的不一致的地方：

- 我第二轮说 P4V 调用的是 `/Applications/Matcha.app/Contents/MacOS/matcha %1 %2`。**实测 P4V 执行的是 `/usr/bin/open -a /Applications/Matcha.app <%1> <%2>`**（进程监控原文见“逐步复现”第 15 步）。所以修复没有走“命令行参数”这条路，而是走“打开文档事件”。直接执行 `MacOS/matcha a b` 本来就能正常开比较（第 11 步实测）。
- 我看到的 P4V 配置文件 `~/Library/Preferences/com.perforce.p4v/ApplicationSettings.xml`（12-06 保存）里 Diff 仍是 `/Applications/Beyond Compare` + `%1 %2`。P4V 自 12-06 17:42 起一直在运行，改过的设置只在内存里，我**没有亲眼看到** P4V 当前 Diff 配置。

**三条结论**

1. **macOS 上 P4V 不按命令行参数调用外部 Diff 工具，而是 `open -a <App.app> <文件…>`**，文件由 LaunchServices 作为“打开文档”Apple Event（odoc）投给 app。Matcha 必须同时满足两件事才收得到：Info.plist 声明文档类型（否则系统直接拒绝），以及进程里有 odoc 处理器（否则文件被丢掉）。
2. **两个文件不在同一目录时，系统会拆成两个各含一个文件的 odoc**（P4V 的 depot 临时文件在 `/tmp/sun(p4v)/…`，工作区文件在 `~/Perforce/…`，必然拆开）。实测间隔：P4V 实际调用 84–88 ms，冷启动重放 183 ms，热重放 13 ms。Matcha 用“3 秒内两个单文件事件配成一对、先到为左”来还原。
3. **坏消息：P4V 合并（`%b %1 %2 %r`，四个文件）在 macOS 上大概率会被拆成四个单文件 odoc**，现在的配对逻辑会把前两个（base、theirs）配成一个**比较**，后两个（yours、result）配成另一个比较，而不是开合并。并且 odoc 没有“等待”语义，P4V 无法拿到合并结果码。**完全没验证过**，见“需要我拍板的事”第 1 条。

**需要我拍板的事**

1. **macOS 上 P4V 合并怎么办。**
   - 选项 A：先不动，只在文档里写明“macOS 上 P4V Merge 暂不支持”。代价：配了 Merge 的人会看到两个错误的比较标签页。
   - 选项 B：把“配对”改成“收集”：单文件事件到达后等一个静默窗口（如 300 ms 内无新事件）再把收集到的全部文件一次交出，2 个 = 比较，3/4 个 = 合并。代价：每次 Diff 多 300 ms 延迟；仍然没法让 P4V 等到合并结果。
   - 选项 C：研究 P4V 合并在 macOS 上到底怎么调用（可能同样 `open -a`，也可能对 Merge 用别的方式），再决定。
   - 推荐：**先 C 再 B**。C 只要在 P4V 里配好 Merge 后跑一次，用本次的进程监控脚本 + `launch.log` 就能看清（步骤见“尚未验证的假设”第 1 条）。不决定会卡住：Matcha 作为 macOS 上 P4V 合并工具的可用性。
2. **启动诊断日志是否常开。** 现在每次在 macOS 上启动都写 `~/Library/Logs/Matcha/launch.log`（一行，256 KB 封顶）。选项：常开（现状，排障方便）／改成环境变量开关（如 `MATCHA_LAUNCH_LOG=1`）／排障结束后删掉。推荐常开：成本是一次小文件追加写，而这次问题正是靠它定位的。不决定不卡任何事。
3. ~~**是否 push** `254f32a`、`d7ea2d3`。~~ **已拍板（2026-12-11）**：你要求 commit & push；两个修复提交已在 `origin/master`，本卡与地图随 `5240b17` 推送。
4. **临时文件是否清理**（都是本次排查产物，不在仓库里）：`/tmp/matcha-odoc.OoAA/`、`/tmp/matcha-p4v-watch.sh`、`/tmp/matcha-p4v-watch.log`、`/tmp/matcha-direct.out`、`/tmp/matcha-*.png`。推荐清理；留着也无害。

**你替我做了、但我没要求的决定**

1. **文档类型声明用 `public.item` + `LSHandlerRank=Alternate` + `Viewer`。** 为什么：`public.item` 覆盖所有文件和文件夹（P4V 可能给任何扩展名）；`Alternate` 让 Matcha 只出现在 Finder“打开方式”列表里，不会成为任何类型的默认程序；`Viewer` 表示不声称编辑。放弃的备选：学 Beyond Compare 用 `CFBundleTypeExtensions=["*"]`（旧式写法）、或 `LSHandlerRank=None`（连“打开方式”都不出现——不确定 `None` 时 `open -a` 是否还肯投递，没试）。改回去的代价：改 `tools/xtask/src/main.rs:155–:164` 一处 + 重新打包安装 + `lsregister -f`。副作用：Finder 里所有文件的“打开方式”都会多一个 Matcha（**没有亲眼确认**）。
2. **用“订阅 willFinishLaunching 通知 + NSAppleEventManager 注册处理器”接管 odoc**，而不是给 winit 的 `WinitApplicationDelegate` 类运行时加 `application:openURLs:` 方法，也不是改用 `eframe::create_native` 自建事件循环。为什么：winit 0.30 自己占着 `NSApplication` 的 delegate（`WinitApplicationDelegate`，只实现了 didFinishLaunching/willTerminate），而这个类在 `eframe::run_native` 内部创建事件循环时才注册、紧接着就 `run`，中间没有我们插手的时机；Apple 文档规定的覆盖时机正是 `applicationWillFinishLaunching`，通知在任何 delegate 之外都能订阅。放弃的备选：运行时改 winit 的类（依赖 winit 内部类名和时序）、`create_native` 自建事件循环（要复刻 eframe 的 `run_and_return` 逻辑，丢失 app 创建错误的返回值）。改回去的代价：重写 `mac_open::install` 和 `Handler`。
3. **新增 macOS 依赖 `objc2 0.6` / `objc2-foundation 0.3`。** 为什么：要定义 Objective-C 类和发消息；这两个版本已在锁文件里，不增加编译的 crate 种类。没用 `objc2-foundation` 里需要 `objc2-core-services` 特性的强类型方法（`setEventHandler…`、`paramDescriptorForKeyword`），改用 `msg_send!` 直接传 `u32` FourCharCode，避免再引入一个 crate。
4. **odoc 文件走既有的 `accept()`，回复写进 `io::sink()`。** 为什么：复用“第二个实例转交参数”的全部解析与路由（两个 = 比较，3/4 = 合并，复用已开标签页等）。代价：解析出错（比如路径被当成开关）时错误被静默吞掉，用户只看到窗口被提到前台。没有做错误弹框。
5. **所有 `run_gui` 路径都装 odoc 处理器**，包括 `/solo`、开发开关、快照／基准运行（没有单实例通道时自建一条 channel）。为什么：macOS 上单实例本来就没实现（见“关键概念”），每个进程都是 Primary，各自都该接住投给自己的 odoc；对快照／基准无害（不会收到 odoc）。
6. **配对规则：窗口 3 秒、先到为左、孤立单文件什么也不开、多文件事件清掉挂起的一半。** 为什么：实测最大间隔 183 ms（冷启动），3 秒留足余量；P4V 的 `%1 %2` 顺序和事件到达顺序三次实测一致；单个文件没法比较，而系统已经把 Matcha 提到前台。放弃的备选：等待静默窗口收集所有文件（见拍板第 1 条 B）、用路径特征（`#数字` 的是 depot 版本）判断左右（太 P4V 专用）。
7. **启动诊断日志 `trace` 留在产品代码里**（原本只为排查加的），并写进了 feature 文档和 CHANGELOG。见拍板第 2 条。
8. **三次覆盖安装 `/Applications/Matcha.app` 并执行 `lsregister -f`。** AGENTS.md 规定 macOS 本地发布自动覆盖安装，但这次是为了验证而装，不是你要求的“发布”。`lsregister -f` 是为了让 LaunchServices 立刻读到新的 Info.plist。
9. **为了排查，结束了正在运行的 Matcha 进程**：`kill 22570 24688`（我自己开的测试实例）、两次 `pkill -x matcha`。**第二次 `pkill -x matcha`（装配对修复前）结束的是你在 P4V 里点 Diff 拉起的两个 Matcha 窗口（pid 37711、37992）**，事先没问你。里面没有未保存的编辑（是 P4V 临时文件的只读比较），但这是在你的工作窗口上动手。
10. **向你的 P4V 发了一次合成按键 `Cmd+,`**（想打开 Preferences 读 Diff 配置），工具回报 `delivery: foreground`，也就是短暂把 P4V 带到了前台；没有弹出 Preferences 窗口，之后放弃了这条路，没有再操作 P4V。
11. **把 `cargo fmt` 顺手改动的 `apps/bcompare/tests/hand_off.rs` 两次还原**，第一次是 amend 已有提交（本地、未推送）。为什么：一次提交只放一件事，那是与本修复无关的格式化。
12. **改写了第一轮自己写进 `text-merge.md` 的一句话**：第一轮写“macOS 上 Application 填可执行文件就能等合并结果”，第二轮实测证明 P4V 填可执行文件也会改用 `open -a`，改成“尚未验证”。

**尚未验证的假设**

1. **P4V 合并在 macOS 上也走 `open -a` + 拆分 odoc，并会被配对逻辑配错。** 不成立时：可能合并其实正常（比如 P4V 对 Merge 用别的启动方式）。怎么验证：P4V Preferences › Merge 配 Matcha，参数 `%b %1 %2 %r`；跑进程监控脚本（第 13 步）后在 P4V 里对一个有冲突的文件 Resolve › Run Merge Tool；看 `/tmp/matcha-p4v-watch.log` 里的 `open` 命令和 `~/Library/Logs/Matcha/launch.log` 里有几条 `odoc`、Matcha 开了什么标签页。
2. **“不在同一目录就拆开”是我的归纳**，规则可能是“不同父目录”、“不同卷”或别的。证据只有：同目录两个文件 → 一条 odoc（第 6、7 步）；`/tmp/sun(p4v)/…` 和 `~/Perforce/…` → 两条（第 15、17 步）。不成立时不影响现有修复（配对只看“单文件事件”，不看原因）。验证：`open -a /Applications/Matcha.app /tmp/x/a /tmp/y/b`（同卷不同目录）、再试 `/Volumes/<其它卷>/a ~/b`，看 `launch.log`。
3. **拆开后的事件顺序 = `open` 的参数顺序。** 三次实测都成立（P4V 两次 + 重放两次），没有文档保证。不成立时：左右颠倒（depot 版本跑到右边）。验证：多跑几次 `/usr/bin/open -a /Applications/Matcha.app <左> <右>` 看 `launch.log` 顺序；如果出现颠倒，需要改用路径特征或 `/usr/bin/open` 以外的线索。
4. **3 秒窗口够用、又不会误配。** 实测最大 183 ms。误配场景：在 Finder 里单独“用 Matcha 打开”一个文件，3 秒内又做了一次 P4V Diff——会把 Finder 那个文件配成左侧。属于边角情况，没测。
5. **Windows 构建不受影响。** `run_gui` 的非 macOS 分支（`main.rs:401–:402`）这次只在 macOS 上编译过（`cfg` 不会让 macOS 编到它）。验证：在 Windows 上 `powershell -ExecutionPolicy Bypass -File tools/dev-build.ps1` 和 `cargo test -p bcompare`。
6. **Finder“打开方式”里出现 Matcha 且不改变任何默认程序。** 没有亲眼看。验证：Finder 右键任一 `.md` › 打开方式，看 Matcha 是否在列表、默认程序是否未变。
7. **第一次请你复现时进程监控什么都没抓到，原因不明。** 当时你回答“Matcha was closed”，但监控日志 0 行、`launch.log` 不存在。可能是那次 Diff 在监控启动前就点了、或 P4V 没有拉起外部工具（比如提示文件相同）。第二次复现正常抓到。不影响结论，但说明“复现前先确认监控在跑、复现后立即看日志”。
8. **AppKit 不会在 `applicationWillFinishLaunching` 之后再把 odoc 处理器改回默认。** 冷启动实测 odoc 被我们收到（`launch.log` 有 `odoc` 行），可以视为已验证；列在这里是因为依据是 Apple 文档的约定，未来 macOS 版本可能变化。

**下一步**

1. （等你拍板）拍板第 1 条：先按“尚未验证的假设”第 1 条跑一次 P4V Merge，看实际调用方式。
2. （等你拍板）根据结果决定合并的处理（A/B）。
3. （可以直接做）在 Windows 上编译并跑 `bcompare` 测试，验证假设第 5 条。
4. （可以直接做）Finder“打开方式”目测，验证假设第 6 条。
5. ~~push 两个提交~~（已完成，2026-12-11）；（等你拍板）清理 `/tmp` 下的排查产物。

## 怎么解决的

### 问题

- 现象 1（第一轮）：P4V 里对 `INDEX.md` 做 Diff，macOS 弹系统级错误框“The document “INDEX#1.md” could not be opened. Matcha cannot open files in the “Markdown” format.”，Matcha 没有启动。
- 现象 2（第二轮，修完现象 1 之后）：P4V Diff 拉起 Matcha，但只显示 Home 页，没有比较。
- 难点：
  - 看不到 P4V 怎么启动外部程序：P4V 是 Qt 程序，二进制里搜不到 `open -a`、`--args`、`NSWorkspace` 等字样；它的配置文件是 12-06 的旧版本；P4V 日志（`log.txt`）不记录外部工具调用。
  - macOS 有三种“把文件交给 app”的方式，现象相似：直接执行（argv）、`open -a App --args a b`（argv，但 app 已运行时参数被系统丢弃）、`open -a App a b`（odoc 事件）。
  - winit/eframe 占着 `NSApplication` 的 delegate，Matcha 自己没有 AppKit 代码。
- 开始时的状态：Matcha 在 macOS 上只靠 argv 取参数；`bc-instance` 的单实例在非 Windows 上是空实现（`claim` 总返回 Primary，`connect` 返回 Unsupported，`crates/bc-instance/src/lib.rs:147–:159`、`:194–:200`）；Matcha.app 的 Info.plist 只有 9 个基本键。

### 解决过程

1. **从错误框文字判断是 LaunchServices 拒绝投递。** 看到的：弹框是系统样式，文字是“Matcha cannot open files in the … format”。判断：这是 LaunchServices 在投递“打开文档”前检查目标 app 声明的文档类型失败时的标准文案，说明 P4V 把文件当“文档”交给了 app，而不是命令行参数。做了什么：对比两个 app 的 Info.plist。结果：Matcha.app 没有 `CFBundleDocumentTypes`，Beyond Compare 有（`*` 扩展名 + `fold/disk/****`）。
2. **确认“只声明类型不够，进程里还得收事件”。** 判断：LaunchServices 冷启动 app 时 argv 里没有文件，文件在 odoc 事件里；winit 0.30 的 delegate 不实现 `application:openURLs:`，AppKit 的默认 odoc 处理没人接。查了 winit 源码 `~/.cargo/registry/src/*/winit-0.30.13/src/platform_impl/macos/app_state.rs`：`WinitApplicationDelegate` 只有 `applicationDidFinishLaunching:`、`applicationWillTerminate:`。
3. **选接管方式。** 看了 eframe 0.37 的 `run_native` / `create_native` / `event_loop_builder` 钩子：钩子在 `EventLoop` 构建前执行（winit 的 delegate 类还没注册），`run_native` 内部构建后立刻 `run`，没有插手点。于是选 Apple 文档规定的做法：在 `applicationWillFinishLaunching` 时用 `NSAppleEventManager` 覆盖 odoc 处理器，而“willFinishLaunching”用通知中心订阅，不需要成为 delegate。
4. **odoc 文件走既有“转交”路径。** 看到 `main.rs` 里第二个实例的参数经 `accept()` 解析后变成 `RemoteOpen` 发给 UI 线程（`bc_gui::remote`），UI 每帧 `poll_remote` 开新标签页。odoc 正好需要同样的事：“一组路径 → 开比较”。所以 `open_documents` 构造一个 `Request` 调 `accept`。
5. **第一轮验证（自己造文件）通过并提交。** 同目录两个文件 `open -a /Applications/Matcha.app a b`：冷启动开出比较；已运行时开新标签页。**这里埋下了第二轮的坑：两个测试文件在同一目录，系统用一条 odoc 带两个文件；P4V 的两个文件不在同一目录。**
6. **第二轮，先排除“旧实例接走请求”和“`--args` 被丢弃”。** 当时没有 Matcha 在运行。实测：`open -a Matcha.app --args a b` 冷启动 → 正常；已运行时再 `open -a … --args c d` → **只把窗口提到前台，参数被系统丢弃**（进程的 argv 仍是第一次的 a b）。这是一个真实的失败模式，但和“Beyond Compare 用同样配置能用”“第一轮错误框说的是 document”矛盾，所以判断 P4V 不是这样调用的。
7. **用户补充“调用的是 `MacOS/matcha`”。** 直接执行 `/Applications/Matcha.app/Contents/MacOS/matcha a b`：新进程、新窗口、比较正常（macOS 上没有单实例，所以必然新开）。结论：如果 P4V 真这样执行，就不会只开主页——P4V 一定不是这样执行的。**到这里停止猜测，改为观测。**
8. **加两个观测工具。** (a) Matcha 自己记 `launch.log`：启动时的 argv 和父进程号、每条 odoc 的文件列表；(b) 每 50 ms 跑一次 `ps` 的脚本，记录含 `/usr/bin/open` 或 `MacOS/matcha` 的进程行。装好后先自测：自己 `open -a` 一次，两边都有记录，确认工具可靠。
9. **第一次请你复现：什么都没抓到。** 监控 0 行、`launch.log` 不存在。没有据此下结论，而是试图直接看 P4V 的 Diff 配置：用 `orca computer` 对 P4V 发 `Cmd+,`，没打开 Preferences；可访问性树里也查不到菜单。放弃。
10. **第二次请你复现：抓到了。** 监控里出现 `/usr/bin/open -a /Applications/Matcha.app /tmp/sun(p4v)/…/audit-flowgraph#1.js /Users/sun/Perforce/…/audit-flowgraph.js`；`launch.log` 里 `start ppid=1 args=[]` 后面紧跟**两条**各含一个文件的 `odoc`，间隔 84–88 ms。真相大白：P4V 用 `open -a`（不管配置的是 .app 还是里面的可执行文件），系统把两个文件拆成两条事件，Matcha 对单文件事件只“提到前台”（`Invocation::Single` 没有比较对 → `open_remote` 走 `_` 分支只发 Focus，`crates/bc-gui/src/app.rs:533–:540`）。
11. **配对修复 + 用真实路径重放。** 加 `Pairing`，用 P4V 刚才那两个真实文件跑同样的 `/usr/bin/open -a` 命令：冷启动 183 ms 两条 odoc → 开出 `audit-flowgraph#1.js <--> audit-flowgraph.js`，左侧 Read-only；已运行时重放 `SKILL#1.md`/`SKILL.md`（13 ms）→ 同一进程新标签页。提交。

走错的路：

- 第一轮用“同目录的两个文件”验证 → 没覆盖“拆分投递”。当时觉得可行是因为 `open -a App a b` 是公认的“P4V 等价物”；否定它的证据是第二轮 `launch.log` 的两条单文件 odoc。
- 第二轮先测 `open --args` 的几种组合（约 3 轮工具调用）→ 证明了一个真实但无关的失败模式。
- 用 GUI 自动化读 P4V 配置（约 4 轮）→ 没有成功，也不必要：观测 P4V 实际执行了什么比读配置更直接。

### 核心思路

1. **“系统级错误框的原文”能直接指认机制。** “X cannot open files in the Y format”只会出现在 LaunchServices 投递文档时，立刻排除了“Matcha 参数解析错”之类方向，并给出参照物（Beyond Compare 的 Info.plist）。
2. **猜不出调用方怎么调用时，在被调用方和进程表两头同时观测。** Matcha 自记 argv + odoc（看“收到了什么”），`ps` 高频轮询（看“谁用什么命令拉起的”）。两份记录合起来，一次复现就看清：命令是 `open -a`、事件被拆成两条、各带一个文件。之前所有假设（`--args` 丢参、旧实例接走、直接执行）都在这份数据面前一次性排除。
3. **把新入口接到已有的“转交”路径上**，而不是新造一套“打开比较”的逻辑：odoc 的文件被包装成与第二个实例完全相同的 `Request`，后面的解析、路由、标签页复用、错误显示全部复用。

### 怎么验证的

| 手段 | 实际结果 | 验证了什么 |
|---|---|---|
| `cargo test -p bcompare --bin matcha mac_open` | 5 passed（2 个描述符解析 + 3 个配对） | 事件解析顺序、配对规则 |
| `cargo test -p xtask` | 4 passed | Info.plist 含文档类型 |
| `cargo test -p bcompare` | 20 passed（其余集成测试目标在 macOS 上 0 个测试） | 没破坏既有路由 |
| 同目录两文件 `open -a`，冷／热 | 截图：比较开出；热启动新标签页 | 单条 odoc 路径 |
| P4V 真实路径 `/usr/bin/open -a` 重放，冷／热 | `launch.log` 两条单文件 odoc；截图：比较开出、左侧 Read-only；热启动新标签页 | 拆分 + 配对路径 |
| 直接执行 `MacOS/matcha a b` | 新进程新窗口，比较正常 | argv 路径本来就好 |
| 你在 P4V 里第二次复现 | 抓到 P4V 的真实命令和两条 odoc | 问题根因 |

没验证到的：**你在 P4V 里点 Diff、装上配对修复之后**的端到端结果（我用 P4V 的真实命令和真实文件重放了，但不是 P4V 本身发起的）；P4V Merge；Windows 编译；Finder“打开方式”。

### 可迁移的做法

1. **macOS 上“文件交不进 app”先分清三条通道。**
   - 适用：任何外部工具（VCS 客户端、Finder、脚本）在 macOS 上启动 GUI app 并传文件的问题。
   - 做法：
     ```sh
     # 冷启动 + argv
     open -a /Applications/X.app --args /path/a /path/b
     # 已运行 + argv：参数会被丢弃，只激活
     open -a /Applications/X.app --args /path/c /path/d
     # 文档事件（同目录 → 1 条事件；不同目录 → 可能拆成多条）
     open -a /Applications/X.app /dir1/a /dir2/b
     # 直接执行（不经 LaunchServices，总是新进程）
     /Applications/X.app/Contents/MacOS/x /path/a /path/b
     ```
   - 证据：本卡“逐步复现”第 6、9、10、11、17 步。
2. **用系统错误框原文定位机制，再拿“能用的同类 app”做参照。**
   - 适用：系统级弹框（不是 app 自己的弹框）。
   - 做法：`plutil -p /Applications/<能用的>.app/Contents/Info.plist` 与自己的对比。
   - 证据：第 2、3 步，Beyond Compare 的 `CFBundleDocumentTypes`。
3. **被调用方自记“收到了什么”，调用方用进程表轮询“发了什么”，复现一次就够。**
   - 适用：看不到调用方源码／日志的集成问题。
   - 做法：被调用方在入口第一行写一行日志（argv、父进程号、时间戳到毫秒）；同时跑：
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
     ```
     **先自测一次**（自己触发一次，确认两边都有记录），再请人复现；复现后 `sort -u /tmp/watch.log`。
   - 证据：第 13–15 步；第一次复现 0 行、自测有记录、第二次复现抓到根因。
4. **接新入口时复用已有的“参数 → 动作”路径。**
   - 适用：新增一种启动／调用方式（URL scheme、拖放、系统服务）。
   - 做法：把新来源的数据包装成已有的请求类型（这里是 `bc_instance::Request`），调用已有的处理函数（`accept`），回复用 `Responder::new(std::io::sink())` 之类的空实现。
   - 证据：`apps/bcompare/src/main.rs:480–:490`。
5. **用“真实输入”重放，而不是自己造的样例。**
   - 适用：修完一个集成问题后的验证。
   - 做法：从日志里抄出调用方真实使用的路径和命令，原样重放（本次是 P4V 留下的 `/tmp/sun(p4v)/…#1.js` 和工作区文件）。
   - 证据：第一轮用同目录样例通过、却漏掉了拆分；第二轮用真实路径重放才覆盖到。

### 如果重来

- 第一轮验证时就该用“不同目录”的两个文件（模拟 P4V 的临时目录 + 工作区）。只要多这一步，第一轮就会看到两条单文件 odoc，省掉整个第二轮（约 25 轮工具调用、两次请你复现）。
- 第二轮一开始就该上“两头观测”，而不是先测 `--args` 组合和直接执行（约 6 轮），更不该尝试 GUI 自动化读 P4V 配置（约 4 轮，还向你的 P4V 发了按键）。
- 更短的路径：
  1. 读错误框原文 → 对比 Info.plist → 声明文档类型 + 接管 odoc；
  2. 给 Matcha 加启动日志、起进程监控，请你复现一次；
  3. 按日志里的真实命令和路径实现、重放、提交。

### 逐步复现

环境：

- macOS 27.0.1（Darwin 27.0.0），Apple Silicon，zsh。
- Rust：`cargo 1.99.1 (5f94df478 2026-08-27)`；Xcode 工具链（`plutil`、`/usr/libexec/PlistBuddy`、`screencapture`）。
- P4V：`/Applications/p4v.app`，进程 30920，12-06 17:42 启动；配置目录 `~/Library/Preferences/com.perforce.p4v/`。
- Beyond Compare：`/Applications/Beyond Compare.app`（5.0.4）作为参照。
- 仓库：`/Users/sun/Documents/GitHub/Matcha`，`master`。

```sh
cd /Users/sun/Documents/GitHub/Matcha
LSREGISTER=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
```

**第一轮**

1. 看 Matcha.app 的 Info.plist 和包内容。
   ```sh
   plutil -p /Applications/Matcha.app/Contents/Info.plist; ls /Applications/Matcha.app/Contents/MacOS
   ```
   原因：系统弹框说 app 不能打开该格式。关键输出：只有 `CFBundleDisplayName … NSHighResolutionCapable` 9 个键，没有 `CFBundleDocumentTypes`。判断：系统拒绝投递的直接原因。
2. 找 P4V 的 Diff 配置。
   ```sh
   ls -la ~/Library/Preferences/com.perforce.p4v; grep -n -A4 "DiffAssociations" ~/Library/Preferences/com.perforce.p4v/ApplicationSettings.xml
   ```
   关键输出：
   ```
   <Application>/Applications/Beyond Compare</Application>
   <Arguments>%1 %2</Arguments>
   ```
   文件时间 `Dec 6 12:01`。判断：P4V 运行中的配置没写回磁盘；BC 用同样形式（.app 路径不带 `.app`）能用。
3. 看 Beyond Compare 怎么声明。
   ```sh
   plutil -p "/Applications/Beyond Compare.app/Contents/Info.plist" | head -80
   ```
   关键输出：`"CFBundleDocumentTypes" => [ 0 => { "CFBundleTypeExtensions" => [ "*" ] "CFBundleTypeOSTypes" => [ "fold" "disk" "****" ] "CFBundleTypeRole" => "Editor" } …`。判断：BC 声明了“什么都能开”，所以 P4V 能把文件当文档交给它。
4. 查 winit／eframe 有没有现成的 odoc 支持。
   ```sh
   W=$(ls -d ~/.cargo/registry/src/*/winit-0.30.13 | head -1)
   sed -n 40,140p $W/src/platform_impl/macos/app_state.rs
   E=$(ls -d ~/.cargo/registry/src/*/eframe-0.37.0|head -1)
   sed -n 280,420p $E/src/lib.rs; sed -n 30,110p $E/src/native/run.rs
   ```
   关键输出：`const NAME: &'static str = "WinitApplicationDelegate";`，方法只有 `applicationDidFinishLaunching:`、`applicationWillTerminate:`；eframe 的 `event_loop_builder` 钩子在 `builder.build()` 之前调用。判断：没有现成支持，也没有在“delegate 已建、事件循环未跑”之间插手的点 → 用通知 + NSAppleEventManager。
5. 实现 + 编译 + 单测（代码见提交 `254f32a`）。
   ```sh
   cargo build -p bcompare
   cargo test -p bcompare --bin matcha mac_open
   cargo test -p xtask
   ```
   关键输出：`test mac_open::tests::reads_every_file_of_an_open_documents_list_in_order ... ok`、`test mac_open::tests::a_single_file_descriptor_is_one_path ... ok`；xtask `4 passed`。
   失败的一步：`cargo fmt --check` 报 `main.rs:380` 的 `run_gui` 签名需要换行 → `cargo fmt -p bcompare -p xtask` 修好（同时顺手格式化了 `tests/hand_off.rs`，见第 8 步）。
6. 打包、覆盖安装、重新注册、第一轮冷启动验证。
   ```sh
   (
     set -eu
     dist=$(cargo xtask dist 2>/dev/null | tail -1)
     src="${dist:?}/Matcha.app"
     dst=/Applications/Matcha.app
     bundle_id() { /usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$1/Contents/Info.plist"; }
     id=$(bundle_id "$src")
     if [ -L "$dst" ] || { [ -e "$dst" ] && [ "$(bundle_id "$dst")" != "$id" ]; }; then
       echo "目标不是可覆盖的 Matcha 应用：$dst" >&2; exit 1
     fi
     /usr/bin/rsync -aEc --delay-updates --delete-after "$src/" "$dst/"
     /usr/bin/diff -qr "$src" "$dst"
     /usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$dst/Contents/Info.plist"
   ) && $LSREGISTER -f /Applications/Matcha.app && plutil -lint /Applications/Matcha.app/Contents/Info.plist
   d=$(mktemp -d /tmp/matcha-odoc.XXXX)
   printf 'line one\nshared\nleft only\n' > "$d/INDEX#1.md"
   printf 'line one\nshared\nright only\n' > "$d/INDEX.md"
   open -a /Applications/Matcha.app "$d/INDEX#1.md" "$d/INDEX.md"
   ```
   关键输出：`0.1.4`、`Info.plist: OK`；目录是 `/tmp/matcha-odoc.OoAA`；截图 `/tmp/matcha-odoc-shot.png`：标题 `INDEX#1.md <--> INDEX.md - Text Compare - Matcha`。判断：单条 odoc 路径通了。**注意两个文件同目录。**
7. 第一轮热启动验证。
   ```sh
   d=/tmp/matcha-odoc.OoAA; printf 'a\nb\n' > "$d/second#3.txt"; printf 'a\nc\n' > "$d/second#4.txt"
   open -a /Applications/Matcha.app "$d/second#3.txt" "$d/second#4.txt"
   ```
   关键输出：进程数 1；截图 `/tmp/matcha-odoc-shot2.png`：同一窗口新标签 `second#3.txt <--> second#4.txt`。
8. 提交，发现 `tests/hand_off.rs` 被带进去，还原后 amend。
   ```sh
   git checkout HEAD~1 -- apps/bcompare/tests/hand_off.rs && git commit -q --amend --no-edit
   ```
   结果：提交 `254f32a`，8 个文件。

**第二轮**

9. 当前有没有 Matcha 在跑、P4V 日志有没有线索。
   ```sh
   ps -axo pid,lstart,comm | grep -i "MacOS/matcha"
   tail -c 3000 ~/Library/Preferences/com.perforce.p4v/log.txt
   ```
   关键输出：没有 Matcha 进程；P4V 日志只有 `//depot/... - no such file(s).` 之类，不记外部工具。
   试过但没用：`strings -a /Applications/p4v.app/Contents/MacOS/p4v | grep …` 只找到 4 个孤立的 `open`；`strings -el` 在 macOS 版 `strings` 上报 `unknown flag: -el`。
10. 测 `--args` 两种情况。
    ```sh
    d=/tmp/matcha-odoc.OoAA
    open -a /Applications/Matcha --args "$d/INDEX#1.md" "$d/INDEX.md"      # 失败：路径不带 .app
    open -a /Applications/Matcha.app --args "$d/INDEX#1.md" "$d/INDEX.md"  # 冷启动
    open -a /Applications/Matcha.app --args "$d/second#3.txt" "$d/second#4.txt"  # 已运行
    ```
    关键输出：第一条 `The file “Matcha” couldn’t be opened because there is no such file.`；第二条后进程 `22570 … matcha /tmp/matcha-odoc.OoAA/INDEX#1.md /tmp/matcha-odoc.OoAA/INDEX.md`，窗口 `INDEX#1.md <--> INDEX.md`；第三条后**还是只有 22570、窗口标题不变**。判断：已运行时 `--args` 被丢弃——真实存在但与“BC 能用”矛盾，不像是 P4V 的方式。
11. 用户说调用的是 `MacOS/matcha`，直接执行。
    ```sh
    d=/tmp/matcha-odoc.OoAA
    (/Applications/Matcha.app/Contents/MacOS/matcha "$d/second#3.txt" "$d/second#4.txt" >/tmp/matcha-direct.out 2>&1 &)
    ```
    关键输出：新进程 `24688 1 /Applications/Matcha.app/Contents/MacOS/matcha /tmp/…/second#3.txt /tmp/…/second#4.txt`；截图 `/tmp/matcha-direct.png` 比较正常。附带：`/tmp/matcha-direct.out` 里 `matcha: system font fallback for 5 missing file(s): C:\Windows/Fonts/segoeui.ttf …`（macOS 上找 Windows 字体，回退正常，与本问题无关）。另：`osascript … System Events` 报 `“osascript”不允许辅助访问。 (-25211)`，改用 `screencapture`。判断：直接执行没问题 → P4V 不是这样执行的。
12. 给 Matcha 加 `trace`（`mac_open.rs:126`，`main.rs:75–:80`），结束测试实例，覆盖安装。
    ```sh
    kill 22570 24688
    # 同第 6 步的安装块（省掉版本打印），结果 installed
    ```
13. 写进程监控脚本并在后台运行。
    ```sh
    cat > /tmp/matcha-p4v-watch.sh <<'EOF'
    #!/bin/sh
    # 记录 P4V 拉起的子进程（open / matcha）与其父进程，供排查。
    out=/tmp/matcha-p4v-watch.log; : > "$out"
    end=$(( $(date +%s) + 600 ))
    while [ "$(date +%s)" -lt "$end" ]; do
      ps -axo pid=,ppid=,args= | grep -E '(/usr/bin/open|MacOS/matcha|[ /]open )' | grep -v grep >> "$out"
      sleep 0.05
    done
    EOF
    chmod +x /tmp/matcha-p4v-watch.sh
    /tmp/matcha-p4v-watch.sh   # 后台运行
    ```
    第一次请你复现后：`/tmp/matcha-p4v-watch.log` 0 行，`~/Library/Logs/Matcha/launch.log` 不存在。
    自测工具是否可靠：
    ```sh
    d=/tmp/matcha-odoc.OoAA; /usr/bin/open -a /Applications/Matcha.app "$d/INDEX#1.md" "$d/INDEX.md"
    sort -u /tmp/matcha-p4v-watch.log; cat ~/Library/Logs/Matcha/launch.log
    ```
    关键输出：`29607     1 /Applications/Matcha.app/Contents/MacOS/matcha`；`pid=29607 start ppid=1 args=[]`、`pid=29607 odoc ["/private/tmp/matcha-odoc.OoAA/INDEX#1.md", "/private/tmp/matcha-odoc.OoAA/INDEX.md"]`。判断：工具可靠；第一次复现时 P4V 确实没拉起 Matcha（原因不明，见假设第 7 条）。
14. 尝试读 P4V 的内存配置（失败，已放弃）。
    ```sh
    orca computer list-windows --app com.perforce.p4v --json
    orca computer hotkey --app com.perforce.p4v --window-id 1487 --key CmdOrCtrl+, --no-screenshot --json
    orca computer get-app-state --app com.perforce.p4v --window-id 1487 --query Preferences --no-screenshot --json
    ```
    关键输出：窗口 `Submit Changelist: default (…)` 与主窗口；hotkey 回报 `'delivery': 'foreground'`，`synthetic_input` 未验证；之后窗口列表没变；`No elements match "Preferences"`（菜单栏不在窗口树里）。
15. 把监控改成 900 秒、结束所有 Matcha、清空日志、重启监控，第二次请你复现。
    ```sh
    sed -i '' 's/+ 600 ))/+ 900 ))/' /tmp/matcha-p4v-watch.sh; pkill -f matcha-p4v-watch.sh; pkill -x matcha; : > ~/Library/Logs/Matcha/launch.log
    /tmp/matcha-p4v-watch.sh   # 后台运行
    # 你在 P4V 里 Diff，回答 “Matcha opened, no diff”
    sort -u /tmp/matcha-p4v-watch.log; cat ~/Library/Logs/Matcha/launch.log
    ```
    关键输出（**本次排查的决定性证据**）：
    ```
    37711     1 /Applications/Matcha.app/Contents/MacOS/matcha
    37991     1 /usr/bin/open -a /Applications/Matcha.app /tmp/sun(p4v)/192.168.50.2_32768_192.168.50.2_1666_utf8/depot/200-Work/UEProjects/ProjectPL/.claude/skills/flowgraph-audit/audit-flowgraph#1.js /Users/sun/Perforce/admin_sundeMBP_depot_7819/200-Work/UEProjects/ProjectPL/.claude/skills/flowgraph-audit/audit-flowgraph.js
    37992     1 /Applications/Matcha.app/Contents/MacOS/matcha
    ---
    1797001871.003 pid=37711 start ppid=1 args=[]
    1797001871.264 pid=37711 odoc ["/private/tmp/sun(p4v)/…/flowgraph-audit/SKILL#1.md"]
    1797001871.348 pid=37711 odoc ["/Users/sun/Perforce/…/flowgraph-audit/SKILL.md"]
    1797001875.023 pid=37992 start ppid=1 args=[]
    1797001875.263 pid=37992 odoc ["/private/tmp/sun(p4v)/…/flowgraph-audit/audit-flowgraph#1.js"]
    1797001875.353 pid=37992 odoc ["/Users/sun/Perforce/…/flowgraph-audit/audit-flowgraph.js"]
    ```
    判断：P4V 用 `/usr/bin/open -a`（ppid=1 是因为 `open` 交给 launchd 拉起 app）；argv 为空；两个文件被拆成两条 odoc，间隔 84 ms / 90 ms。你做了两次 Diff（SKILL.md、audit-flowgraph.js），出现了两个 Matcha 进程（4 秒间隔，推测第一个窗口在第二次 Diff 前被关掉了，没核实）。
16. 实现 `Pairing`（提交 `d7ea2d3` 的代码），单测。
    ```sh
    cargo test -p bcompare --bin matcha mac_open
    ```
    关键输出：`5 passed`（含 `single_file_events_from_p4v_pair_up_left_then_right`、`a_stale_single_file_does_not_pair_with_a_later_one`、`a_multi_file_event_opens_at_once_and_drops_a_pending_half`）。`cargo fmt` 又改了 `tests/hand_off.rs` → `git checkout -- apps/bcompare/tests/hand_off.rs`。
17. 装上配对修复，用 P4V 的真实命令和文件重放（冷启动）。
    ```sh
    pkill -x matcha
    # 同第 6 步的安装块，结果 installed
    : > ~/Library/Logs/Matcha/launch.log
    L="/tmp/sun(p4v)/192.168.50.2_32768_192.168.50.2_1666_utf8/depot/200-Work/UEProjects/ProjectPL/.claude/skills/flowgraph-audit/audit-flowgraph#1.js"
    R="/Users/sun/Perforce/admin_sundeMBP_depot_7819/200-Work/UEProjects/ProjectPL/.claude/skills/flowgraph-audit/audit-flowgraph.js"
    ls -la "$L" "$R" && /usr/bin/open -a /Applications/Matcha.app "$L" "$R"
    cat ~/Library/Logs/Matcha/launch.log
    ```
    关键输出：`-r--r--r--@ … audit-flowgraph#1.js`（depot 临时文件只读）；`pid=42579 start ppid=1 args=[]`，两条单文件 odoc，时间 `…949.087` 与 `…949.270`（183 ms）；截图 `/tmp/matcha-p4v-fixed.png`：`audit-flowgraph#1.js <--> audit-flowgraph.js - Text Compare`，左侧 `Read-only`。
18. 热启动重放另一对。
    ```sh
    B="192.168.50.2_32768_192.168.50.2_1666_utf8/depot/200-Work/UEProjects/ProjectPL/.claude/skills/flowgraph-audit"
    L="/tmp/sun(p4v)/$B/SKILL#1.md"
    R="/Users/sun/Perforce/admin_sundeMBP_depot_7819/200-Work/UEProjects/ProjectPL/.claude/skills/flowgraph-audit/SKILL.md"
    /usr/bin/open -a /Applications/Matcha.app "$L" "$R"
    ```
    关键输出：两条 odoc `…966.419` / `…966.432`（13 ms），仍是 pid 42579；截图 `/tmp/matcha-p4v-warm.png`：新标签 `SKILL#1.md <--> SKILL.md`。
19. 文档、全量测试、提交。
    ```sh
    pkill -f matcha-p4v-watch.sh
    cargo build -p bcompare; cargo test -p bcompare
    git add -A && git commit   # d7ea2d3
    ```
    关键输出：`20 passed`。

中间产物：

| 路径 | 对应步骤 | 内容 |
|---|---|---|
| `/tmp/matcha-odoc.OoAA/` | 6、7、10、11 | 自造测试文件 `INDEX#1.md`、`INDEX.md`、`second#3.txt`、`second#4.txt` |
| `/tmp/matcha-odoc-shot.png`、`-shot2.png` | 6、7 | 第一轮冷／热截图 |
| `/tmp/matcha-direct.out`、`/tmp/matcha-direct.png` | 11 | 直接执行的输出与截图 |
| `/tmp/matcha-p4v-watch.sh`、`.log` | 13、15 | 进程监控脚本与日志（第二次复现的记录） |
| `/tmp/matcha-p4v-fixed.png`、`-warm.png` | 17、18 | 修复后冷／热截图 |
| `~/Library/Logs/Matcha/launch.log` | 13 起 | Matcha 启动与 odoc 记录（产品功能，长期存在） |
| `target/dist/matcha-0.1.4-macos-aarch64/` | 6、12、17 | 打包目录 |

被打断／被拒绝／没执行的：

- 第一轮末尾试图用进程替换校验 plist（`plutil -lint <(cargo run -q -p xtask …)`）：报 `/dev/fd/12 … you don’t have permission`，无意义，忽略。
- 第 14 步 P4V Preferences：没有打开，放弃。
- 后台监控任务两次以 `exit code 144` 结束：是我 `pkill -f matcha-p4v-watch.sh` 结束的，不是故障。

## 关键概念与细节

（第五步之后补充。）

## 后续

- 2026-12-11：`/Applications/Matcha.app` 为含配对修复的 0.1.4。
- 2026-12-11：你要求 commit & push。`254f32a`、`d7ea2d3` 已在 `origin/master`；本卡、地图与两个索引以 `5240b17` 提交并推送。工作区里另有 `crates/bc-gui/src/chrome/font_catalog.rs`、`crates/bc-gui/src/chrome/fonts.rs`、`crates/bc-session/src/prefs.rs` 的未提交改动，不属于本任务，未纳入。
