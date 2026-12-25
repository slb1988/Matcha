# macOS 外部比较入口：命令行参数与打开文档事件

> 2026-12-25 更新。P4V Diff 直接指定 Matcha.app；按系统提供的发送进程身份隔离并发请求。
> [2026-12-11 交接卡](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md)记录了旧实现与实测过程，其中按时间配对的方案已经删除。

## 请求边界

| 调用 | 路径在哪里 | 边界 |
|---|---|---|
| 终端、脚本直接执行 `…/MacOS/matcha L R` | 命令行 `argv` | 一次调用一对路径，`%1` 在左、`%2` 在右 |
| `open -a Matcha.app --args L R` | 仅启动新进程时传 `argv` | App 已运行时参数可能被丢弃，不适合连续 Diff |
| [P4V Diff](../features/cli-and-scripting.md#macos-p4v-diff)，Application 为 `/Applications/Matcha` | 每次 `/usr/bin/open -a Matcha.app L R` 发出一条或多条 `odoc` | 完整列表按原序；拆分时只在同一个发送进程身份内还原仓库版本与工作区文件 |
| Finder“打开方式” | 打开文档 Apple Event（`odoc`） | 接受完整列表，不把 Finder 的多次单文件操作拼起来 |

P4V 的 Application 填 `/Applications/Matcha` 或选 App 内的主程序时，实测会执行 `/usr/bin/open -a /Applications/Matcha.app L R`。命令里虽然有两个文件，Matcha 进程却收到 `args=[]`。尤其是 depot 临时文件和工作区文件，系统可能分成两条单文件事件。

多选两个文件时，实际日志曾出现 `A#4 → B#2 → A → B`，也出现过 `A#4 → B#2 → B → A`。前者只相隔 87 ms。时间、到达顺序、文件名、父目录都不能说明一次 Diff 的边界。两个目录不同并不必然拆分。实测用两份临时测试文件，给其中一份加上与本次工作区相同的 macOS 隔离属性（`com.apple.quarantine`）可复现拆分，甚至让后传入的文件先到。换成通配扩展名、Editor 角色的文档声明仍会拆分。不要改用户文件的属性来解决。

## 怎样区分两次 Diff

- `keySenderAuditTokenAttr`（`tokn`）由系统提供，标识原始发送进程。实测每个 P4V Diff 都单独运行一次 `/usr/bin/open`。同一次的两条事件共享整个 token，包括进程代次；**不**用数字 PID、系统转发服务 `acat`、时间、文件名当请求键。
- token 不是通用的请求 ID。使用 `proc_pidpath_audittoken` 排除 Finder 这样的常驻发送者。冷启动时 `open` 常已退出（`ESRCH`），此时无法再查到可执行文件，仍有系统附带的原始身份。缺少 token、其他查询错误都不允许拆分配对。
- `apps/bcompare/src/mac_open/split.rs`：只有同一身份下，一侧是 P4V 的 `/tmp/<用户>(p4v)/<连接>/…`（含 `/private/tmp`），另一侧不是，才将临时版本放左、工作区放右。此规则用于 P4V 的 `%1 %2` 仓库对工作区 Diff，不用于推断任意多个文件的顺序。两边都是临时文件或都不是时，不猜。单条事件内的版本对比不受此限制。
- 第一项只存在该身份下，第二项齐全立即开页，没有延迟或超时配对。已处理/拒绝的身份不能再用，最多保留 1024 个身份；淘汰不会把旧文件转给另一请求。日志记录最终 `odoc p4v diff [左, 右]`，不记录原始 token。

## 代码路径

- **命令行**：`apps/bcompare/src/main.rs` 的 `main` 记录启动参数，`CliArgs::parse` 按位置解释输入，`routing::comparison_pair` 取出左右路径。`/solo` 或开发运行独立开窗。不要把单实例转交与 LaunchServices 混淆：前者转交一整条 `bc_instance::Request`，后者不保证将一次调用的所有文件放在一起。
- **文档事件**：`tools/xtask/src/main.rs` 的 `info_plist` 声明 `CFBundleDocumentTypes`：`public.item`、Viewer、`LSHandlerRank=Alternate`。缺少声明时系统可能在启动前拒绝投递；Alternate 不抢默认程序。
- `run_gui` 在事件循环前调用 `apps/bcompare/src/mac_open.rs` 的 `install`。winit 占用 `NSApplication` delegate，故订阅 `NSApplicationWillFinishLaunchingNotification`，在该通知中向 `NSAppleEventManager` 注册 `aevt` / `odoc` 处理器。太早可能被默认处理器覆盖，太晚会漏掉冷启动事件。通知中心和事件管理器都不持有强引用，处理器须常驻。
- `handle_open_documents` 读取 `keyDirectObject`（`----`）。`descriptor_paths` 处理单个文件 URL 或下标从 1 开始的列表。任一项不是有效文件路径就整条拒绝，禁止跳项后重新推断左右或合并角色。
- `open_documents` 转交已确认的比较对或完整事件里的 2、3、4 个文件：两个比较，三/四个合并，`wait=false`。`accept` → `RemoteSender` → `MatchaApp::poll_remote` → `open_remote`。已有同一对路径则复用对应标签页；冷启动时比较替换唯一的 Home 页。
- 身份或角色无法确认、无效或不支持的列表：`RemoteSender::show_error` → `remote_error`，显示 Home 提示，不重用旧比较作为结果。已有其他标签页及未保存编辑保留。

## 验证与排障

1. 在 Tools › Options › Logging 确认启动日志已开启，默认路径 `~/Library/Logs/Matcha/launch.log`。不要清空已有日志，按时间和 PID 检查新行。P4V 多选两个文件点 Diff，冷启动的 `args=[]` 正常。核对两条双文件 `odoc` 或四条交错的单文件 `odoc` 及两条最终 `odoc p4v diff`。
2. 隔离回归：分别 `open -a /Applications/Matcha.app <单个文件>`，连续打开四次，即使顺序交错也不得自动比较。用同一条事件交两个文件应仍能比较；是否拆分以日志为准。测试时区分已运行的旧版、安装版与 `target/debug/matcha`。
3. `cargo test -p bcompare --bin matcha mac_open` 检查交错事件、有效列表、坏项和合并角色；`cargo test -p bc-gui --lib rejected_external_opens` 检查提示与未保存编辑；`cargo test -p xtask` 检查包声明。

修改 `Info.plist` 后用 `plutil -lint` 检查，再按需用 `lsregister -f /Applications/Matcha.app` 更新系统记录。P4V Merge 需要等待和返回码，不能用 Diff 的测试代替验收，见[合并配置](../features/text-merge.md#p4v-配置)。
