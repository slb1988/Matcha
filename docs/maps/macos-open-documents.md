# macOS 外部比较入口：命令行参数与打开文档事件

> 2026-12-25 更新。P4V Diff 应走命令行；Finder 仍可通过 LaunchServices 打开文件。
> [2026-12-11 交接卡](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md)记录了旧实现与实测过程，其中按时间配对的方案已经删除。

## 请求边界

| 调用 | 路径在哪里 | 边界 |
|---|---|---|
| P4V [按推荐方式配置](../features/cli-and-scripting.md#macos-p4v-diff)或直接执行 `…/MacOS/matcha L R` | 命令行 `argv` | 一次调用一对路径，`%1` 在左、`%2` 在右 |
| `open -a Matcha.app --args L R` | 仅启动新进程时传 `argv` | App 已运行时参数可能被丢弃，不适合连续 Diff |
| Finder“打开方式”、`open -a Matcha.app L R`、P4V 直接选 App | 打开文档 Apple Event（`odoc`） | 同一条事件内的完整列表按原序处理，绝不跨事件配对 |

P4V 的 Application 填 `/Applications/Matcha` 或选 App 内的主程序时，实测会执行 `/usr/bin/open -a /Applications/Matcha.app L R`。命令里虽然有两个文件，Matcha 进程却收到 `args=[]`。尤其是 depot 临时文件和工作区文件，系统可能分成两条单文件事件。

多选两个文件时，实际日志曾出现 `A#4 → B#2 → A → B`，也出现过 `A#4 → B#2 → B → A`。前者只相隔 87 ms。时间、到达顺序、文件名、父目录都不能说明一次 Diff 的边界。`/usr/bin/env` 是独立可执行文件，放在 Application 一栏，Matcha 的可执行文件和两个占位符放在 Arguments，绕开 App 的文档投递，不用 shell 拼接命令。

## 代码路径

- **命令行**：`apps/bcompare/src/main.rs` 的 `main` 记录启动参数，`CliArgs::parse` 按位置解释输入，`routing::comparison_pair` 取出左右路径。`/solo` 或开发运行独立开窗。不要把单实例转交与 LaunchServices 混淆：前者转交一整条 `bc_instance::Request`，后者不保证将一次调用的所有文件放在一起。
- **文档事件**：`tools/xtask/src/main.rs` 的 `info_plist` 声明 `CFBundleDocumentTypes`：`public.item`、Viewer、`LSHandlerRank=Alternate`。缺少声明时系统可能在启动前拒绝投递；Alternate 不抢默认程序。
- `run_gui` 在事件循环前调用 `apps/bcompare/src/mac_open.rs` 的 `install`。winit 占用 `NSApplication` delegate，故订阅 `NSApplicationWillFinishLaunchingNotification`，在该通知中向 `NSAppleEventManager` 注册 `aevt` / `odoc` 处理器。太早可能被默认处理器覆盖，太晚会漏掉冷启动事件。通知中心和事件管理器都不持有强引用，处理器须常驻。
- `handle_open_documents` 读取 `keyDirectObject`（`----`）。`descriptor_paths` 处理单个文件 URL 或下标从 1 开始的列表。任一项不是有效文件路径就整条拒绝，禁止跳项后重新推断左右或合并角色。
- `open_documents` 只转交同一条事件里的 2、3、4 个文件：两个比较，三/四个合并，`wait=false`。`accept` → `RemoteSender` → `MatchaApp::poll_remote` → `open_remote`。已有同一对路径则复用对应标签页；冷启动时比较替换唯一的 Home 页。
- 拆开的单文件、无效或不支持的列表：`RemoteSender::show_error` → `remote_error`，显示 Home 提示，不重用旧比较作为结果。没有定时器或待配对队列。已有其他标签页及未保存编辑保留。

## 验证与排障

1. 在 Tools › Options › Logging 确认启动日志已开启，默认路径 `~/Library/Logs/Matcha/launch.log`。不要清空已有日志，按时间和 PID 检查新行。P4V 多选两个文件点 Diff，应看到两条 `start … args=["…", "…"]`，逐对核对顺序。若只看到 `odoc`，检查默认工具与按扩展名覆盖的工具。
2. 旧入口回归：分别 `open -a /Applications/Matcha.app <单个文件>`，连续打开四次，即使顺序交错也不得自动比较。用同一条事件交两个文件应仍能比较；是否拆分以日志为准。测试时区分已运行的旧版、安装版与 `target/debug/matcha`。
3. `cargo test -p bcompare --bin matcha mac_open` 检查交错事件、有效列表、坏项和合并角色；`cargo test -p bc-gui --lib rejected_external_opens` 检查提示与未保存编辑；`cargo test -p xtask` 检查包声明。

修改 `Info.plist` 后用 `plutil -lint` 检查，再按需用 `lsregister -f /Applications/Matcha.app` 更新系统记录。P4V Merge 需要等待和返回码，不能用 Diff 的测试代替验收，见[合并配置](../features/text-merge.md#p4v-配置)。
