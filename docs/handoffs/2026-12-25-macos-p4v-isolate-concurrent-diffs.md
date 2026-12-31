---
date: 2026-12-25
project: Matcha
system: macOS 外部调用入口（P4V Diff、LaunchServices、比较标签页）
type: 排障
map: ../maps/macos-open-documents.md
---
# 保留 P4V 的 App 配置，修复并发 Diff 把不同文件放进同一个比较页

## 摘要

### 1. 做了什么

用户在 Pending 中同时选中两份文件，期望看到每份文件的仓库版本与工作区版本。实际第一页是两份仓库文件，第二页是两份工作区文件。**不是文本行没对齐，而是载入比较引擎之前，两个输入就已经选错。** 这是可编辑视图，遇到可疑页先停止复制、保存和合并，核对完整路径。没有证据表明本次发生误写。

用户要求：不能碰运气配对；保留与 Beyond Compare 一样的使用方式。最终 P4V › Preferences › Diff › Other application 仍为 **Application `/Applications/Matcha`**（选择 `/Applications/Matcha.app`），**Arguments `%1 %2`**。无需额外程序、改参数或清除文件隔离属性。未修改用户的 P4V Diff、Merge 或工作区文件。没有更改文本 diff 算法。

**交付与版本。** 工作区是 Matcha 仓库。故障基线 `1763da2`，本次实现的本地提交依次为 `2cbd65f`（先禁止无依据的配对）、`00b1c88`（启动日志按行追加）、`0a51bc1`（按原发送进程隔离并恢复原 App 入口）。以下代码行号均以 `0a51bc1` 为准，另标版本的除外。无新分支、未推送。实施时验证的是临时独立标识的 debug App。整理本卡时用户已确认可用，`cmp -s` 核对安装版主程序与本地 release 主程序字节相同，安装版包含新日志标志，常规日志也已记录这两组正确结果。**安装发生在实施验证之后，本会话没有执行该次覆盖安装；不能从文件相同推出由谁安装或安装包的完整来源。**

| 落点（仓库根相对路径） | 改它的理由 |
|---|---|
| `apps/bcompare/Cargo.toml:28–31`、`Cargo.lock:481–496` | 仅 macOS 分支启用 Foundation 的 NSData，并直接依赖已有的 libc，读取系统身份、判别仍在运行的发送程序。 |
| `apps/bcompare/src/main.rs:389–403,478–518` | 在 GUI 启动前交给文档处理器一条 UI 通道，完整请求继续共用 `accept`；没有为 P4V 另写比较器。 |
| `apps/bcompare/src/mac_open.rs:25–65,90–121,132–160,185–256` | 读取原始发送者属性，按整条事件解码，拒绝坏项，投递可用的请求并记录最终左右；包含原生描述符测试。 |
| `apps/bcompare/src/mac_open/split.rs:5–97,115–190`（新） | 分开处理“是不是同一次调用”和“哪个是仓库版本”；状态有上限；覆盖交错、逆序、同名、身份复用及拒绝路径。 |
| `crates/bc-gui/src/remote.rs:33–86`、`crates/bc-gui/src/app.rs:471–489,491–552,844–856` | 队列能传打开请求或错误；错误统一显示在 Home，避免把旧页误当新结果。等待方仍可收到失败。 |
| `crates/bc-gui/src/app_tests.rs:865–884`、`crates/bc-gui/src/home.rs:1026–1050,1135–1148,1412–1445` | 多个拒绝只显示一个 Home，保留脏页；多行提示从卡片底部以下起排，约束换行与裁切。 |
| `crates/bc-gui/src/launch_log.rs:49–79,109–143` | 并发实测发现一行日志也会被拆写；先格式化整行再追加，另测多线程记录完整性。 |
| `README.md:34`、`docs/features/cli-and-scripting.md:76–93`、`docs/features/gui-shell.md:41–59`、`CHANGELOGS.md:7–9` | 写明旧配置仍有效、错误处理、验收信号。 |
| `docs/maps/README.md:22`、[入口地图](../maps/macos-open-documents.md) | 用现行分组方式替代旧时间窗口说明；历史推理留在[12 月 11 日交接卡](2026-12-11-macos-p4v-open-documents-pairing.md)。 |

**偏离需求及更正。** 中途一度要求把 Application 换成 `/usr/bin/env`，这能绕开拆分但改变了操作方式，而且直接执行会分开起窗。用户明确否决，最终从提示、文档和前置条件中撤掉。要求对齐的是使用方式，未证明对方产品内部也用同一实现。

### 2. 三条结论

1. **先查两边到底打开了什么。** `args=[]` 只是 App 冷启动没带位置参数。另有 `odoc`（打开文档事件）才是这里的输入。缩短 3 秒窗口解决不了在同一毫秒交错的事件。
2. **请求归属和左右角色是两份证据。** 本机的 P4V 每次 Diff 各起一个 `open`。先用系统附带的完整原发送进程身份隔离请求；只在同一身份内检查哪一侧属于 P4V 临时目录。不按文件名寻找另一侧，也不把先到的文件当左边。单条完整列表则尊重原顺序。
3. **不要把进程身份当作通用请求号。** 若调用方常驻并连续发多个请求，该假设就不成立。拆开的两份普通文件、两份临时文件均不能据此确定左右；单个有效身份只来一半时没有定时器催出结果。完整列表的两份历史版本仍可比较。不能把已测的 Diff 扩大成对拆分 Merge 的保证。

### 3. 需要我拍板的事

无（0 项）。当前故障已由用户验收。不需要在“改 P4V 设置”和“恢复延迟”之间选一个。下列兼容性问题不阻塞现有用法。

### 4. 你替我做了、但我没要求的决定

用户决定保留 App 入口、不能串单；下列具体实现由助手选定。

| 选择 | 依据、放弃的选项与改回代价 |
|---|---|
| 读 `keySenderAuditTokenAttr`（`tokn`，只当不透明字节比较），借 `proc_pidpath_audittoken` 过滤仍在运行的非 `open` 进程 | 普通 PID 可复用；`acat` 实测指向共同的系统转发服务。引入 macOS 原生调用、NSData 和 libc，不碰其他平台。若移除原生查询，需要另证常驻发送者不会串单。`apps/bcompare/src/mac_open.rs:29–30,61–65`、`apps/bcompare/src/mac_open/split.rs:5–37`。 |
| 查询报 `ESRCH` 时仍保留原始身份，其他查询错误不给身份 | 冷启动实测进程早已退出，强求还能查到可执行路径会拒绝正常请求。代价是退出后不能再证明原程序就是 `open`；此时仍要求身份相同、临时路径角色互补。不是鉴权方案。 |
| 以 `/tmp/` 或 `/private/tmp/` 下首段以 `(p4v)` 结尾且后面仍有分隔符为临时侧 | 实测原系统可能重排，空格可能被 P4V 改成下划线。按 basename 或 `#` 判断会拒绝或误认。规则只是路径形状，不查询服务端、不验证另一侧真的在工作区。换命名布局需新增真实样本与正反例，不能通过放开跨身份查找来修。`apps/bcompare/src/mac_open/split.rs:64–69,89–97`。 |
| `VecDeque` 记最近 1024 个身份，待收、已消费和已拒绝共用容量 | 不用固定延迟，先到一半不阻塞 UI，第二半一到即处理。`take()` 先关闭条目再判断，坏项不能留给下次补齐。按插入顺序淘汰，不是按时间过期，也不是每次命中刷新；容量为工程选择，不是测出的系统上限。缩小会增加漏开，增大会增加线性查找与存储成本。`apps/bcompare/src/mac_open/split.rs:40–85`。 |
| 额外收紧坏描述符处理、复用 Home 错误链路、修提示布局和日志 | 若丢掉一项再按数量推断，三方可能变两方；只写 stderr 会让人停在旧页。原提示压字，旧日志曾拼出两个 PID。改回会损失这些保护；日志按行追加不承诺跨进程轮转无丢失。`apps/bcompare/src/mac_open.rs:142–160`、`crates/bc-gui/src/app.rs:471–489`、`crates/bc-gui/src/launch_log.rs:59–79`。 |
| 用本机回环测试库、独立 HOME、临时 App 和合成隔离属性复现 | 避免改真实偏好、提交项目数据或反复让用户点 Diff。测试只在临时服务器提交夹具，临时进程和目录已经清理；重做要重建。没有给用户系统增加常驻代理或额外启动器。 |

### 5. 尚未验证的假设

共 **4 项**。下文的实测只覆盖当时的系统与输入。

1. <a id="verify-sender"></a>**不同 macOS/P4V 版本仍是一对一个发送进程。** 若 P4V 改为常驻进程直接投递，进程身份将不等价于请求。升级后做复现步骤 3、5、6，观察两次独立 `open` 的分组，再用真实 Pending 多选；不要只看 `pid=`（那是 Matcha 的 PID）。冷启动 `ESRCH` 的来源无法事后核实；未在不同系统上穷举有关分支。
2. <a id="verify-roles"></a>**其他工作区、临时目录布局、反向比较也符合当前角色约定。** 若不是一临时一普通，拆分路径会拒绝；若实际希望工作区放左而事件又被拆开，现规则仍把临时侧放左。用相同目录名、同名文件、非标准临时路径及反向输入交叉测，逐对比对明确指定的期望值。两边同类的拒绝分支有单测，未穷举所有 P4V 操作。
3. <a id="verify-merge"></a>**macOS P4V Merge 的投递、等待、回写。** 单测只验证同一事件内 3/4 路径的角色；`apps/bcompare/src/mac_open.rs:132–139` 明确 `wait:false`。若拆为多条事件，无法保证恢复四个角色，尤其不能从收到的第一条双项列表断言后来没有别的项。需在一次性工作区分别验冲突取消、保存、返回码、结果路径和 P4V 的实际等待情况；不在生产文件上试。
4. <a id="verify-reference"></a>**Beyond Compare 内部怎样关联。** 只核对过文档类型声明，并在自有探针换同类声明，仍能复现拆分。不能据此声称它用了同一算法。若要确认行为，在相同系统、同组临时文件上分别发起两次并发请求，核对实际两侧；确认内部理由另需厂商资料或直接证据。这不影响 Matcha 当前结论。

### 6. 下一步

- **可直接做：** 复发先取步骤 1 的最小证据，再按步骤 4 重放；入口正确而窗口不对时查 `crates/bc-gui/src/app.rs:523–582`，不要重写事件关联。升级 P4V 后重跑同名压力用例。
- **需等决定：** 无。未安排扩展 Merge、改变默认设置、发布到远端或修改被学习的代码。

## 怎么解决的

### 从结果倒查输入

1. **原始状态。** 旧实现 `1763da2:apps/bcompare/src/mac_open.rs:33–63,95` 只有一个全局待配文件。3 秒是准入上限，不是固定睡 3 秒。发现第二个单文件就按先后凑一对。它能应付单次 Diff，却没有记录两条事件为什么属于同一次请求。
2. **用真实轨迹推翻旧假设。** 截图两页分别是“仓库对仓库”“工作区对工作区”。同一 Matcha 进程的四条路径恰好解释了两页，不必先怀疑 diff 引擎。先禁掉盲配，再按用户要求保留原入口。临时改命令行的弯路见摘要，不是维护步骤。
3. **把系统行为和应用行为分开。** 两目录的普通测试文件也能成组送达，说明“目录不同就一定拆”并不成立。给测试工作区侧加上同类隔离属性后复现单项事件；反向传路径也观察到临时侧仍先到。把测试程序的文档声明换成通配扩展名和 Editor 也未消除拆分。这是对照观察，不是对 LaunchServices 所有分组规则的推断。
4. **找到能区分请求的字段。** 探针将每个 `open` 的 PID 同收到事件的原发送者、实际转发者和事务字段对照。`tran` 多条为 0，`rtid` 每条不同，`acat` 跨调用相同；原发送者 `tokn` 同次相同、不同次不同。冷启动回查路径常为 `ESRCH`，热启动可查到 `/usr/bin/open`。由此选完整原身份而非 PID、时间戳或文件名。证据见步骤 3。
5. **最后才定左右和交付。** 先按身份取出另一半，再用临时目录角色定向；任一项解码失败不能跳过。两条请求交错、后到先到、相同文件名都拿已知期望路径做断言。最后看真实窗口和安装版日志，确认没有只在单测里解决问题。

### 可以迁移的两种办法

- **把问题拆成“归属、角色、展示”三次验证。** 适用于一次请求拆多条消息、异步回调或跨进程投递。先造 A、B 两个请求，各有左右两个输入。记录调用方的真实边界和接收端的原始顺序，查哪些字段在同次内稳定、跨次不同，再单独验证左右。不要用结果正确反推字段一定可靠。步骤 3 是最小接收端；`apps/bcompare/src/mac_open/split.rs:115–151` 是全部 24 种排列和同名反例模板。若来源是常驻服务，必须换成真正的请求 ID 或完整消息，不能照搬进程身份。
- **用反例验证观测手段。** 适用于“看日志以为顺序错了”的故障。用 2 个并发写者分别打印能校验的整行，再核对每个发送请求的期望对。发现交织时先把一条记录组装好再追加，另做轮转测试。`crates/bc-gui/src/launch_log.rs:75–77,109–143` 与步骤 5 给出模板。本次旧日志里的 `pid= pid=` 说明日志也会出错，但两窗口标题正确，不能把两种交错当成同一故障。

**如果重来。** 更短路径是：①先保留现场并列出正确路径对；②直接做两个并发请求的接收端探针，至少覆盖带隔离属性和反向顺序；③查原发送者的生命周期，做 24 种排列；④用真实 App 做冷、热与同名验证。可省去改 P4V 参数的试验和为此绕进 `p4vc` 的尝试。没有独立计时或可靠的总轮次统计，不估数字。

### 逐步复现

下面区分**当时证据**与**重建命令**。当时临时目录已删，重建脚本把散落命令合并，用新目录、合成文件和局部编号代替个人数据及原始系统身份。不把重建脚本说成当时逐字执行过的原件。所有 shell 段在 Matcha 仓库根目录打开的同一个 `/bin/bash` 中顺序运行；不需要 checkout、发布、改 P4V 真实设置或清空现有日志。

#### 0. 环境与版本

实测环境：macOS 27.0.1，Darwin 27.0.0 arm64，`/bin/bash` 3.2.57，Rust/Cargo 1.99.1，PowerShell 7.6.1，Apple clang 21.0.0，P4V 2024.3、隔离服务器 P4D 2022.2。`p4`/`p4d` 仅步骤 6 需要。当前系统 SDK 由 `xcrun` 解析，不把本机 SDK 路径写死。工具常见位置：`$HOME/.cargo/bin/{cargo,rustfmt}`、`/opt/homebrew/bin/pwsh`、`/usr/bin/{open,clang,xcrun,codesign,plutil,xattr}`、`/usr/local/bin/{p4,p4d}`、`/Applications/{p4v.app,p4vc,Matcha.app}`。使用可用的 Python 3 与 `rg`。

```bash
export ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
export D="$(mktemp -d /private/tmp/MatchaEventCheck.XXXXXXXX)"
export P="${D}(p4v)"                       # 合成临时根，必须直接在 /private/tmp 下
export W="$D/work space" APP="$D/Matcha.app"
export L="$D/home/Library/Logs/Matcha/launch.log"
export SDK="$(/usr/bin/xcrun --show-sdk-path)"
mkdir -m 700 "$P" || exit 1
mkdir -p "$W" "$D/home/Library/Logs/Matcha" "$D/home/.config"
printf 'scratch=%s\n' "$D"
sw_vers -productVersion; uname -mrs; /bin/bash --version | head -1
command -v cargo rustfmt pwsh rg python3
rustc -V; cargo -V; /usr/bin/clang --version | head -1
git status --short --branch
git log -3 --format='%h %cs %s'
git diff --stat 1763da2..0a51bc1
git show 1763da2:apps/bcompare/src/mac_open.rs | rg -n 'PAIR_WINDOW|self.pending|filter_map'
```

旧版定位输出：`33:const PAIR_WINDOW: Duration = Duration::from_secs(3);`，`55: ... now.duration_since(at) <= PAIR_WINDOW => Some(vec![first, path]),`。若正在排查新版，不要切回旧提交覆盖当前文件，直接 `git show` 查看历史。

#### 1. 保存现场：确认工具路径、版本、入参与实际配对

先看 P4V › Preferences › Diff 的默认项及扩展名覆盖项。磁盘 XML 是保存值，运行中的 UI 可能尚未写盘。下面只输出能公开的字段或类别，不打印整个偏好、进程命令行、用户目录和文件内容。实际日志位置以 Matcha › Tools › Options › Logging 的 Name 为准，默认开启、256 KB，超过上限后下一次写入会清空。关了日志或检查错文件不等于没有事件。

```bash
export LIVE_LOG="$HOME/Library/Logs/Matcha/launch.log"
export PREFS="$HOME/Library/Preferences/com.perforce.p4v/ApplicationSettings.xml"
python3 - <<'PY'
import os, xml.etree.ElementTree as ET
root=ET.parse(os.environ['PREFS']).getroot()
for group in root.findall(".//Associations[@varName='DiffAssociations']"):
    for a in group.findall('Association'):
        app=a.findtext('Application',''); args=a.findtext('Arguments','')
        print('Diff:',app if app in ('/Applications/Matcha','/Applications/Matcha.app') else '<OTHER_APP>',
              args if args=='%1 %2' else '<OTHER_ARGUMENTS>')
PY
/usr/bin/plutil -lint /Applications/Matcha.app/Contents/Info.plist
/usr/bin/plutil -extract CFBundleDocumentTypes xml1 -o - /Applications/Matcha.app/Contents/Info.plist
if cmp -s target/release/matcha /Applications/Matcha.app/Contents/MacOS/matcha; then
  echo 'installed main == local release main'
else
  echo 'missing or different main; check build provenance'
fi
/usr/bin/strings /Applications/Matcha.app/Contents/MacOS/matcha | rg -q 'odoc p4v diff' && echo 'pair log marker present'
```

**实际操作。** 在 Pending 选中两个有真实内容差异的已打开文件，先记下每对完整预期路径和左右角色，再点一次 Diff。冷启动前只正常退出可安全关闭的 Matcha；有脏页不要强退，先做热启动。在受控机器本地看原始日志，分享前做脱敏。下段只保留本案公开文件名，其他路径给稳定的局部编号，编号相同表示完整路径相同。`pid=` 是接收端进程，不是分组键。

```bash
python3 - <<'PY'
import os,re,pathlib
names={'README.md','README#4.md','pl-pcg-world-partition-builder.md','pl-pcg-world-partition-builder#2.md'}
keys={}
for line in pathlib.Path(os.environ['LIVE_LOG']).read_text(errors='replace').splitlines()[-30:]:
    if ' start ' in line:
        print(line.split(' start ')[0], 'start', 'args=[]' if line.endswith('args=[]') else 'args=<REDACTED>')
    elif ' odoc ' in line:
        prefix,body=line.split(' odoc ',1)
        print(prefix, 'odoc p4v diff' if body.startswith('p4v diff ') else 'odoc', end=' ')
        for p in re.findall(r'"((?:[^"\\]|\\.)*)"',body):
            n=p.rsplit('/',1)[-1]; tag=keys.setdefault(p,len(keys)+1)
            print('<P4V_TMP>' if '(p4v)/' in p else '<OTHER_ROOT>', n if n in names else '<FILE>',tag,end='; ')
        print()
PY
```

**实测关键原文，路径、PID 已替换。** A = README，B = builder。故障时 A 左→B 左→A 右→B 右，首末仅差 `0.087 s`：

```text
1798209707.841 pid=<MATCHA_PID> start ppid=1 args=[]
1798209708.066 pid=<MATCHA_PID> odoc ["<P4V_TMP>/README#4.md"]
1798209708.152 pid=<MATCHA_PID> odoc ["<P4V_TMP>/pl-pcg-world-partition-builder#2.md"]
1798209708.153 pid=<MATCHA_PID> odoc ["<WORKSPACE>/README.md"]
1798209708.153 pid=<MATCHA_PID> odoc ["<WORKSPACE>/pl-pcg-world-partition-builder.md"]
```

整理本卡时的最近一次常规日志仍然是交错投递，**这次 B 左和 B 右在前后两条不同事件中，最终仍还给 B**：

```text
1798212405.655 pid=<MATCHA_PID> start ppid=1 args=[]
1798212405.946 pid=<MATCHA_PID> odoc ["<P4V_TMP>/pl-pcg-world-partition-builder#2.md"]
1798212406.067 pid=<MATCHA_PID> odoc ["<P4V_TMP>/README#4.md"]
1798212406.068 pid=<MATCHA_PID> odoc ["<WORKSPACE>/pl-pcg-world-partition-builder.md"]
1798212406.068 pid=<MATCHA_PID> odoc p4v diff ["<P4V_TMP>/pl-pcg-world-partition-builder#2.md", "<WORKSPACE>/pl-pcg-world-partition-builder.md"]
1798212406.068 pid=<MATCHA_PID> odoc ["<WORKSPACE>/README.md"]
1798212406.076 pid=<MATCHA_PID> odoc p4v diff ["<P4V_TMP>/README#4.md", "<WORKSPACE>/README.md"]
```

`odoc p4v diff` 只表示拆分请求已决定左右，记录时还没交给 `accept`。一条事件直接带两个文件不需要这行。最终要再看标签页两侧完整路径，不以日志出现或界面有两个页为唯一通过条件。

#### 2. 建独立夹具和 debug App

```bash
cd "$ROOT"
# 原调试构建命令。会结束本仓库 target/debug 下的进程，有未保存内容时先正常退出，或加 -NoKill。
pwsh -ExecutionPolicy Bypass -File tools/dev-build.ps1 || exit 1
# macOS 实际可执行文件无 .exe；脚本尾行的 .exe 是 Windows 口径。
(cargo test -p bcompare -p xtask && cargo test -p bc-gui --lib -- home::tests app::tests launch_log::tests) > "$D/suite.log" 2>&1 || { rg 'FAILED|^error' "$D/suite.log"; exit 1; }
rg 'test result: ok. [1-9]' "$D/suite.log"
mkdir -p "$APP/Contents/MacOS" "$P/server/depot/maps"
cp /Applications/Matcha.app/Contents/Info.plist "$APP/Contents/Info.plist"
/usr/bin/plutil -replace CFBundleIdentifier -string "dev.matcha.Check${D##*.}" "$APP/Contents/Info.plist"
cp target/debug/matcha "$APP/Contents/MacOS/matcha"
/usr/bin/codesign --force -s - "$APP" || exit 1
export AL="$P/server/depot/maps/README#4.md" AR="$W/README.md"
export BL="$P/server/depot/maps/pl-pcg-world-partition-builder#2.md" BR="$W/pl-pcg-world-partition-builder.md"
printf 'A depot\n' > "$AL"; printf 'A workspace\n' > "$AR"
printf 'B depot\n' > "$BL"; printf 'B workspace\n' > "$BR"
```

实测相关测试分别为 `23 passed`、`4 passed`、`43 passed`，共 70；不等于跑完工作区或跨平台验证。旧测试中 `egui::Id::new` 有既存弃用警告。`$D/Matcha.app` 使用独立 bundle ID，防止把事件送到用户已运行的版本。无安装版时先按项目既有流程取得相应 Info.plist，再用同样方式构建测试 App；不要用普通裸二进制替代 App 测 odoc。

#### 3. 可选深查：单独观测系统如何投递

适用：系统升级、分组突然失效，或要重新证明为什么能用进程身份。正常维护可以直接到步骤 4。原探针是临时 Objective-C 文件，分轮收集描述符，已经删除。以下为等价的**脱敏重建版**：不打印描述符、原始身份字节、账户或书签；`group`、`relay` 仅是同一进程内的局部编号。探针只读以合成夹具发给自己的事件，约 30 秒退出。不要用它打开个人文件。

```bash
cd "$D"
mkdir -p DocProbe.app/Contents/MacOS
cp "$APP/Contents/Info.plist" DocProbe.app/Contents/Info.plist
for k in CFBundleExecutable CFBundleName CFBundleDisplayName; do
  /usr/bin/plutil -replace "$k" -string DocProbe DocProbe.app/Contents/Info.plist
done
/usr/bin/plutil -replace CFBundleIdentifier -string "dev.matcha.DocProbe${D##*.}" DocProbe.app/Contents/Info.plist
/usr/bin/plutil -replace LSUIElement -bool YES DocProbe.app/Contents/Info.plist
cat > probe.m <<'OBJC'
#import <Cocoa/Cocoa.h>
#include <libproc.h>
#include <errno.h>
static long label(NSData *data) {
    static NSMutableDictionary *ids;
    if (!data.length) return -1;
    if (!ids) ids = [NSMutableDictionary dictionary];
    if (!ids[data]) ids[data] = @(ids.count + 1);
    return [ids[data] longValue];
}
@interface Receiver : NSObject <NSApplicationDelegate>
@end
@implementation Receiver
- (void)applicationWillFinishLaunching:(NSNotification *)note {
    [[NSAppleEventManager sharedAppleEventManager] setEventHandler:self
        andSelector:@selector(got:reply:) forEventClass:'aevt' andEventID:'odoc'];
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    [NSApp performSelector:@selector(terminate:) withObject:nil afterDelay:30.0];
}
- (void)got:(NSAppleEventDescriptor *)e reply:(NSAppleEventDescriptor *)reply {
    NSString *dir = NSBundle.mainBundle.bundlePath.stringByDeletingLastPathComponent;
    FILE *f = fopen([[dir stringByAppendingPathComponent:@"brief.log"] fileSystemRepresentation], "a");
    if (!f) return;
    NSData *src = [e attributeDescriptorForKeyword:'tokn'].data;
    NSData *relay = [e attributeDescriptorForKeyword:'acat'].data;
    NSAppleEventDescriptor *items = [e paramDescriptorForKeyword:'----'];
    const char *kind="unknown";
    if (src.length == sizeof(audit_token_t)) {
        audit_token_t handle; [src getBytes:&handle length:sizeof(handle)];
        char buf[PROC_PIDPATHINFO_MAXSIZE] = {0};
        int n = proc_pidpath_audittoken(&handle, buf, sizeof(buf));
        if (n>0) kind = strcmp(buf,"/usr/bin/open")==0 ? "open" : "other";
        else if (errno==ESRCH) kind="exited";
    }
    fprintf(f,"group=%ld relay=%ld sender=%d source=%s tran=%d rtid=%d count=%ld",
            label(src), label(relay), [e attributeDescriptorForKeyword:'spid'].int32Value, kind,
            [e attributeDescriptorForKeyword:'tran'].int32Value,
            [e attributeDescriptorForKeyword:'rtid'].int32Value, (long)items.numberOfItems);
    for (NSInteger i=1; i<=items.numberOfItems; ++i) {
        NSString *name = [items descriptorAtIndex:i].fileURLValue.lastPathComponent;
        fprintf(f," %s",name.UTF8String ?: "<INVALID>");
    }
    fprintf(f,"\n"); fclose(f);
}
@end
int main(void) { @autoreleasepool {
    NSApplication *app=[NSApplication sharedApplication];
    __attribute__((objc_precise_lifetime)) Receiver *receiver=[Receiver new];
    app.delegate=receiver; [app run];
} return 0; }
OBJC
/usr/bin/clang -fobjc-arc -framework Cocoa -o DocProbe.app/Contents/MacOS/DocProbe probe.m || exit 1
/usr/bin/codesign --force -s - DocProbe.app
probe_pair() {
  /usr/bin/open -g -a "$D/DocProbe.app" "$AL" "$AR" & a=$!
  /usr/bin/open -g -a "$D/DocProbe.app" "$BL" "$BR" & b=$!
  printf 'open A=%s B=%s\n' "$a" "$b"; wait "$a"; wait "$b"; sleep 1
}
probe_pair
# 只给临时合成的工作区副本添加测试属性。不要去掉真实文件的属性。
chmod 0555 "$AL" "$BL"; chmod 0755 "$AR" "$BR"
/usr/bin/xattr -w com.apple.quarantine '0082;60000000;MatchaTest;' "$AR" "$BR"
probe_pair
/usr/bin/open -g -a "$D/DocProbe.app" "$AR" "$AL"; sleep 1
rg '^group=' "$D/brief.log"
```

**判断。** 先比较未加属性时的列表，再看改变夹具后的结果。若加属性后仍是双项列表，说明本机这轮**没有**覆盖拆分分支，不许把它记为拆分测试通过；可在探针退出后保留夹具重跑 `probe_pair`，另用真实 P4V 样本验证。冷、热用相同夹具分别测。`sleep` 只供观察日志，不参与生产代码分组。原探针关键摘录（标识已换成局部代号）：

```text
count=1 paths: README#4.md     spid=<OPEN_A>  group=<A>
count=1 paths: builder#2.md    spid=<OPEN_B>  group=<B>
count=1 paths: builder.md      spid=<OPEN_B>  group=<B>
count=1 paths: README.md       spid=<OPEN_A>  group=<A>
source=0 path= pid=<OPEN_A> err=3
source=13 path=/usr/bin/open pid=<OPEN_C> err=2
```

原程序最后一行的 `err=2` 不是失败：先看返回值，只有非正数才读取 errno。长文件名在原探针用 `builder` 缩写。这里只保留字段名 `tokn` 和 `acat`，不保留原始值。观察到 `open` 的两次调用 `spid` 不同、进程代次不同；同一次两条事件 `rtid` 不同。**普通 launch.log 并不含原始身份，不能拿两行相邻时间戳证明它们同组。**

声明对照（非必需）：只给第二个测试 App 换类型声明，绝不修改 Beyond Compare 本体。原测试读到 Beyond Compare 5.0.4.30422 的首个声明是 `*`、`fold/disk/****`、`Editor`，对照仍收到拆分列表。该证据只涉及声明，不涉及对方源码。

```bash
cd "$D"
mkdir -p OtherProbe.app/Contents/MacOS
cp DocProbe.app/Contents/Info.plist OtherProbe.app/Contents/Info.plist
cp DocProbe.app/Contents/MacOS/DocProbe OtherProbe.app/Contents/MacOS/OtherProbe
python3 - <<'PY'
from pathlib import Path
import plistlib,os
p=Path('OtherProbe.app/Contents/Info.plist'); d=plistlib.loads(p.read_bytes())
d.update(CFBundleName='OtherProbe',CFBundleDisplayName='OtherProbe',CFBundleExecutable='OtherProbe',
         CFBundleIdentifier='dev.matcha.OtherProbe'+os.environ['D'].split('.')[-1],
         CFBundleDocumentTypes=[dict(CFBundleTypeExtensions=['*'],CFBundleTypeOSTypes=['fold','disk','****'],CFBundleTypeRole='Editor')])
p.write_bytes(plistlib.dumps(d))
PY
/usr/bin/codesign --force -s - OtherProbe.app
/usr/bin/open -g -a "$D/OtherProbe.app" "$AL" "$AR"; sleep 1
rg '^group=' "$D/brief.log" | tail -2
```

编号只在一次探针进程中有效。二者共用 `brief.log`，比较两轮的项数，不跨进程比较 `group` 数字。

#### 4. 冷、热两轮重放到真正的 Matcha App

```bash
cd "$D"
# 未跑步骤 3 时也要构造拆分条件。
chmod 0555 "$AL" "$BL"; chmod 0755 "$AR" "$BR"
/usr/bin/xattr -w com.apple.quarantine '0082;60000000;MatchaTest;' "$AR" "$BR"
launch_cold() {
  /usr/bin/open -g -a "$APP" --env "HOME=$D/home" --env "XDG_CONFIG_HOME=$D/home/.config" \
    --env "CFFIXED_USER_HOME=$D/home" "$@"
}
launch_cold "$AL" "$AR" & a=$!
launch_cold "$BL" "$BR" & b=$!
wait "$a"; wait "$b"; sleep 3
rg 'start |odoc ' "$L" | tail -7
/usr/bin/open -g -a "$APP" "$AL" "$AR" & a=$!
/usr/bin/open -g -a "$APP" "$BL" "$BR" & b=$!
wait "$a"; wait "$b"; sleep 1
rg 'odoc ' "$L" | tail -6
```

重放时可能出现 `Application <TEST_APP> was already running and so the additional environment variables could not be set.` 两个并发启动只有首个实例能设置环境；本次两条传入相同环境，后续事件都落在同一个测试 PID，实际见 `$L`。若 `$L` 缺失或没有新行，先查测试包标识、进程路径、日志设置，不要默认真实安装版就是测试版。

**窗口判据：** `README#4.md <--> README.md - Text Compare - Matcha` 与 `pl-pcg-world-partition-builder#2.md <--> pl-pcg-world-partition-builder.md - Text Compare - Matcha`。热启动顺序可能反过来，标签页可被激活而非新增。用地址栏完整路径验，不只看标题。实施时在独立 App 直接重放截图所涉真实两对路径，冷、热均看到了正确配对和同窗标签。没有编辑或保存。

#### 5. 同名压力：把路径对当集合断言，不许只数窗口

保证步骤 4 的独立测试 App 仍在，未改日志位置，合成根下无同名旧文件。以下使用 16 个目录、相同叶名，每轮并发 16 次，重复两轮。对新增日志单独计数；若日志发生轮转则先换独立目录重试。

```bash
python3 - <<'PY'
from pathlib import Path
from collections import Counter
from subprocess import Popen,run
import os,json,time
p,w,app,log=map(lambda k:Path(os.environ[k]),['P','W','APP','L'])
pairs=[]
for i in range(16):
    a=p/'server/depot'/f'maps{i}'/'README#4.md'
    b=w/f'section {i}'/'README.md'
    for f,side in [(a,'depot'),(b,'workspace')]:
        f.parent.mkdir(parents=True,exist_ok=True)
        with f.open('x') as out: out.write(f'{i} {side}\n')
    a.chmod(0o555); b.chmod(0o755)
    run(['/usr/bin/xattr','-w','com.apple.quarantine','0082;60000000;MatchaTest;',str(b)],check=True)
    pairs.append((str(a),str(b)))
start=log.stat().st_size
for _ in range(2):
    jobs=[Popen(['/usr/bin/open','-g','-a',str(app),a,b]) for a,b in pairs]
    assert all(job.wait()==0 for job in jobs)
time.sleep(3)
with log.open('rb') as f: f.seek(start); lines=f.read().decode().splitlines()
raw=[s for s in lines if ' odoc [' in s]
found=[tuple(json.loads(s.split(' odoc p4v diff ',1)[1])) for s in lines if ' odoc p4v diff ' in s]
expected=Counter(pairs*2); actual=Counter(found)
print('raw',len(raw),'pairs',len(found),'extra',sum((actual-expected).values()),'missing',sum((expected-actual).values()))
assert len(raw)==64 and expected==actual, 'inspect split delivery, rotation, or wrong pair'
PY
```

**实测结果：** `odoc:64, pairs:32, perPair:[2,…,2], mismatches:0`。重编后独立再测一轮相同结果。两轮同名基数相同不代表只开了一个文件，也不能用“无错配但漏了 10 对”作为通过。此脚本只给自己创建的简单路径用：日志中的路径是 Rust `Debug` 文本，并非对任意文件名都合法的 JSON。

#### 6. 有需要时用独立 P4V 客户端做端到端验证

**最小验收**用步骤 1 的真实 Pending 即可。要在不改个人偏好的前提下复测菜单和占位符，用如下受控回环库。要求 `p4`、`p4d`、P4V 已安装；端口不得占用；所有写入限定为新建的临时测试库。若地址或 Server root 不符立即停止，禁止对日常服务器运行以下命令。示例的测试身份仅在本次进程内生成。保持步骤 4 的独立 App 运行，确保不会载入日常偏好。

```bash
cd "$D"
export LAB_PORT=127.0.0.1:49785 LAB_USER="lab_$$" LAB_CLIENT=temp_matcha_test
mkdir -p p4root 'test ws' tmp p4home/Library/Preferences/com.perforce.p4v
lab() {
  env -i PATH='/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin' \
    HOME="$D/p4home" TMPDIR="$D/tmp/" CFFIXED_USER_HOME="$D/p4home" \
    XDG_CONFIG_HOME="$D/p4home/.config" USER="$USER" LOGNAME="$USER" LANG=en_US.UTF-8 \
    P4PORT="$LAB_PORT" P4USER="$LAB_USER" P4CLIENT="$LAB_CLIENT" P4ENVIRO="$D/p4home/.p4enviro" "$@"
}
lab p4d -r "$D/p4root" -p "$LAB_PORT" -L "$D/p4root/server.log" -J "$D/p4root/journal" -d > "$D/p4d.out" 2>&1 || exit 1
sleep 1
lab p4 info | grep -Fxq "Server root: $D/p4root" || exit 1
printf 'Client: %s\nRoot: %s/test ws\nView:\n\t//depot/... //%s/...\n' "$LAB_CLIENT" "$D" "$LAB_CLIENT" | lab p4 client -i || exit 1
printf 'depot A\n' > 'test ws/One.md'; printf 'depot B\n' > 'test ws/Two 中文.md'
lab p4 add "$D/test ws/"*.md && lab p4 submit -d 'Isolated P4V app test' && lab p4 edit "$D/test ws/"*.md || exit 1
printf 'local A\n' > 'test ws/One.md'; printf 'local B\n' > 'test ws/Two 中文.md'
chmod 0755 'test ws/'*.md
/usr/bin/xattr -w com.apple.quarantine '0082;60000000;MatchaTest;' 'test ws/'*.md
cat > "$D/p4home/Library/Preferences/com.perforce.p4v/ApplicationSettings.xml" <<XML
<?xml version="1.0" encoding="UTF-8"?>
<!--perforce-xml-version=1.0-->
<PropertyList IsManaged="TRUE" varName="ApplicationSettings">
 <Associations varName="DiffAssociations">
  <RunExternal>true</RunExternal>
  <Association varName="Default Association">
   <Application>$D/Matcha</Application>
   <Arguments>%1 %2</Arguments>
  </Association>
 </Associations>
</PropertyList>
XML
lab /Applications/p4v.app/Contents/MacOS/p4v -p "$LAB_PORT" -u "$LAB_USER" -c "$LAB_CLIENT" -log > "$D/isolated-p4v.log" 2>&1 </dev/null &
```

确认窗口标题为临时工作区和回环端口，再在 **Workspace** 选 `Two 中文.md` → Diff → `1st Path: Latest revision (#1)`，`2nd Path: Workspace version on local disk` → Diff。两侧都是测试工作区的同一个文件。若打开的是日常工作区，**停止，不改其偏好**。当时有两条单文件事件，最终 `odoc p4v diff ["<P4V_TMP>/Two_中文#head.md", "<TEST_ROOT>/test ws/Two 中文.md"]`，真实窗口标题 `Two_中文#head.md <--> Two 中文.md - Text Compare - Matcha`。该轮证实菜单、App 入口、空格和中文；**该轮不是 32 次真实 P4V 批量点击**。并发覆盖来自步骤 4、5 和用户反馈后的常规日志。

#### 7. 走过的失败分支、产物与清理

- `lab /Applications/p4vc -p "$LAB_PORT" -u "$LAB_USER" -c "$LAB_CLIENT" diffhave "$D/test ws/One.md" "$D/test ws/Two 中文.md"`：隔离实验里进程一直等待，日志空，未看到对应服务器 diff；只终止实验进程，改走 GUI。`p4v -h` 弹的是帮助框，不是对比错误。界面变化后旧控件编号也曾失效，重新取控件树选文件行，再点 Diff。不要复用录制的编号。
- 首次改动编译出现 `error[E0308]: '?' operator has incompatible types`，改用 `as_deref().and_then(file_path)`；坏项测试初次得到 `left: 2` / `right: 3`，因为按下标插入替换了已有项，改成先造三项再替换中项。见 `apps/bcompare/src/mac_open.rs:142–150,227–241`。这些不是现场故障根因。
- 一度看到 `Cannot open: Open both files together. For P4V Diff, use:`，当时是中间版本拒绝了拆分输入；最终版本已移除这条配置要求。不重做已被用户否决的配置变更。中途的 `64` 进程 `/qc` 只验证参数和写日志，不算 Apple Event 测试。未执行真实 Merge、修改用户设置、向远端发布或替换其他应用。
- **现场长期文件**：步骤 1 的 `$LIVE_LOG` 和 `$PREFS`，只读、不要清空。**重建临时产物**：步骤 2 的 `$D/suite.log`、`$D/Matcha.app` 与 `target/debug/matcha`；步骤 3 的 `$D/probe.m`、`$D/{DocProbe,OtherProbe}.app`、`$D/brief.log`；步骤 4–5 的 `$D/home/Library/Logs/Matcha/launch.log`、`$P` 和 `$W`；步骤 6 的 `$D/p4root/{server.log,journal}`、`$D/p4d.out`、`$D/isolated-p4v.log`、`$D/p4home/Library/Preferences/com.perforce.p4v/ApplicationSettings.xml`、`$D/test ws/`。P4V 另建的导出文件在 `/private/tmp/<P4V_OWNER>(p4v)/<TEST_CONNECTION>/…/<本次临时目录名>/…`，只按日志定位本次子目录，绝不删除共享临时根。
- **历史临时文件已清理**：早期参数实验在 `/private/tmp/matcha-p4v-check.<RUN_ID>/` 下用 `sandbox`、`capture`、`args.<PID>`、`diffhave*.log`、`recheck*.log`；原系统探针在 `/private/tmp/MatchaEventCheck.<RUN_ID>/` 下分轮用 `events.log`、`brief.log`、`detail.log`、`extra.log`，标题核对用 `title.png`、`titles.png`。原探针的完整描述符不能对外分享。重建版用一个脱敏日志替代，`lab` 替代 `sandbox`。

先在 GUI 正常退出测试 P4V 和测试 Matcha，等临时探针退出。若跑过步骤 6，在原 shell 执行：

```bash
cd "$D"
lab p4 info | grep -Fxq "Server root: $D/p4root" && lab p4 admin stop
```

确认测试服务器已退出，记录断言结果，再只清理本次目录。未运行步骤 6 时直接跳过停服。以下命令避免空变量、共享目录和通配删除：

```bash
cd "$ROOT"
python3 - <<'PY'
from pathlib import Path
import os, re, shutil
root=Path(os.environ['D']); tmp=Path(os.environ['P'])
assert str(root.parent)=='/private/tmp' and re.fullmatch(r'MatchaEventCheck\.[A-Za-z0-9]{8}',root.name)
assert str(tmp)==str(root)+'(p4v)' and not tmp.is_symlink() and not root.is_symlink()
assert (root/'Matcha.app/Contents/Info.plist').is_file() and (tmp/'server/depot/maps/README#4.md').is_file()
shutil.rmtree(tmp); shutil.rmtree(root)
PY
```

## 关键概念与细节

**日志能证明的最后一步。** `start` 证明进程参数；`odoc […]` 是一次交付而不是一次用户操作；`odoc p4v diff […]` 是还原后的有序输入；只有窗口里的地址栏、内容和用户验收能证明所见结果。详细路径、故障分流和边界见[系统地图](../maps/macos-open-documents.md)。

**复用记录。** [12 月 11 日卡](2026-12-11-macos-p4v-open-documents-pairing.md)的“同时记录调用方命令和被调用方 argv/odoc”仍然有效。它当时关于目录、时间、左右顺序的归纳不再适用。建议按现有约定保留原卡为历史，在地图维护当前不变量和验证方法，不将临时经验写入个人记忆或全局规则。

## 后续

- 2026-12-25：基于 `0a51bc1` 整理。用户确认“确实现在可以了”。在不重新启动应用的情况下核对安装主程序和本地 release 主程序一致，常规日志出现 `start` 1 条、单文件 `odoc` 4 条、正确的 `odoc p4v diff` 2 条。该证据更新了“实施完成时安装目录仍是上一版”的旧状态。重建脚本已做 Bash 语法检查、Python 编译检查、Objective-C `-fsyntax-only` 检查，未把整套重建脚本当作已再次跑过。
