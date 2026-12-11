---
date: 2026-12-11
project: Matcha（/Users/sun/Documents/GitHub/Matcha，Rust workspace，主程序 apps/bcompare → 可执行文件 matcha；macOS 打包为 /Applications/Matcha.app）
system: bc-gui 字体加载——crates/bc-gui/src/chrome/fonts.rs（FontPlan / load / editor_fit / editor_cjk_tweak）、crates/bc-gui/src/chrome/font_catalog.rs（已安装等宽字体扫描）、crates/bc-session/src/prefs.rs（EditorFont::DEFAULT_FAMILY）
type: 排障
map: docs/maps/gui-fonts.md
---
# macOS 上字体丑、中文显示成方框：改用系统字体（SF Pro / Menlo / 苹方），让编辑器字形放进行内

## 摘要

**做了什么**

我原本要的（原话，附一张 Matcha 文本比较窗口截图）：

> mac 上 字体丑 + 有些中文字不显示 [Image #1] 排查修复优化

截图里能看到的现象（这次排查的起点）：

- 中文全部显示成方框 `□`（如第 12 行 `□□□□ \`FlowGraphExporter/1.2\`□□□…`）。
- 编辑器里英文字母的下伸部被切掉：`FlowGraph` 看起来像 `FlowGraoh`，`gameplay` 像 `aameplav`，`programmatically` 像 `proarammaticallv`。
- 界面（菜单、工具栏、信息栏）用的是一种细而圆的字体，不是 macOS 原生字体（事后确认是 egui 内置的 Ubuntu-Light）。

第二轮原话：

> 需要发布、覆盖

最后交付的：

1. 提交 `c35f195 fix(gui): use macOS system fonts (SF Pro / Menlo / PingFang SC)`，在 `master` 上，**只在本地，没有推送**。
2. 本地发布：`cargo xtask dist` 组装 `target/dist/matcha-0.1.4-macos-aarch64/`，用 `rsync` 覆盖到 `/Applications/Matcha.app`，`diff -qr` 比对一致，版本 `0.1.4`。没有打 tag，没有创建 GitHub Release。

改动的文件（逐个）：

| 文件 | 改了什么 | 为什么 |
|---|---|---|
| `crates/bc-gui/src/chrome/fonts.rs` | ① `FontPlan` 新增字段 `ui_index` / `ui_bold_index` / `ui_variable` / `cjk_index`（:23–:45）；② 新增 `FontPlan::macos()`（:69）、`FontPlan::platform()`（:90）、`macos_cjk()`（:142）；③ `resolve` 改用 `FontPlan::platform()`，雅黑 UI 的 TTC 成员号从“加载后改 `FontData.index`”挪到“计划里填 `ui_index = 1`”（:201–:218），`definitions()` 随之简化（:221），`set_editor_family` 的回退也改用 `platform()`（:229）；④ `load()` 给 SF Pro 设可变轴坐标 `opsz 17` + `wght 400/600`（:307–:315）；⑤ 新增 `editor_fit` / `fit_offset`（:445、:457），在 `load()` 里把常规体、粗体一起上移（:321–:334），编辑器 CJK 回退同量上移（:345–:348）；⑥ `editor_cjk_tweak` 的缩放从“只按行高”改成“行高缩放与墨迹下限取大”（:521–:529，常量 `CJK_INK_PER_CAP = 1.2` 在 :469）；⑦ 抽出 `unscaled_metrics` / `font_ref` / `cap_height` / `ink_bounds` / `ideograph_ink` 小工具（:471–:506）；⑧ `perf` 诊断行去掉写死的 `editor=Consolas size_pt=10`（:244–:255）；⑨ 新测试 `editor_fit_lifts_tall_faces_only`（:626）、`macos_plan_uses_installed_system_faces`（:646，仅 macOS 编译） | 根因：字体路径只按 Windows 写，mac 上全部找不到，退回 egui 内置字体（见“怎么解决的”） |
| `crates/bc-gui/src/chrome/font_catalog.rs` | ① 新增 `pub fn face_index(path, family, weight)`（:90），按名称和字重找 TTC 成员号；② `font_dirs()` 分平台：macOS 扫 `/System/Library/Fonts`、`/System/Library/Fonts/Supplemental`、`/Library/Fonts`、`~/Library/Fonts`（:101），其他平台保持 `%WINDIR%\Fonts` + `%LOCALAPPDATA%\Microsoft\Windows\Fonts`（:118）；③ `families()` 不列出 `.` 开头的隐藏字体族（:160）；④ `family_name()` 除 Windows 平台（platform 3）外，也读 Unicode 平台（0）和 Mac Roman 英文（platform 1, encoding 0, language 0）记录（:261–:317）；⑤ 新测试 `name_table_reads_mac_roman_only_records`、`macos_catalog_lists_menlo_and_hides_dot_families` | Options › Editor font 的字体列表在 mac 上原来为空；Menlo 的 `name` 表只有 Mac 平台记录，原代码认不出 |
| `crates/bc-session/src/prefs.rs` | `EditorFont::DEFAULT_FAMILY` 按平台：非 macOS `"Consolas"`，macOS `"Menlo"`（:64–:68）；注释同步 | mac 上没有 Consolas；默认字体名要是本机真有的，`with_editor_family` 才会走“默认字体跳过扫描”的快路径 |
| `docs/features/gui-shell.md` | “字体全部取系统已安装的”一段改为分 Windows / macOS 说明 | 文档纪律：行为变化同步 feature 文档 |
| `docs/features/text-compare.md` | 编辑器字体一节：mac 扫描目录、平台默认字体、Monaco/Courier 不在列表；新增“编辑器行内放下下伸部”；“中文与编辑器字体对齐”补苹方与 1.2 倍下限 | 同上 |
| `crates/bc-gui/README.md` | 字体一行补 macOS 方案 | crate 内部说明 |
| `CHANGELOGS.md` | 2026-12-11 新增一条 | 文档纪律 |

和我原本要的不一致的地方：

- 无功能上的偏离。“优化”这一项我理解为：界面换成原生字体、中文字号与英文协调、Options 字体列表在 mac 上可用。**没有**做 Linux 字体支持；Monaco / Courier 不在字体列表里（见下文）。

**三条结论**

1. **mac 上原来根本没加载任何系统字体。** `fonts.rs` 只认 `C:\Windows\Fonts\segoeui.ttf / consola.ttf / msyh.ttc`，mac 上 5 个文件全部读失败，于是用 egui 内置的 Ubuntu-Light（界面）+ Hack（编辑器），二者都没有中文字形 → 方框。现在 `FontPlan::platform()` 在 mac 上返回 `FontPlan::macos()`：SF Pro / Menlo / 苹方 SC。**Linux 等其他平台仍然走 Windows 路径名，依旧是内置字体、中文依旧是方框。**
2. **“下伸部被切”不是字体本身的问题，而是编辑器行几何按 Consolas 定死。** 文本比较把每行文字画在行顶 +2 px（`text/render.rs:396`、`:420`），行高 = 字号 + 1.667（10 pt 时 15 px，`text/view.rs:2390`）。Menlo / Hack 的 ascent 是 0.928 em，基线落在 2 + 12.4 = 14.4 px，`g` 再往下 2.9 px → 17.2 px，超出 15 px 行高，被下一行的背景盖掉。修法是用 egui 的 `FontTweak` 把编辑器字形整体上移（只影响绘制，不影响排版），刚好让最低的下伸部离行底 0.5 px。
3. **两处“Windows 上不会生效”只是按度量估算，没有在 Windows 上跑过。** `editor_fit` 和 CJK 的 1.2 倍下限对任何字体都生效；我按 Consolas（ascent 0.743）和雅黑的度量估算它们在 Windows 上不触发，但这台机器上没有 Consolas / 雅黑，没法实测。另外 Windows 路径的代码结构也动了（雅黑 UI 的 TTC 成员号挪到 `FontPlan.ui_index`），同样没在 Windows 上跑过。

**需要我拍板的事**

1. **要不要推送 `c35f195`。** 选项：现在推 / 先在 Windows 上验证再推。我推荐先在 Windows 上跑一遍文本比较截图（或 `--snapshot=text-basic`）再推，理由是第 3 条结论。不决定：远端和 Windows 用户都还拿不到修复，但不阻塞 mac 本机使用（已装到 `/Applications`）。
2. **Monaco / Courier 要不要出现在 Options › Editor font 列表里。** 选项：A 不做（现状）；B 加一张“已知等宽字体名单”（Monaco、Courier）兜底；C 读 `hmtx` 按字宽判断等宽，但必须先排除 CJK 字体（苹方、雅黑的大部分字形等宽，会被误认）。我推荐 A，若常有人要 Monaco 再做 B。不决定：不卡任何事。
3. **Linux 要不要支持。** 选项：不做（现状）/ 按 fontconfig 常见路径（`/usr/share/fonts/...` Noto Sans CJK、DejaVu Sans Mono）加一个 `FontPlan::linux()`。我推荐等有 Linux 用户再说。不决定：Linux 上中文仍是方框。
4. **mac 编辑器默认字体用 Menlo 还是 SF Mono。** 我选了 Menlo（理由见下一栏）。如果你更想要 Xcode / Terminal 现在默认的 SF Mono 外观，需要拍板，并且要处理 SF Mono 是隐藏的可变字体（`.SF NS Mono`，默认字重 295）。

**你替我做了、但我没要求的决定**

1. **mac 界面字体用 SF Pro（`/System/Library/Fonts/SFNS.ttf`），并设 `opsz = 17`。** 理由：SF Pro 是 macOS 系统界面字体；它是可变字体，默认光学尺寸 `opsz = 28`（显示用切面，字距紧），界面文字约 13 pt，取最小值 17（文本切面，字距松）更像系统。放弃的备选：Helvetica Neue（`HelveticaNeue.ttc`，静态字体、无须设轴）。改回去的代价：改 `FontPlan::macos()` 里 `ui` / `ui_bold` 两个路径并把 `ui_variable` 设为 false。
2. **界面粗体用 `wght = 600`（Semibold），不是 Windows 的 700。** 理由：macOS 标题习惯用 Semibold。代价：改 `load()` 里那个常量（`fonts.rs:308`）。
3. **mac 编辑器默认字体用 Menlo（`Menlo.ttc` 成员 0 常规、成员 1 粗体）。** 理由：所有 macOS 都自带、静态字体、有真粗体，Xcode 曾长期默认。放弃的备选：SF Mono（`SFNSMono.ttf`，族名 `.SF NS Mono` 是隐藏名，可变字体，默认字重 294.67 = Light，要额外设 `wght`）。代价：改 `FontPlan::macos()` 的 editor 两行和 `DEFAULT_FAMILY`。
4. **中文用苹方**简体（PingFang SC Regular），**找不到时依次用冬青黑体简体中文（`Hiragino Sans GB.ttc` 成员 0，W3）、黑体-简（`STHeiti Light.ttc` 成员 1）。** 理由：苹方是 macOS 中文界面字体。放弃的备选：繁体 / 港澳字形（TC/HK/MO）。代价：改 `macos_cjk()` 里的族名。
5. **`DEFAULT_FAMILY` 改为按平台取值（bc-session，跨 crate 改动）。** 理由见上表。影响：若一份 `settings.txt` 在 Windows 和 mac 之间共用（例如同步盘），保存过的族名会互相“不存在”，此时回退到本平台默认字体，显示正常，但 Options 下拉框会显示那个不存在的名字。本机 `~/.config/Matcha/settings.txt` 不存在（2026-12-11 核实），所以现在没有这个问题。
6. **下伸部问题用 `FontTweak` 上移字形解决，而不是改行高或改 `+2 px` 内边距。** 理由：行高和 +2 是按 Consolas 与参考工具对齐的，改它们会动 Windows 的像素对齐、滚动和换行高度表；字形平移只影响绘制。放弃的备选：① 行高按字体实际高度算（`row_height` 有多处调用，影响对齐 / Word Wrap / 缩略图）；② 只对 mac 关掉 +2。代价：`editor_fit` 在 `load()` 里一段，删掉即可恢复。
7. **上移量取“刚好放下 + 0.5 px 余量”，而不是把字形在行内居中。** 理由：只在超出时移、移最少，Consolas 这类本来放得下的字体完全不动；而 `Monospace` 字体族也被表格、十六进制、合并视图使用，移得越少，对它们的影响越小。放弃的备选：墨迹居中（Menlo 要移 3.4 px）。常量 `EDITOR_FIT_MARGIN = 0.5`（`fonts.rs:435`）。
8. **编辑器 CJK 缩放加“墨迹至少 1.2 倍大写字母高度”的下限。** 第一次截图里，苹方按行高缩到 0.83 倍，汉字比 Menlo 大写字母还矮，我判断“偏小”后自行加的。1.2 这个系数是经验值，没有参考依据，只看了一张截图。代价：把 `CJK_INK_PER_CAP` 设为 0 即可恢复纯行高缩放。
9. **字体目录扫描的取舍**：加入 `Supplemental` 子目录（Courier New、Andale Mono、PT Mono 在里面）；`.` 开头的族名隐藏；读 Mac Roman 名称记录。**Monaco / Courier 认不出（没修）**：它们的 PANOSE 不是“等宽”，`post.isFixedPitch` 也是 0。
10. **`cargo fmt` 顺带格式化的 15 个无关文件全部还原**，`prefs.rs` 里 `FolderColors` 那段被 fmt 改的格式也还原。理由：一次提交只放一件事；这些文件原本就没格式化，不是这次的任务。
11. **改了 `perf` 诊断行的文字**：`matcha.font message=… size_px=… path=… editor=Consolas size_pt=10` → 去掉末尾写死的 `editor=Consolas size_pt=10`（它在用户选了别的字体时本来就是错的）；无系统字体时的提示改为 `matcha.font: no system message font; using the platform plan`。已 grep：只有 `docs/worker-reports/evidence/` 下的历史日志含旧格式，没有脚本解析它。
12. **内部字体键名没改名**：`EDITOR_FONT = "matcha-consolas"`、`CJK_FONT = "matcha-microsoft-yahei"`（`fonts.rs:12–:14`）在 mac 上分别装的是 Menlo 和苹方。只是名字，不影响行为；改名会动到测试断言，就没改。排障时别被名字误导。

**尚未验证的假设**

1. **Windows 行为不变。** 假设：Consolas 的 `ascent + 最深下伸部 ≤ 0.975 em`，所以 `editor_fit` 返回 `None`；雅黑的 `ink_scale` 小于原来的 `line_scale ≈ 0.886`，所以 CJK 缩放不变；`ui_index` 挪位后雅黑 UI 仍取 TTC 成员 1。不成立会坏在：Windows 上编辑器文字上移零点几像素、中文变大、或界面字体变成 Microsoft YaHei（非 UI 版）。怎么验证：在 Windows 上 `cargo test -p bc-gui --lib chrome::font`，再跑 `target\debug\matcha.exe --snapshot=text-basic --snapshot-out=target\visual\after.png`，与 `c35f195` 之前的提交跑出的图逐像素对比（同一命令，先 `git checkout c35f195~1`）。
2. **表格、十六进制、合并视图在 mac 上不被上移弄坏。** `Monospace` 族（含上移量）也被 `table/grid.rs:528`、`table/details.rs`、`hex/render.rs:270`（12 px）、`merge/view.rs`（文字起点 +1 px，`merge/view.rs:1740`）使用。我只截了文本比较。十六进制按 `LEFT_TOP` 画、行高 = 字形高 + 2：估算 12 px 时大写字母顶离行顶约 0.7 px，带重音的大写字母可能顶出行。怎么验证：`--snapshot=hex-basic`、`--snapshot=table-basic`、`--snapshot=merge-basic` 各拍一张看（命令见“逐步复现”第 11 步，换 scene 名）。
3. **1.2 倍下限放大后的中文不会顶出行。** 估算：10 pt 时汉字墨迹顶在行顶下约 1.3 px、底在约 13 px。只在 10 pt 截图里看过；大字号（36 pt）没看。怎么验证：Options 把字号改成 36 再看中文行。
4. **Retina 实机效果。** 快照模式（`--snapshot`）固定 `pixels_per_point`，截图是 2768×1922；没有在正常启动的窗口里比较过 SF Pro `opsz 17` 与系统原生文字的观感。怎么验证：打开 `/Applications/Matcha.app`，与 Finder 的菜单文字并排看。
5. **苹方路径在其他 macOS 版本上可找到。** 本机是 macOS 27.0.1，路径 `/System/Library/AssetsV2/com_apple_MobileAsset_Font8/86ba2c…asset/AssetData/PingFang.ttc`；代码按 `com_apple_MobileAsset_Font*` 的任意代号查找。旧系统若用别的目录（例如 `/System/Library/Assets/`，无 `V2`），会回退到冬青黑体，仍有中文，只是字形不同。怎么验证：在别的 Mac 上 `find /System/Library -name 'PingFang*.ttc' 2>/dev/null`。
6. ~~**冷启动变慢多少。**~~ **已验证（2026-12-11，debug 版）**：苹方 TTC 整个读入内存（`std::fs::read`），`macos_cjk()` 还会列 AssetsV2 目录、读 TTC 表头，这些都在后台线程 `matcha-fonts` 里做。实测 `cd /tmp && MATCHA_PERF=1 /Users/sun/Documents/GitHub/Matcha/target/debug/matcha > /tmp/perf.log 2>&1`（6 秒后 kill）：`[table-perf] t=     49.6ms fonts:load-files took 38.4ms`、`[table-perf] t=    732.0ms fonts:resolved took 0.0ms`。UI 线程 732 ms 时才来取结果，后台早已完成，不阻塞启动。release 版没测（应更快）。注意 macOS 没有 `timeout` 命令（`timeout not found`），要用后台进程 + `kill`。

**下一步**

1. （等你拍板）推送 `c35f195`，或先在 Windows 上验证假设 1。
2. （可直接做）拍 `hex-basic` / `table-basic` / `merge-basic` 三张快照，验证假设 2。
3. ~~（可直接做）`MATCHA_PERF=1` 测一次冷启动，验证假设 6。~~ 已做，见假设 6。
4. （等你拍板）Monaco / Courier、Linux、SF Mono 三件事。

## 怎么解决的

### 问题

- 要解决：mac 上界面字体“丑”、中文显示成方框、（截图里能看出的）编辑器英文下伸部被切。
- 难点：三个症状看起来是三件事，实际是同一个根因（没加载系统字体）叠加一个独立的几何问题（行高按 Consolas 定）。而且 mac 上苹方不在常规字体目录，而是放在系统 MobileAsset 目录、路径里带哈希；TTC 里 24 个成员，要按名称挑。
- 开始时的状态：`HEAD = d7ea2d3`，工作区干净；字体代码在 `crates/bc-gui/src/chrome/fonts.rs`，只有 Windows 逻辑（注释第一行就写着 “lets the UI use the same Segoe UI/Consolas metrics as a stock Windows install”）。

### 解决过程

1. **先找字体代码，看它在 mac 上会读什么文件。** grep `consolas|yahei|FontDefinitions|font_data|PingFang|Menlo`，命中集中在 `chrome/fonts.rs` 和 `chrome/font_catalog.rs`。读 `fonts.rs` 看到 `FontPlan::from_dir(windows_font_dir())`，`windows_font_dir()` 在没有 `WINDIR` 时退回 `C:\Windows\Fonts`；`system_message_font()` 在非 Windows 上直接 `None`。**判断**：mac 上 5 个字体文件全部 `fs::read` 失败 → `FontDefinitions::default()`，即 egui 内置 Ubuntu-Light + Hack + emoji，没有任何 CJK 字形 → 方框。这一步就解释了“丑”和“中文不显示”。
2. **看截图里 `Graoh`：为什么下伸部被切？** 先找行高：`text/view.rs:2390` `row_height = font_size + (15 − EDITOR_SIZE)`，`theme.rs:195–:196` `EDITOR_SIZE = 40/3`、`EDITOR_LINE_HEIGHT = 15`。我先按“字形 ascent+descent 与行高比较”估算：Menlo / Hack 是 1.164 em = 15.5 px，只超出 0.5 px，**解释不了截图里那么明显的切口**。于是去 epaint 源码看字形怎么定位：`epaint-0.37.0/src/text/text_layout.rs:1100` 基线 = `font_face_ascent + …`，`font_face.rs:624` 行盒 = `ascent − descent + line_gap`，`font_face.rs:607` `FontTweak` 的 `y_offset` 只作用于绘制。再回到 `text/render.rs` 看 galley 放在哪：`:396` **`origin: rect.min + vec2(text_x, 2.0)`**——文字从行顶下 2 px 开始画。这才对上：2 + 0.928×13.33 = 14.4 px 是基线，`g` 再下 0.215×13.33 = 2.9 px → 17.2 px，超出 15 px 行高 2.2 px，被下一行背景盖掉。**弯路**：一开始只比较行盒高度，漏了 +2 px 内边距，差点得出“只超 0.5 px、不明显”的错误结论；是截图里切口的大小和这个估算对不上，才逼我去看绘制起点。
3. **在 mac 上找字体文件。** `sw_vers` = macOS 27.0.1；`ls /System/Library/Fonts/` 有 `SFNS.ttf`、`SFNSMono.ttf`、`Menlo.ttc`、`Hiragino Sans GB.ttc`、`STHeiti Light.ttc`，**没有苹方**；`find /System/Library/AssetsV2 -iname "PingFang*"` 找到 `…/com_apple_MobileAsset_Font8/86ba2c91…asset/AssetData/PingFang.ttc`。**判断**：苹方路径带资产代号和哈希，不能写死，要按目录查找。
4. **量字体度量（决定后面所有参数的依据）。** 想用 Python fontTools，`ModuleNotFoundError: No module named 'fontTools'`；改用 crate 里已有依赖 skrifa 写一个临时测试（`mod probe_tmp`），打印每个 TTC 成员的族名、子族名、ascent/descent/gap、cap height、可变轴、`中`/`g`/`H` 的字形边界。关键输出：Menlo `asc=0.928 desc=0.236 cap=0.729 g=(-0.215, 0.560)`；SFNSMono 族名 `.SF NS Mono`、`Light`、`wght:294.67..294.67..900`；SFNS `opsz:17..28..96`、`wght:1..400..1000`；苹方 `[3] ["PingFang SC"] ["Regular"] asc=1.060 desc=0.340 中=(-0.107, 0.821)`；冬青黑体 `[0] ["Hiragino Sans GB"] ["W3"]`；黑体 `[1] ["Heiti SC"]`。**判断**：编辑器用 Menlo（静态、有真粗体、族名正常）；苹方 SC Regular 是成员 3，但用名称匹配而不写死 3；SF Pro 要设 `opsz`。
5. **写方案**（见“核心思路”），第一次编译错误：`error[E0599]: no method named 'head' found for struct 'FontRef<'a>'` —— skrifa 0.44 的 `FontRef` 没有 `head()`，改用 `metrics(...).units_per_em`。
6. **新写的 mac 测试 panic**：`Dropped TexturesDelta with 1 unapplied deltas`（`epaint-0.37.0/src/textures.rs:337`）。原因：测试里 `ctx.run_ui(...)` 的输出被直接丢弃，而它带着字体图集的纹理增量，epaint 在 debug 断言里要求先处理。改为 `let mut output = ctx.run_ui(...); output.textures_delta.clear();`。
7. **看实际效果**：快照模式 `--snapshot=text-basic` 读的是相对路径 `tools/visual/corpus/text-basic-left.txt`。为了不改仓库语料，在临时目录建同样的相对路径、写入中英混排文本（包含 `gjpqy`、`Éé`、`中文汉字`、中文标点），从临时目录启动 debug 版。第一张图：中文正常、下伸部完整，**但编辑器中文偏小**（苹方按行高缩到 0.83 倍，汉字只比 Menlo 大写字母高一点点）。**判断**：原算法“CJK 行盒 = 编辑器行盒”在雅黑（1.32 em）上合理，在苹方（1.4 em，行盒里留白多）上会缩过头；该按墨迹比较，而不是按行盒比较。加“汉字墨迹 ≥ 1.2 × 编辑器大写字母高度”的下限后，缩放变 0.9427，第二张图比例协调。
8. **补字体列表测试时发现 Menlo 不在扫描结果里。** 临时测试打印 `read_faces("/System/Library/Fonts/Menlo.ttc")` → `Ok([])`。**判断**：读到了文件但每个成员都没取到族名 → `family_name()` 只接受 platform 3（Windows）记录，而苹果的老字体只有 platform 1 / 0 记录。加上这两种平台后扫描结果为 `["Andale Mono", "Courier New", "GB18030 Bitmap", "Menlo", "PT Mono"]`。再看 Monaco / Courier：`Face { family: "Monaco", weight: 400, mono: false }` —— 族名已能读，但 PANOSE 和 `post.isFixedPitch` 都没标等宽。考虑过按 `hmtx` 字宽判断，但中文字体大部分字形同宽会被误判为等宽，放弃。
9. **格式化与提交**：`cargo fmt -p bc-gui -p bc-session` 顺带改了 15 个无关文件 + `prefs.rs` 的 `FolderColors` 段，全部还原，只留这次的改动。`pwsh tools/dev-build.ps1` 编译通过，`cargo test -p bc-session -p bc-gui` 全过（bc-gui 537 passed / 4 ignored），提交 `c35f195`。
10. **发布**（第二轮）：按 `.agents/skills/matcha-publish/SKILL.md` 的 macOS 本地流程，`cargo xtask dist` + `rsync` 覆盖 + `diff -qr` 一致；`pgrep` 确认 Matcha 没在运行。

### 核心思路

1. **把“症状”换算成“读了哪个文件”。** 字体问题先回答“程序实际加载了哪几个字体文件”。只要看到计划里的路径全是 Windows 的，丑、方框都解释通了，不用在渲染参数（gamma、hinting）上浪费时间。
2. **几何问题按真实坐标逐像素算一遍，而不是比较“行盒高度”。** 下伸部被切取决于：绘制起点（行顶 +2）、基线（起点 + ascent）、最深字形下沿（基线 + 字形 yMin）、行底（行高）。只比较 `ascent+descent` 与行高，会漏掉 +2 px 这个关键项。截图里切口的大小就是检验估算的标尺。
3. **用 `FontTweak` 在字体层修几何，不动布局。** epaint 的 `y_offset` / `y_offset_factor` 只影响绘制（`font_tweak.rs` 注释：“this is only a visual effect and does not affect the text layout”），所以行高、光标命中、换行高度表都不变。把偏移写成 `factor × 字号 + 常数`，让所有字号都满足“下沿 = 行底 − 0.5 px”。

### 怎么验证的

| 手段 | 实际结果 | 验证了什么 |
|---|---|---|
| `cargo test -p bc-gui --lib chrome::font` | `ok. 8 passed`（含新测试） | mac 方案的 5 个文件都存在且被加载；`中文汉字` 在 Proportional 与 Monospace 族里都有字形（`has_glyphs`）；Menlo 的 `y_offset_factor < 0`；`fit_offset` 在 13.33 px 和 48 px 两个字号都让下沿等于行底 − 0.5（纯算术，不经过 epaint 的取整）；Menlo 在扫描结果里且有粗体；苹方 `face_index` 指向 `PingFang SC` / 400 |
| `cargo test -p bc-gui` 全量 | `ok. 537 passed; 0 failed; 4 ignored` | 没有回归（在 mac 上） |
| `cargo test -p bc-session` | 全部 ok | `DEFAULT_FAMILY` 改动没破坏设置测试 |
| 快照 `--snapshot=text-basic`（临时语料）裁剪放大 | `gjpqy` 完整、`Éé` 完整、中文显示且比例协调；菜单、工具栏为 SF Pro | 文本比较视图在 mac 上的实际效果（10 pt） |
| 本次 absorb 时的临时探针（已删） | `matcha-consolas: index=0 y_offset_factor=-0.1431 y_offset=-0.8333`；`matcha-consolas-bold: index=1` 同量；`matcha-editor-cjk: index=3 scale=0.9427 y_offset_factor=-0.1445 y_offset=-0.8333`；`matcha-system-message coords=[opsz 17, wght 400]`、`-bold [opsz 17, wght 600]`；`fit=Some((-0.1430664, -0.833333))` | 落地代码真实算出的参数，与推导一致 |
| `diff -qr target/dist/.../Matcha.app /Applications/Matcha.app` | 无输出（一致）；版本 `0.1.4` | 安装的就是这次构建 |

没验证到：Windows（全部）；mac 上的表格 / 十六进制 / 合并视图；大字号；Retina 实机窗口观感；其他 macOS 版本的苹方路径；启动耗时。见“尚未验证的假设”。

### 可迁移的做法

1. **用项目已有的字体解析库写一次性探针测试，代替装 Python 工具。**
   - 适用：要看字体度量、TTC 成员、可变轴，而本机没有 fontTools / otfinfo。
   - 做法：在目标模块末尾追加 `#[cfg(test)] mod probe_tmp { ... }`，用 `skrifa::FontRef::from_index(&bytes, i)` 遍历成员，打印 `metrics()`、`localized_strings(StringId::FAMILY_NAME)`、`axes()`、`glyph_metrics().bounds(charmap.map(c))`；`cargo test -p <crate> --lib probe_tmp -- --nocapture | grep ...`；跑完用备份覆盖回去（`cp file /tmp/x.bak` … `cp /tmp/x.bak file`），`git status --short` 确认干净。
   - 证据：这次量出 Menlo 0.928/0.236、苹方成员 3、SF 的 `opsz 17..28..96`，全部参数都来自它。
2. **快照模式用相对路径读语料时，在临时目录复刻相对路径来喂自定义输入。**
   - 适用：想用 `--snapshot=<scene>` 看自己的文本，又不想改仓库里的语料。
   - 做法：`T=$(mktemp -d); mkdir -p $T/tools/visual/corpus; 写入 text-basic-left.txt / -right.txt; cd $T && <repo>/target/debug/matcha --snapshot=text-basic --snapshot-out=$T/shot.png`。
   - 证据：输出 `snapshot.saved=…/shot.png size=2768x1922 ready=true quiet_frames=2`。
3. **用 `sips` 裁剪放大截图检查像素级细节**（macOS 自带，无需 PIL）。
   - 做法：`sips -c <高> <宽> --cropOffset <y> <x> shot.png --out crop.png && sips -Z 2000 crop.png --out crop2.png`。注意参数顺序是“高 宽”和“y x”；`--cropOffset 0 0` 实测得到的是图像中部的区域而不是左上角，用 `1 1` 才得到左上角。
4. **“下沿被切 / 字被盖住”类问题：逐项写出纵向坐标链。** 绘制起点 → 基线（+ascent，epaint 取 `font_face_ascent`）→ 字形下沿（+|yMin|）→ 行底；对照截图里切口的像素数检验。
5. **只格式化改动的文件（已写入 `AGENTS.md` 提交纪律，2026-12-11 拍板）。** 做法：`rustfmt --config skip_children=true <改动的 .rs 文件…>`，之后 `git status --short` 确认。不要整 crate `cargo fmt`：本仓库有不少未格式化的旧文件，这次就被顺带改了 15 个，只能事后用 `git checkout -- <无关文件>` 还原，同一文件里的无关格式改动还得手工还原。12-07 的交接卡已经记过这条，这次是第二次出现。

### 如果重来

- **第 2 步多绕了约两轮**：先只比较行盒高度，结论和截图对不上才去看 epaint 和 `render.rs`。更短的路径：一开始就 grep 文字绘制起点（`layout_job` / `galley(` 附近的 `origin`），先拿到“行顶 +2”。
- **第 7 步的 CJK 偏小本可以在度量阶段发现**：探针里已经有苹方 `1.06 + 0.34 = 1.4 em` 和 `中` 的墨迹 0.928 em，当时算一下 `1.164 / 1.4 = 0.83` 就知道会偏小，省一轮“截图 → 改 → 再截图”。
- **第 8 步的 Menlo 不在扫描结果里，是补测试时才发现**：如果一开始就调用一次 `font_catalog::scan` 看输出，会更早发现 `name` 表平台问题。教训：给新平台接入已有的扫描器时，先跑一次看结果，不要假设格式通用。
- **`cargo fmt` 应该只格式化改动的文件**：`rustfmt --config skip_children=true crates/bc-gui/src/chrome/fonts.rs crates/bc-gui/src/chrome/font_catalog.rs crates/bc-session/src/prefs.rs`，就不用事后还原 15 个文件。

### 逐步复现

环境：

- macOS 27.0.1（Build 26A434），Apple Silicon（dist 目录名 `macos-aarch64`）
- shell：zsh（Claude Code 的 Bash 工具）；`pwsh` 在 `/opt/homebrew/bin/pwsh`；没有 `powershell` 命令
- Rust workspace，依赖 `epaint 0.37.0`、`skrifa 0.44.0`（源码在 `~/.cargo/registry/src/index.crates.io-*/`）
- 仓库：`/Users/sun/Documents/GitHub/Matcha`，起点 `HEAD = d7ea2d3`（会话中途另一会话提交了 `5240b17`、`7a61b78` 两个 docs 提交，`c35f195` 在它们之上）

```sh
REPO=/Users/sun/Documents/GitHub/Matcha
cd "$REPO"
```

**第 1 步：找字体代码（第一次命令失败）**

```sh
grep -rn -i "font" --include=*.rs crates apps | grep -i -E "consolas|yahei|..." | head -60
```

输出：`(eval):1: no matches found: --include=*.rs` —— zsh 把未加引号的 `*.rs` 当成通配符展开失败。改为加引号：

```sh
grep -rn -i -E "consolas|yahei|simsun|FontDefinitions|font_data|Windows.Fonts|PingFang|Menlo|fonts_dir" --include='*.rs' crates apps | head -60
```

关键输出：`crates/bc-gui/src/chrome/fonts.rs:11:const EDITOR_FONT: &str = "matcha-consolas";`、`fonts.rs:13:const CJK_FONT: &str = "matcha-microsoft-yahei";`、`crates/bc-session/src/prefs.rs:63: pub const DEFAULT_FAMILY: &'static str = "Consolas";`、`crates/bc-gui/src/chrome/font_catalog.rs:95: dirs.push(PathBuf::from(local).join(r"Microsoft\Windows\Fonts"));`。判断：字体逻辑集中在这两个文件。

**第 2 步：读字体代码与调用点**

```sh
cat crates/bc-gui/src/chrome/fonts.rs
cat crates/bc-gui/src/chrome/font_catalog.rs
grep -rn "fonts::\|FontPlan" --include='*.rs' crates apps | grep -v "chrome/fonts.rs"
```

关键内容（修改前）：`FontPlan::from_dir` 只认 `segoeui.ttf / segoeuib.ttf / consola.ttf / consolab.ttf / msyh.ttc`；`resolve()` 第一行 `FontPlan::from_dir(windows_font_dir())`；`#[cfg(not(windows))] fn system_message_font() -> Option<SystemFont> { None }`。调用点：`crates/bc-gui/src/lib.rs:91 chrome::fonts::prefetch(...)`、`app.rs:303 fonts::install`、`app.rs:358 fonts::set_editor_family`。判断：mac 上全部文件缺失 → egui 内置字体。

**第 3 步：查行高与字号**

```sh
sed -n 170,380p crates/bc-gui/src/chrome/theme.rs
grep -rn "EDITOR_LINE_HEIGHT\|editor_line_height\|fn line_height" --include='*.rs' crates/bc-gui/src
sed -n 2380,2405p crates/bc-gui/src/text/view.rs
```

关键输出：`pub const EDITOR_SIZE: f32 = 40.0 / 3.0;`、`pub const EDITOR_LINE_HEIGHT: f32 = 15.0;`、`self.font_size + (15.0 - crate::chrome::theme::EDITOR_SIZE)`；合并视图 `(self.font_size * 1.125).ceil().max(theme::EDITOR_LINE_HEIGHT)`。

**第 4 步：找 mac 字体文件**

```sh
sw_vers
ls /System/Library/Fonts/
ls /Library/Fonts ~/Library/Fonts
find /System/Library/AssetsV2 -iname "PingFang*" 2>/dev/null | head
grep -A2 'name = "epaint"' Cargo.lock
```

关键输出：`ProductVersion: 27.0.1`；`/System/Library/Fonts/` 有 `Menlo.ttc`、`SFNS.ttf`、`SFNSMono.ttf`、`Hiragino Sans GB.ttc`、`STHeiti Light.ttc`，无苹方；`/Library/Fonts: Arial Unicode.ttf`；`/System/Library/AssetsV2/com_apple_MobileAsset_Font8/86ba2c91f017a3749571a82f2c6d890ac7ffb2fb.asset/AssetData/PingFang.ttc`；`version = "0.37.0"`。

**第 5 步：读 epaint 字形定位**

```sh
cd ~/.cargo/registry/src/*/epaint-0.37.0/src/text
sed -n 1085,1120p text_layout.rs
sed -n 585,630p font_face.rs
sed -n 1,70p font_tweak.rs
```

关键内容：`glyph.pos.y = glyph.font_face_ascent + valign… + 0.5 * (glyph.line_height - glyph.font_height) + 0.5 * (glyph.font_height - glyph.font_face_height)`（`text_layout.rs:1100`）；`row_height: ascent - descent + line_gap`（`font_face.rs:624`）；`y_offset_in_points = ((font_size * self.tweak.scale * self.tweak.y_offset_factor) + self.tweak.y_offset).round_ui()`（`font_face.rs:607`）；`FontTweak` 注释 “this is only a visual effect and does not affect the text layout”。

**第 6 步：度量探针（失败一次）**

```sh
python3 -c "import fontTools; print(fontTools.version)"
```

输出：`ModuleNotFoundError: No module named 'fontTools'`。改用 skrifa 临时测试：在 `crates/bc-gui/src/chrome/fonts.rs` 末尾追加 `mod probe_tmp`（对每个候选文件遍历 `FontRef::from_index(&bytes, i)`，打印族名、子族名、`metrics()` 的 ascent/descent/leading/cap_height/x_height、`axes()`、`中`/`g`/`H` 的 `glyph_metrics().bounds()`），然后：

```sh
cargo test -p bc-gui --lib probe_tmp -- --nocapture 2>&1 | grep -E "^/System|error|warning: unused" | head -60
```

关键输出：

```
/System/Library/Fonts/Menlo.ttc [0] ["Menlo"] ["Regular"] asc=0.928 desc=0.236 gap=0.000 cap=Some(0.7290039) ... g=Some((-0.21484375, 0.5600586))
/System/Library/Fonts/Menlo.ttc [1] ["Menlo"] ["Bold"] ...
/System/Library/Fonts/SFNSMono.ttf [0] [".SF NS Mono"] ["Light"] asc=0.967 desc=0.211 ... axes=["YAXS:294.6731..294.6731..900", "wght:294.6731..294.6731..900"]
/System/Library/Fonts/SFNS.ttf [0] [".SF NS"] ["Regular"] asc=0.967 desc=0.211 ... axes=["wdth:30..100..150", "opsz:17..28..96", "GRAD:400..400..1000", "wght:1..400..1000"]
/System/Library/Fonts/Hiragino Sans GB.ttc [0] ["Hiragino Sans GB"] ["W3"] asc=0.880 desc=0.120 gap=0.500 ... 中=Some((-0.072, 0.834))
/System/Library/Fonts/STHeiti Light.ttc [1] ["Heiti SC"] ["Light"] asc=0.860 desc=0.140 gap=0.030
.../PingFang.ttc [3] ["PingFang SC"] ["Regular"] typo=["蘋方-簡"] asc=1.060 desc=0.340 gap=0.000 cap=Some(0.86) ... 中=Some((-0.107, 0.821))
```

（PingFang.ttc 共 24 个成员：HK/MO/TC/SC × Regular/Medium/Semibold/Light/Thin/Ultralight。）探针随后用 Python 截掉。

**第 7 步：找到 +2 px 绘制起点**

```sh
sed -n 30,80p crates/bc-gui/src/text/render.rs
sed -n 360,470p crates/bc-gui/src/text/render.rs
```

关键内容：`origin: rect.min + egui::vec2(text_x, 2.0) + egui::vec2(start_char as f32 * glyph, 0.0)`（`render.rs:396`），Word Wrap 时 `egui::vec2(text_x, 2.0 + k as f32 * row_height)`（`:420`）。判断：基线 = 行顶 + 2 + ascent，Menlo 下沿 17.2 px > 15 px。

**第 8 步：改代码（编译失败一次、测试失败一次）**

改动内容见摘要表。第一次编译：

```sh
cargo test -p bc-gui --lib chrome::font 2>&1 | grep -E "^error|^warning|test result|FAILED|panicked|^\s+-->" | head -30
```

输出：`error[E0599]: no method named 'head' found for struct 'FontRef<'a>' in the current scope --> crates/bc-gui/src/chrome/fonts.rs:454:30`。改用 `font.metrics(Size::unscaled(), LocationRef::default()).units_per_em`。再跑：

输出：`test chrome::fonts::tests::macos_plan_uses_installed_system_faces ... FAILED`，`panicked at …/epaint-0.37.0/src/textures.rs:337:9: Dropped TexturesDelta with 1 unapplied deltas.` 改为 `let mut output = ctx.run_ui(Default::default(), |_| {}); output.textures_delta.clear();`。再跑：`test result: ok. 7 passed`。

**第 9 步：编译 debug 版并用快照看效果（第一张）**

```sh
cargo build -p bcompare 2>&1 | tail -2
T=$(mktemp -d); mkdir -p $T/tools/visual/corpus
# 写入两份中英混排语料（含 gjpqy、Éé、中文汉字、中文标点）到
#   $T/tools/visual/corpus/text-basic-left.txt 和 text-basic-right.txt
cd $T && /Users/sun/Documents/GitHub/Matcha/target/debug/matcha --snapshot=text-basic --snapshot-out=$T/shot.png 2>&1 | tail -3
```

输出：`snapshot.saved=/var/folders/c2/…/T/tmp.7h4mbB8KEH/shot.png size=2768x1922 ready=true quiet_frames=2`。临时目录：`/var/folders/c2/5md0m29j27v9_pbrmgjgcf100000gn/T/tmp.7h4mbB8KEH/`（`shot.png` 整窗，`crop2.png` 编辑器放大，`ui2.png` 界面放大；系统临时目录，可能已被清理）。

```sh
cd $T && sips -c 200 1000 --cropOffset 180 0 shot.png --out crop.png >/dev/null && sips -Z 2000 crop.png --out crop2.png >/dev/null
```

判断：中文显示、下伸部完整，**中文偏小**。

**第 10 步：加 CJK 墨迹下限，重拍**

改 `editor_cjk_tweak`（`line_scale.max(ink_scale)`），重编译重拍同一命令。判断：中文比例协调。界面裁剪第一次用 `--cropOffset 0 0` 得到的是图像中部的点阵背景（裁错了位置），改为：

```sh
cd $T && sips -c 140 1100 --cropOffset 1 1 shot.png --out ui.png >/dev/null && sips -Z 2000 ui.png --out ui2.png >/dev/null
```

判断：菜单、工具栏为 SF Pro。

**第 11 步：字体列表测试发现 Menlo 缺失**

新测试 `macos_catalog_lists_menlo_and_hides_dot_families` 失败：`panicked at crates/bc-gui/src/chrome/font_catalog.rs:396:61`（`expect("Menlo")`）。临时探针：

```sh
cargo test -p bc-gui --lib dbg_tmp -- --nocapture 2>&1 | grep -E "^/System|^\["
```

输出：`/System/Library/Fonts/Menlo.ttc: Ok([])`、`Monaco.ttf: Ok([])`、`Courier.ttc: Ok([])`，扫描结果 `["Andale Mono", "Courier New", "GB18030 Bitmap", "PT Mono"]`。改 `family_name()` 支持 platform 0 / 1 后：`[("Andale Mono", false), ("Courier New", true), ("GB18030 Bitmap", false), ("Menlo", true), ("PT Mono", true)]`。再看 Monaco：`Face { family: "Monaco", weight: 400, italic: false, mono: false, ... }` —— 不修。

要看其他视图（假设 2，未执行），把 scene 换成 `hex-basic` / `table-basic` / `merge-basic`，并在仓库根目录运行（用仓库自带语料）：

```sh
cd /Users/sun/Documents/GitHub/Matcha && target/debug/matcha --snapshot=hex-basic --snapshot-out=/tmp/hex.png
```

**第 12 步：格式化（改过头）与还原**

```sh
cargo fmt -p bc-gui -p bc-session
git status --short
```

输出列出 17 个改动文件，其中 15 个与本次无关（`chrome/statusbar.rs`、`dir_view.rs`、`hex/view_tests.rs`、`merge/*`、`table/*`、`table_merge/view_tests.rs`、`text/*`、`wrap.rs`、`bc-session/src/workspace.rs`）。

```sh
git checkout -- crates/bc-gui/src/chrome/statusbar.rs crates/bc-gui/src/dir_view.rs crates/bc-gui/src/hex/view_tests.rs crates/bc-gui/src/merge crates/bc-gui/src/table crates/bc-gui/src/table_merge crates/bc-gui/src/text crates/bc-gui/src/wrap.rs crates/bc-session/src/workspace.rs
```

`prefs.rs` 里 `FolderColors::default` 被 fmt 展开的那段用 Python 字符串替换还原。

**第 13 步：编译、测试、提交**

```sh
pwsh -NoProfile -ExecutionPolicy Bypass -File tools/dev-build.ps1 2>&1 | tail -3
cargo test -p bc-session -p bc-gui 2>&1 | grep -E "test result|FAILED" | head
git add CHANGELOGS.md crates/bc-gui/README.md crates/bc-gui/src/chrome/font_catalog.rs crates/bc-gui/src/chrome/fonts.rs crates/bc-session/src/prefs.rs docs/features/gui-shell.md docs/features/text-compare.md
git commit -F -   # 信息见 git show c35f195
```

关键输出：`Debug build ready: /Users/sun/Documents/GitHub/Matcha/target/debug/matcha.exe`（脚本在 mac 上也打印 `.exe`，实际文件是 `target/debug/matcha`）；`test result: ok. 537 passed; 0 failed; 4 ignored`；`c35f195 fix(gui): use macOS system fonts (SF Pro / Menlo / PingFang SC)`。

**第 14 步：本地发布并覆盖安装**

```sh
(
  set -eu
  dist=$(cargo xtask dist 2>/tmp/matcha-dist.log)
  src="${dist:?}/Matcha.app"
  dst=/Applications/Matcha.app
  bundle_id() { /usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$1/Contents/Info.plist"; }
  id=$(bundle_id "$src")
  if [ -L "$dst" ] || { [ -e "$dst" ] && [ "$(bundle_id "$dst")" != "$id" ]; }; then
    echo "目标不是可覆盖的 Matcha 应用：$dst" >&2; exit 1
  fi
  /usr/bin/rsync -aEc --delay-updates --delete-after "$src/" "$dst/"
  /usr/bin/diff -qr "$src" "$dst" && echo "diff: identical"
  /usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$dst/Contents/Info.plist"
  echo "dist=$dist"
)
pgrep -fl "Matcha.app/Contents/MacOS" || echo "not running"
```

输出：`diff: identical`、`0.1.4`、`dist=/Users/sun/Documents/GitHub/Matcha/target/dist/matcha-0.1.4-macos-aarch64`、`Finished 'release' profile [optimized + debuginfo] target(s) in 20.17s`、`not running`。构建日志：`/tmp/matcha-dist.log`。

**第 15 步（absorb 阶段补做）：打印落地参数**

临时追加 `mod probe_tmp` 到 `fonts.rs`（打印 `FontPlan::macos()` 加载后各字体的 index / scale / y_offset_factor / y_offset / coords），跑完用 `/tmp/fonts.rs.bak` 覆盖还原，`git status --short` 为空。输出见“怎么验证的”表最后一行。

被打断 / 未执行：无。

## 关键概念与细节

（开始时为空，复述与考题后补充。）

检索线索：`FontPlan::macos`、`FontPlan::platform`、`macos_cjk`、`face_index`、`editor_fit`、`fit_offset`、`EDITOR_TEXT_TOP`、`EDITOR_FIT_MARGIN`、`CJK_INK_PER_CAP`、`editor_cjk_tweak`、`ui_variable`、`opsz`、`com_apple_MobileAsset_Font`、`PingFang.ttc`、`Menlo.ttc`、`SFNS.ttf`、`matcha-consolas`、`matcha-editor-cjk`、`Dropped TexturesDelta`、`no method named 'head'`、`family_name`、`platform_rank`。

## 后续

- 2026-12-11：本地发布到 `/Applications/Matcha.app`（0.1.4），未推送、未打 tag。
- 2026-12-11：拍板——“只对改动的文件跑 rustfmt”写入 `AGENTS.md` 提交纪律（`rustfmt --config skip_children=true <文件…>`）。实测：stable 版 `rustfmt 1.10.0` 接受 `skip_children`，没有警告；不加这个参数时 `rustfmt --check crates/bc-gui/src/lib.rs` 会报出 `chrome/statusbar.rs`、`dir_view.rs` 等子模块的 diff，加了就没有。
- 2026-12-11：做 absorb 时用临时探针打印了落地参数（见“怎么验证的”），并核实 `~/.config/Matcha/settings.txt` 不存在；`MATCHA_PERF=1` 实测字体加载耗时，假设 6 已验证。地图：[gui-fonts](../maps/gui-fonts.md)。
