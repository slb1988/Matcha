# macOS 外部比较入口：从 P4V 选中文件到 Matcha 标签页

> 代码基线 `0a51bc1`，2026-12-25。路径均相对仓库根。本文解释现在如何工作；[并发错配交接卡](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md)保留现场、受控实验、完整脚本与四项未验证边界。旧卡中的 3 秒窗口已经删除。

**现场首先看左右完整路径。** 路径不同于期望时不要保存、复制或合并。先确认输入是否正确，再判断文本内容是否对齐。这个入口负责把输入交给正确的标签页，不负责对齐文本行。

## 入口与责任边界

| 用户操作 | 收到什么 | 应有结果与代码证据 |
|---|---|---|
| [P4V Diff](../features/cli-and-scripting.md#macos-p4v-diff)：Application 仍是 `/Applications/Matcha`（选择 `Matcha.app`），Arguments 仍是 `%1 %2` | 本机 P4V 对每对文件执行一次 `/usr/bin/open -a /Applications/Matcha.app L R`。App 冷启动可为 `args=[]`；文件在一个或多个 `odoc` 中 | 同一个窗口打开或激活正确的比较。**用户要求保留原配置**，不是要求模仿某个未证实的内部算法。[现场和约束](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#摘要)；`apps/bcompare/src/main.rs:69–83,389–403`、`apps/bcompare/src/mac_open.rs:90–103`。 |
| Finder“打开方式”或 `open -a Matcha.app L R` | 同为 LaunchServices 打开文档事件。一个事件的直接参数可以是列表或单个文件 URL | 完整列表按原序；不把 Finder 多次单独打开拼成比较。**不是任意两个单文件事件都能还原**。`apps/bcompare/src/mac_open.rs:142–159`、`apps/bcompare/src/mac_open/split.rs:12–36,52–85`。 |
| 直接执行 `/Applications/Matcha.app/Contents/MacOS/matcha L R` | 本次进程的 `argv` 就有两条路径；`open -a … --args` 只在新启动进程时有传参机会 | 直接命令行可以做对照，不能证明热启动 App 的事件入口正常。[历史验证](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md#怎么验证的)；`apps/bcompare/src/main.rs:75–98,174–180`、`apps/bcompare/src/routing.rs:159–199,323–328`。 |

**三种“同一个”各有用途：**

- 同一个 **Matcha 接收进程**：`launch.log` 行首 `pid=`。只用来分辨实例；四条交错事件正常情况下都在一个 PID 下。`crates/bc-gui/src/launch_log.rs:69–77`。
- 同一个 **原发送进程**：系统只读属性 `keySenderAuditTokenAttr`（关键字 `tokn`）。`OpenId` 比较完整 32 字节，包含进程代次；不打印原值。它标识进程，**不是**通用请求 ID。本场景能用，是因为 P4V 每次 Diff 各起一次 `open`。[同次稳定、跨次不同的实测](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#从结果倒查输入)；`apps/bcompare/src/mac_open.rs:29–30,61–65`、`apps/bcompare/src/mac_open/split.rs:5–36`。
- 同一个 **比较页**：只在输入已经组成有序对后，比较两侧的规范路径。左、右互换是不同的比较，同名不是同一文件。`crates/bc-gui/src/app.rs:298–309,570–582`。这个判断不能倒过来用来给散落事件找另一半。

## 谁持有状态

```mermaid
classDiagram
    class Handler
    class Ivars {
        RemoteSender sender
        RefCell split
        dispatch()
    }
    class SplitOpens {
        VecDeque recent
        receive()
    }
    class OpenId
    class RemoteSender
    class RemoteInbox
    class MatchaApp
    Handler *-- Ivars : ivars
    Ivars *-- SplitOpens : split
    SplitOpens --> OpenId : recent
    Ivars *-- RemoteSender : sender
    RemoteSender ..> RemoteInbox : mpsc
    MatchaApp *-- RemoteInbox : remote
```

| 图中关系 | 职责与故障定位 |
|---|---|
| `Handler` → `Ivars` | 每个 GUI 进程安装一次。观察者和事件管理器不持有强引用，因此安装函数保留对象到进程结束；不是每个标签页各装一次。`apps/bcompare/src/mac_open.rs:32–43,67–87,109–123`。 |
| `Ivars` → `SplitOpens` → `OpenId` | AppKit 回调内只借用状态完成一次 `receive`，释放 `RefCell` 借用后再转交 UI。存的是各身份自己的第一项或“已关闭”标记，不是全局一个待配文件。`apps/bcompare/src/mac_open.rs:45–57`、`apps/bcompare/src/mac_open/split.rs:40–85`。 |
| `Ivars` → `RemoteSender` → `RemoteInbox` → `MatchaApp` | 进程内 `mpsc` 传 `Result<RemoteOpen,String>`；已有关联的 egui 上下文就唤醒，尚未建窗先入队，`attach` 后触发重绘。`crates/bc-gui/src/remote.rs:24–94`、`crates/bc-gui/src/lib.rs:115–125`、`crates/bc-gui/src/app.rs:466–478`。 |

**容易看错的调用链。** `single_instance`、`accept` 的确出现在代码里，但非 Windows 的 `claim` 返回 Primary、`serve` 不监听。热启动把事件送到原 App 的是 LaunchServices；此处只复用请求解析和 UI 队列，没有另一进程走 Windows 命名管道。`crates/bc-instance/src/lib.rs:147–176`、`apps/bcompare/src/main.rs:414–441`。`/solo`、开发运行走独立窗口时，`run_gui` 仍会为 odoc 补通道（`apps/bcompare/src/main.rs:389–403`）。[早期入口定位](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md#怎么解决的)。

## 主路径：一次多选，两次调用，四次交付

选择 A = `README.md`（仓库 `README#4.md`），B = `pl-pcg-world-partition-builder.md`（仓库 `pl-pcg-world-partition-builder#2.md`）。下图按[验收日志](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#逐步复现)里的 **B 仓库、A 仓库、B 工作区、A 工作区** 展开。`A`、`B` 是说明用代号，不是日志里可见的系统身份。两个 `open` 和身份之间的对应来自独立探针对照，不能从这四个时间戳反算出来。

```mermaid
sequenceDiagram
    participant P as P4V
    participant O as /usr/bin/open（每对一个进程）
    participant L as LaunchServices
    participant M as main / run_gui
    participant H as Handler / Ivars
    participant S as SplitOpens
    participant Q as accept / RemoteSender
    participant U as MatchaApp
    P->>O: 1. 分别交给两个进程 L_B R_B 和 L_A R_A
    O->>L: 2. open -a Matcha.app（两次）
    opt 冷启动
        L->>M: 3. 启动 App，args=[]
        M->>H: 4. install，通知到达时注册 odoc
    end
    L->>H: 5. B 仓库路径
    H->>S: 6. receive(B, B左)，仅记 B
    L->>H: 7. A 仓库路径
    H->>S: receive(A, A左)，另记 A
    L->>H: 8. B 工作区路径
    H->>S: receive(B, B右)
    S-->>H: 9. B 已关闭，返回 B左 B右
    H->>Q: 10. 记录最终对，open_documents
    Q->>U: 11. RemoteOpen(B左, B右)
    L->>H: 12. A 工作区路径
    H->>S: receive(A, A右)
    S-->>H: A 已关闭，返回 A左 A右
    H->>Q: open_documents
    Q->>U: RemoteOpen(A左, A右)
    U->>U: 13. poll_remote，复用或打开标签页
```

图中 `Q → U` 是投递，不表示 UI 已同步绘制；UI 可能在两个请求之间就处理第一个。哪一页最后激活不影响每一页内部的左右顺序。

| 跳 | 数据和状态变化 | 入口或断点 |
|---|---|---|
| 1–2 | 操作系统按包声明决定能否交文件。`public.item`、Viewer、Alternate 使 App 可被选择，不抢默认程序。声明不控制系统是否把一对拆开。 | `tools/xtask/src/main.rs:143–169,359–392`；[调用实证](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md#怎么验证的)。 |
| 3 | `main` 先记录 argv，空位置参数不是失败。进入 `single_instance`，创建 sender/inbox。没有启动文件对、合并或会话时先准备 Home。热启动不要求有新的 `start`。 | `apps/bcompare/src/main.rs:69–83,174–180,414–431`、`crates/bc-gui/src/app.rs:343–356,694–715,747–797`。 |
| 4 | 在事件循环前 `install` 订阅 `NSApplicationWillFinishLaunchingNotification`。通知到达时用 `NSAppleEventManager` 接管 `aevt` / `odoc`，而非替换 winit 的 delegate。过早注册可能被覆盖，过晚则漏启动事件。 | `apps/bcompare/src/main.rs:394–402`、`apps/bcompare/src/mac_open.rs:7–9,75–87,109–123`；[安装时机来源](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md#怎么解决的)。 |
| 5 | `handle_open_documents` 读 `keyDirectObject`（`----`）。单个描述符或从 1 开始的列表逐项转为绝对文件路径。`collect` 收集的是 `Option`，任一坏项让整条列表失效，先记录输入。 | `apps/bcompare/src/mac_open.rs:90–103,141–159`。 |
| 6–7 | `sender_id` 读取原发送者，`OpenId::from_bytes` 做来源检查。依次插入 `(B,Some(B左))`、`(A,Some(A左))`，每次返回 `Ok(None)`，不启动计时器，不调用 UI。 | `apps/bcompare/src/mac_open.rs:45–65`、`apps/bcompare/src/mac_open/split.rs:12–36,71–80`。 |
| 8–9 | B 的第二项只查 B。先 `take()`，令 B 条目变成 `(B,None)`，再检查第二条确实是单项、两条的临时侧标志一真一假。返回有序对，A 仍等待。若 B 工作区先到也返回相同顺序。 | `apps/bcompare/src/mac_open/split.rs:57–69,89–97`。 |
| 10 | `dispatch` 在这次输入是单文件且形成完整对时记 `odoc p4v diff`，随后 `open_documents` 构造 `Request { cwd, args, wait:false }`，用 `io::sink()` 接回复。**日志在解析、读文件和开页之前**。 | `apps/bcompare/src/mac_open.rs:45–57,132–139`。 |
| 11 | `accept` 解析参数并拒绝不支持的调用。`infer` 区分文件对、目录对或三方合并（第 4 个路径是输出）；取出左右，非等待请求 `done=None`，压入队列。 | `apps/bcompare/src/main.rs:478–517`、`crates/bc-script/src/cli.rs:158–182,628–680`、`apps/bcompare/src/routing.rs:250–274,282–305,323–328`、`crates/bc-gui/src/remote.rs:47–66`。 |
| 12 | 同样流程只消费 A，B 不会再被考虑；两对的相对完成次序不固定。 | `apps/bcompare/src/mac_open/split.rs:52–69,115–151`。 |
| 13 | `logic` → `poll_remote` → `open_remote`。先比较已打开页的两个有序路径键。新对才交给 `home::routed` 和 `comparison_view`；文本视图依次读左右，保存原路径。第一对替换唯一 Home，另一对追加。 | `crates/bc-gui/src/app.rs:1628–1629,471–478,522–582,1015–1034`、`crates/bc-gui/src/home.rs:48–76`、`crates/bc-gui/src/text/view.rs:238–247`。 |

## 分支：本次事件能否给出一次完整操作

```mermaid
flowchart TD
    E[handle_open_documents] --> D[descriptor_paths 和 sender_id]
    D --> R{recent 已有该身份吗}
    R -->|是| P{有待收项且这次也是单项吗}
    P -->|否| X[show_error]
    P -->|是| T{恰好一个 p4v_temp 吗}
    T -->|否| X
    T -->|是| S[仓库在左 工作区在右]
    R -->|否| N{有效路径数量}
    N -->|两到四项| F[保留事件内原序]
    N -->|无效或其他数量| X
    N -->|一项| I{有可用 OpenId 吗}
    I -->|否| X
    I -->|是| W[记下第一项 本次不投递]
    S --> A[open_documents]
    F --> A
```

| 分支 | 准确行为和反例 | 代码 |
|---|---|---|
| 无法解码 | 空列表、非文件 URL、非绝对路径或任一项无效，不允许 `filter_map` 丢坏项。否则三方会失去一个角色后被解释为两方。 | `apps/bcompare/src/mac_open.rs:95–102,142–159,227–241`。 |
| 无可用身份 | 缺属性、字节数不对、全零、活着但不是 `/usr/bin/open`，或查询错误不是 `ESRCH`：不给 `OpenId`。完整列表仍可用；单文件不能关联。 | `apps/bcompare/src/mac_open.rs:61–65`、`apps/bcompare/src/mac_open/split.rs:12–36,81–85`。 |
| 已退出 | 冷启动常见 `proc_pidpath_audittoken` 返回非正数且 `errno=ESRCH`。保留系统给的身份，但**不能证明**程序路径；成功返回时不能用残留 errno 判失败。[验证限制](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#verify-sender)。 | `apps/bcompare/src/mac_open/split.rs:24–36`。 |
| 新身份、完整事件 | 两个文件或目录按原序比较，包括两份临时版本；三/四条按参数次序进入合并。若有可用身份也记成已关闭。没有把 4 个文件分成两次 Diff 的规则。 | `apps/bcompare/src/mac_open/split.rs:71–85`、`crates/bc-script/src/cli.rs:654–680`。 |
| 已有身份 | **先查历史再看数量。** 已关闭就拒绝；若挂着一项，下一条必须恰好有一项。坏列表、重复事件或混合批次不允许保留先前路径等第三次补救。 | `apps/bcompare/src/mac_open/split.rs:57–69,154–189`。 |
| 确定左右 | 仅在同一身份的两条单项中调用 `p4v_temp`：剥掉 `/tmp/` 或 `/private/tmp/`，要求第一段以 `(p4v)` 结尾且余下部分含 `/`。恰有一侧匹配才放左。**不比较文件名、不查 P4 服务端，也不验证另一侧确属工作区。** `[临时,临时]`、`[普通,普通]` 拒绝；它不是任意反向 Diff 或拆分 Merge 协议。[角色边界](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#verify-roles)。 | `apps/bcompare/src/mac_open/split.rs:64–69,89–97`。 |

### 一个身份的生命周期

```mermaid
stateDiagram-v2
    state "不在 recent 中" as Unseen
    state "等待：Some(path)" as Waiting
    state "关闭：None" as Closed
    [*] --> Unseen
    Unseen --> Waiting: 新身份和单项
    Unseen --> Closed: 完整列表或坏列表
    Waiting --> Closed: take 后通过或拒绝
    Closed --> Closed: 同身份再次投递则拒绝
    Waiting --> Unseen: 达容量被淘汰
    Closed --> Unseen: 达容量被淘汰
```

- 只对有 `OpenId` 的记录画状态。`recent` 中的 `None` 表示**关闭**，`receive` 返回 `Ok(None)` 表示**尚未收齐**，`paths=None` 表示**解析失败**。混淆三个 `None` 会导致重复消费或把等待当错误。`apps/bcompare/src/mac_open/split.rs:45–85`、`apps/bcompare/src/mac_open.rs:45–57`。
- 第一个有效单项只挂在自己的身份下；少一半可能只看见 Home 或原来的标签页，没有超时弹框。最多 **1024 个身份**，包含已关闭的标记，查找为有界线性扫描。每个新身份插入前按先入先出淘汰，不按命中或时间更新。很迟的后半条会被当成新单项，可能漏开；旧条目不会借给别的身份。关闭标记只在保留期间阻止重放。`apps/bcompare/src/mac_open/split.rs:40–47,57–60,71–80,174–189`。[容量选择](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#摘要)。

## 确定输入以后：界面与失败路径

```mermaid
flowchart LR
    S[SplitOpens] -->|拒绝| E[RemoteSender.show_error]
    S -->|完整请求| A[accept]
    A -->|解析或入队失败| K[Responder 到 io::sink]
    A -->|成功| Q[RemoteSender.send]
    E --> D[poll_remote]
    Q --> D
    D -->|错误| H[remote_error 到 Home]
    D -->|请求| V[open_remote]
    V -->|有序路径相同| R[reuse_comparison]
    V -->|新比较| F[comparison_view]
    F -->|失败| H
    F -->|成功| O[open_handoff]
    V -->|合并| M[merge_view]
    M -->|成功| O
    M -->|失败| H
```

- **拒绝与错误。** `show_error` 送 `Err`；`poll_remote` 转 `remote_error`，`go_home` 激活或插入一个 Home，不用错误覆盖脏页。提示从卡片下方开始，按宽度折行。窗口已退出时提示也可能无法送达。`crates/bc-gui/src/remote.rs:55–66`、`crates/bc-gui/src/app.rs:471–489,844–857`、`crates/bc-gui/src/home.rs:1026,1135–1148`、`crates/bc-gui/src/app_tests.rs:865–884`。
- **有一条容易漏看的失败路径。** `accept` 内参数解析失败或命中 `unsupported`，以及 UI 关闭导致 `send` 失败，都会走回复。文档入口使用 `Responder::new(std::io::sink())`，这些错误**不一定在 Home 可见**。这是读代码得到的限制，不是本案已发生的原因。`apps/bcompare/src/mac_open.rs:132–139`、`apps/bcompare/src/main.rs:478–490,506–529`。
- **已打开。** `same_file_key` 优先规范化，失败回退到绝对路径；macOS 这里不主动转小写。只命中同一左右顺序时复用并重置 `disk_checked_tab`；磁盘变更另按偏好检查，不等于无条件强制重读。`crates/bc-gui/src/app.rs:298–309,426–448,570–582,1138`。P4V 可能重写同一路径的临时文件，见[磁盘重载](../features/disk-change-reload.md)。
- **新比较。** 两边都是目录先走文件夹，否则表格优先于二进制，最后才是文本。文本左右分别 `load`，失败回 Home，成功替换唯一 Home 或追加页。`crates/bc-gui/src/home.rs:60–76`、`crates/bc-formats/src/route.rs:113–123`、`crates/bc-gui/src/app.rs:528–565,1015–1034`、`crates/bc-gui/src/text/view.rs:238–247`。
- **合并不是普通 Diff。** 完整列表进入 `merge_launch` → `merge_view`，不按普通文件对去重。文档入口 `wait=false`；能显示页面不能证明 P4V 正在等待结果。[未验证范围](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#verify-merge)。`apps/bcompare/src/main.rs:491–511`、`crates/bc-gui/src/app.rs:513–521,686–693`。

## 维护时不能破坏的条件

| 条件 | 违反后会看到什么 | 最先检查 |
|---|---|---|
| 声明可接收文件并在冷启动事件前安装处理器 | 系统弹“cannot open files”或只有冷启动没结果 | `tools/xtask/src/main.rs:160–169`、`apps/bcompare/src/mac_open.rs:75–86,109–122`。 |
| 一个可用身份只代表一次调用，不用接收 PID 或相近时间作键 | 两份仓库文件互比、两份工作区文件互比；同名时更难看出 | `apps/bcompare/src/mac_open.rs:61–65`、`apps/bcompare/src/mac_open/split.rs:12–36,57–69`。用并发探针对比发送者，不要增减延迟。 |
| 确认归属后才定左右，按输入类型区别完整列表和拆分事件 | 两个正确文件左右颠倒，或历史版本比较无故被拒 | `apps/bcompare/src/mac_open/split.rs:64–85,92–97`；按反方向投递两条单项，再单独投递完整双项。 |
| 坏项不能被跳过；关闭或淘汰的记录不得把路径交给别的身份 | 合并降为比较、同一请求重复打开，或把前一次孤儿带入下一次 | `apps/bcompare/src/mac_open.rs:142–159,227–241`、`apps/bcompare/src/mac_open/split.rs:154–189`。 |
| 请求判断、队列投递、UI 成功是三个不同观察点 | 日志看似成功但没页，或标签数量少于请求数 | 先看 `apps/bcompare/src/main.rs:478–529`，再看 `crates/bc-gui/src/app.rs:471–489,522–582`；检查复用和错误。 |
| 观测记录也要独立成行 | 一行出现两段时间戳或 `pid= pid=`，不能可靠还原先后 | `crates/bc-gui/src/launch_log.rs:59–79,109–143`。预先格式化、追加写，超过上限时重置文件；不保证多个进程同时轮转没有丢行。 |

## 为什么采取这些做法

| 谁定 | 决定和取舍 | 来源 |
|---|---|---|
| 用户 | 继续用 `/Applications/Matcha` + `%1 %2`，不允许错配；不能把换调用方式作为前提。外部行为相同不等于证明内部实现相同。 | [需求与偏离](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#摘要) |
| AI：原实现中保留的部分 | 声明通用文档类型，用启动通知接管 odoc，不接管 winit delegate。复用 `accept` 和应用内队列，代价是无调用方接收这里的回复。 | [原入口的选择](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md#摘要) |
| AI：本次修复 | 原始发送身份包含进程代次。`acat` 在样本中跨调用相同，`tran` 为 0，`rtid` 每条不同，PID 可复用。启用 NSData、libc，允许冷启动 `ESRCH`，换取已退出时无法核验可执行路径的限制。 | [探针对照](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#逐步复现)、`apps/bcompare/Cargo.toml:28–31` |
| AI：本次修复 | 用 P4V 临时目录角色，不拿 `#`、同名或到达顺序定左右。两个目录不同并不必然拆分；测试文件加隔离属性可复现，换通配类型声明仍能拆分。不要修改用户文件属性。 | [误判与转折](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#从结果倒查输入) |
| AI：本次修复 | 1024 条有界状态、先消费后校验、整条解码、错误回 Home、修提示布局与整行日志。容量是折中，不是系统保证。临时回环库、独立 App 和独立 HOME 只用于实验。 | [自主决定及替代方案](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#摘要) |
| 从代码推断 | 未配齐不会自动弹超时提示；只在缓存窗口内记得旧身份已关闭；`accept` 的错误回复可能落到 sink。不要把没有提示当成功。 | [边界](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#关键概念与细节)、`apps/bcompare/src/mac_open.rs:45–57,132–139` |

## 亲眼验证与排障

### 先找第一个不符合预期的观察点

Tools › Options › Logging 查开关与 Name，默认 `~/Library/Logs/Matcha/launch.log`。`settings.txt` 对应键在 `crates/bc-gui/src/settings.rs:21–23,75–77,135–149`；上限默认 256 KB（`crates/bc-session/src/prefs.rs:128–145`）。日志每次写前读设置，已有记录不因关闭开关而删除。**不要先清日志**。以下只显示事件类别，完整路径在本地核对，别把未经脱敏的日志贴到公共渠道。

```bash
LOG="$HOME/Library/Logs/Matcha/launch.log"  # 若 Name 已改，替换成实际路径
/usr/bin/plutil -lint /Applications/Matcha.app/Contents/Info.plist
/usr/bin/plutil -extract CFBundleDocumentTypes xml1 -o - /Applications/Matcha.app/Contents/Info.plist
rg -o 'start ppid=[0-9]+ args=\[\]|odoc p4v diff|odoc rejected: invalid document list|odoc \[' "$LOG" | tail -20
```

| 看到的原文或症状 | 怎么判断 | 下一步 |
|---|---|---|
| 没有新 `start` | 可能是热启动、日志关闭、路径不同或实例不同 | 查新 `odoc`、Logging 和进程路径。`crates/bc-gui/src/launch_log.rs:11–23,49–57`。 |
| `start ppid=1 args=[]` 后没有 `odoc [` | 冷启动了，但没有可见投递 | 查包声明和 `will_finish_launching`，不要给 CLI 解析器打补丁。若刚换了 plist，在本地安装流程核对注册状态。 |
| `odoc ["<L>", "<R>"]` | 已是一整对，不产生 `odoc p4v diff` | 查 `accept` 和目标标签页。 |
| 两条单文件 `odoc [`，无最终记录 | 可能身份缺失、分属不同调用、只到一半、角色不互补，或日志已轮转 | 先看 `receive` 返回值；仅靠日志不能区分所有分支。 |
| `odoc rejected: invalid document list` 或 `Cannot open: …` | 前者是解码失败，后者也可能来自视图加载 | 检查 `descriptor_paths`、`show_error` 与 `remote_error`，看是哪一层先拒绝。 |
| `odoc p4v diff ["<L>", "<R>"]` | 只证明有序对已生成 | 若路径错，查身份和临时目录规则；若路径对，查解析、入队、视图复用。路径和内容均确认后才分析文本对齐。 |

### 最小冷、热复现（已安装的 App）

用临时文件，先正常退出无脏页的 Matcha；不便退出时只做热启动。以下 `/bin/bash` 命令不改 P4V；安装版会像正常打开一样更新最近记录。若要完全隔离偏好或验证 debug，改用[交接卡步骤 2–5](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#逐步复现)。

```bash
D=$(mktemp -d /private/tmp/MatchaEventCheck.XXXXXXXX) || exit 1
P="${D}(p4v)"; APP=/Applications/Matcha.app
mkdir -m 700 "$P" || exit 1
mkdir -p "$P/server/depot" "$D/ws"
for file in A B; do
  printf '%s depot\n' "$file" > "$P/server/depot/$file#1.md"
  printf '%s local\n' "$file" > "$D/ws/$file.md"
done
chmod 0555 "$P/server/depot/"*.md; chmod 0755 "$D/ws/"*.md
/usr/bin/xattr -w com.apple.quarantine '0082;60000000;MatchaTest;' "$D/ws/"*.md
both() {
  /usr/bin/open -g -a "$APP" "$P/server/depot/A#1.md" "$D/ws/A.md" & a=$!
  /usr/bin/open -g -a "$APP" "$P/server/depot/B#1.md" "$D/ws/B.md" & b=$!
  wait "$a"; wait "$b"
}
both
# 等窗口就绪，核对两个标签页，再运行下一句。wait 只等 open 返回，不等 UI。
both
```

预期左右分别为 `A#1.md ↔ A.md`、`B#1.md ↔ B.md`；热启动可以复用。若系统本次直接送双项列表，只证明完整分支。要重现拆分，先看原始列表长度，再用[接收探针、16 组同名压力和独立 P4V 菜单步骤](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#逐步复现)。只对新建夹具加隔离属性，**不**清除或改写工作区属性。关闭测试标签后，在同一个 shell 仅清除上述四个测试文件和对应的空目录：

```bash
if [[ "$D" == /private/tmp/MatchaEventCheck.???????? && "$P" == "${D}(p4v)" ]]; then
  rm -f "$P/server/depot/A#1.md" "$P/server/depot/B#1.md" "$D/ws/A.md" "$D/ws/B.md"
  rmdir "$P/server/depot" "$P/server" "$P" "$D/ws" "$D"
fi
```

### 定位断点与自动回归

在仓库根编译；`rust-lldb` 以独立 debug App 的可执行路径为目标。下面为交互式命令清单，断点条件是**观察条件**，不要求 LLDB 能求值所有 Rust 泛型。`target/debug/matcha` 本身不是已注册的 App。调试完整事件时让独立 App 先运行，附加该进程后由另一个终端发起热启动；暂停调试会改变发送进程的存活状态，应再做不带断点的对照。

```bash
pwsh -ExecutionPolicy Bypass -File tools/dev-build.ps1 -NoKill
cargo test -p bcompare --bin matcha mac_open
cargo test -p bc-gui --lib -- rejected_external_opens multiline_error handing_off_an_already_open a_handoff_replaces launch_log::tests
cargo test -p xtask
```

基线第一组应为 8 个 macOS 测试通过，包含 24 种交错排列、相同文件名与不同代次、缺身份、两边同类、坏项、重复、淘汰、完整列表和合并角色。其他组确认 Home、复用、日志及包声明，不得有失败。完整相关集为 `23 + 4 + 43 = 70`，命令与记录见[验收卡](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#逐步复现)。

```bash
# 先完成交接卡步骤 2 和 4，APP 指向独立测试包。只附加这个测试进程。
PID=$(ps -axo pid=,comm= | awk -v p="$APP/Contents/MacOS/matcha" '$2==p {print $1}')
[[ "$PID" =~ ^[0-9]+$ ]] && rust-lldb -p "$PID"
```

```text
breakpoint set --file mac_open.rs --line 97
breakpoint set --file split.rs --line 32
breakpoint set --file split.rs --line 57
breakpoint set --file split.rs --line 64
breakpoint set --file main.rs --line 479
breakpoint set --file app.rs --line 523
breakpoint set --file app.rs --line 535
continue
```

| 停在哪里 | 满足什么条件时看什么 |
|---|---|
| `apps/bcompare/src/mac_open.rs:97–102` | 明明点了 Diff 却无对，检查解码后 `paths` 是缺失、单项还是完整列表；别把原始描述符打印到共享日志。 |
| `apps/bcompare/src/mac_open/split.rs:32–36` | 没有可用身份时，先分辨路径查询成功、`ESRCH` 和其他错误；不要把返回值为正时的旧 errno 当失败。 |
| `apps/bcompare/src/mac_open/split.rs:57–64` | 第二项到来时，只确认是否命中同身份、`pending` 是等待还是关闭、两侧角色是否互补；不要导出原始系统身份。 |
| `apps/bcompare/src/main.rs:479–492,506–529` | 已有最终记录却没有新结果，核对请求是否有两个位置参数、是否误入合并或被拒绝、队列是否还连接。 |
| `crates/bc-gui/src/app.rs:523–540,570–582` | 已入队但窗口看似没变，观察复用命中和视图打开错误。若字节内容不符，查 `crates/bc-gui/src/text/view.rs:238–247` 与 `crates/bc-gui/src/app.rs:426–448`。 |

在 LLDB 中用 `continue` 走到下次命中，结束用 `process detach`、`quit`。以上断点是维护建议，非本次现场采样来源。

## 待决与未验证

当前需求[无待拍板事项](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#摘要)。解决下面任何一项后，从这里移出，写明版本、输入、观察与对应卡片后续记录。

1. [调用方和系统版本变化](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#verify-sender)：确认仍一对一进程；若改用常驻发送者，应寻找请求级标识或完整投递协议。
2. [其他临时目录、反向比较](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#verify-roles)：现规则不是通用的参数顺序恢复器。
3. [真实 P4V Merge 等待及回写](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#verify-merge)：同一事件 3/4 参数测试不等于端到端验收。
4. [参考软件的内部实现](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md#verify-reference)：包声明和行为对照不能证明内部使用什么字段。

## 相关文档

- [命令行与 P4V Diff](../features/cli-and-scripting.md#macos-p4v-diff) · [GUI、日志与标签页](../features/gui-shell.md) · [合并配置](../features/text-merge.md#p4v-配置)。

## 相关交接卡

- 2026-12-25 [macos-p4v-isolate-concurrent-diffs](../handoffs/2026-12-25-macos-p4v-isolate-concurrent-diffs.md)：从两对交错样本找到发送进程边界，分别验证请求归属、左右角色和 UI 结果。
- 2026-12-11 [macos-p4v-open-documents-pairing](../handoffs/2026-12-11-macos-p4v-open-documents-pairing.md)：首次定位 `open -a`、包声明和启动时机；保留当时证据，不再使用按时间配对的实现。
