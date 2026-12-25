# 文本比较（Text Compare / Edit）

> 核心功能：两个文本文件的差异对齐、着色、编辑与导航。状态：**已实现**（双向比较、编辑、
> 行内差异、重要性；三方合并 FR-T7 见 [text-merge.md](text-merge.md)）。对应 FR-T1…T8。

## 功能简介

- 打开两个文件 → 计算行级对齐（`TextMap`），按 `DiffKind` 着色；支持左/右或上/下布局。
- 编号书签 0–9（Shift+Ctrl+N 放置 / Ctrl+N 跳转 / Clear Bookmarks），见 [text-bookmarks.md](text-bookmarks.md)。
- View › Word Wrap：长行按各窗格宽度折行，对齐行高取两侧最大值，见 [text-word-wrap.md](text-word-wrap.md)。
- 行内字符级差异（inline diff，FR-T2）、不重要差异（Unimportant，蓝色语义）与重要性传播。
- 就地编辑：UTF-8 字节光标、选区、IME、undo/redo；保存可独立单侧进行。
- 指针在文本区（行号栏右侧）显示 I 形插入光标，拖选途中保持；行号栏仍是默认箭头（可点的合并箭头为手形）。
  选区为不透明的选区蓝底（`theme::TEXT_SELECTION` / `Palette::text_selection`），盖在差异行底色上也清晰可辨。
- 拖选越过文本区左缘（行号栏）或右缘（竖向滚动条）时水平跟随滚动，越过上缘或下缘（水平滚动条）时竖直跟随滚动；
  两侧窗格同帧一起移动，指针越出越远滚得越快。越界期间选区按边缘处（首/末可见行、最左/右可见字符）继续扩展，
  指针回到文本区或松开鼠标即停（`TextCompareView::drag_autoscroll`，在绘制窗格前与滚轮一起处理）。
- 语法高亮来自文件格式库（见 [sessions-and-formats.md](sessions-and-formats.md)）。显示风格由
  `text/syntax_style.rs` 抽象：每类语法元素（`ElementKind`）一个 `ElementStyle`（颜色/粗体/斜体/
  差异行是否保留），`SyntaxStyle::base()` 为对齐参考的基础风格——正文纯黑、注释灰、预处理指令栗色、
  字符串深绿、**关键字黑色粗体**（Consolas Bold，与常规体等宽，列位置不变；未安装时退回常规体）、环境变量紫色；
  按语言的覆盖写在 `LANGUAGE_OVERRIDES`（按格式名，如 HTML 标签用深蓝常规体），新增语言只加一行。
  单侧行（只有本侧有内容的差异行）整行用差异色着墨：不重要元素（默认注释）用不重要差异色，
  `keep_on_diff` 的元素（注释）在被设为重要时保留自身风格，一眼可辨"这是注释"。
  全局字形 gamma `theme::TEXT_GAMMA` = 1.0（原始覆盖率，egui 浅色模式推荐值；此前 0.7 使 Consolas 看着像粗体）。
- **编辑器字体**（参考：Options › Colors, Fonts › Editor Font）：Tools › Options › Appearance 的 **Editor font**
  选字体族（本机已安装的等宽字体，只读字体表头；Windows 扫描 `%WINDIR%\Fonts` 与用户字体目录，macOS 扫描
  `/System/Library/Fonts`（含 `Supplemental`）、`/Library/Fonts`、`~/Library/Fonts`，`.` 开头的系统隐藏字体不列出）
  与字号（6–36 pt，默认 Windows Consolas 10 pt、macOS Menlo 10 pt）；OK/Apply 后文本比较与文本合并立即换字体，并写入 `%APPDATA%\Matcha\settings.txt`
  （`editor.font.family` / `editor.font.size`，与其他 Options 设置一起，见 [gui-shell.md](gui-shell.md)「偏好持久化」），下次启动沿用。View › Text display 的字号滑块改的是同一偏好。
  粗体（关键字）用该字体的 Bold 面；只有可变字重时用 `wght` 700；都没有则用常规体。
  未安装的字体名退回平台默认字体（Windows Consolas、macOS Menlo）。快照/基准模式不读写该文件。
  只靠 PANOSE / `post.isFixedPitch` 判断等宽：macOS 的 Monaco、Courier 两项都没标，所以不在列表里。
- **编辑器行内放下下伸部**：每行文字画在行顶 +2 px，行高按 Consolas 定（10 pt 时 15 px）。Menlo 这类 ascent 较大的字体
  （0.93 em）原样画会让 g/j/p/q/y 的下伸部超出约 2 px、被下一行背景盖掉；`fonts::editor_fit` 读字体 ascent 与 `gjpqy`
  的字形下沿，把常规体、粗体和编辑器 CJK 回退一起上移，刚好让最低的下伸部离行底 0.5 px（所有字号都成立）。Consolas 本来就放得下，不受影响。
- **中文与编辑器字体对齐**：编辑器字体缺字（CJK）时回退到系统中文字体（Windows 微软雅黑；macOS 苹方 SC，
  没装苹方时用冬青黑体简体中文 / 黑体-简），按 GDI 字体链接的做法把回退字体缩放到与编辑器字体
  同行高（雅黑 1.32 em → Consolas 1.17 em，约 0.89 倍）并对齐基线（`fonts::editor_cjk_tweak`）；
  但汉字墨迹至少为编辑器大写字母高度的 1.2 倍——苹方行盒 1.4 em，单按行高会缩到 0.83 倍、比 Menlo 大写字母还小，
  这条下限把它放大到约 0.94 倍；按 Consolas 和雅黑的度量估算，这条下限在 Windows 上不会生效。
  此前中文比英文大一号、下沉约 2 px，底部被行裁掉。界面（菜单、对话框）里的中文不受影响。
- **底部行详情**显示两侧当前行；任一行（含行尾符）超宽时，底部短横换成横向滚动条。
  拖滑块、点轨道或左右按钮、在详情区滚动滚轮，都只会横移这两行；侧别箭头固定，上方窗格不跟随。
  点击或拖动上方任一编辑窗格的横、纵滚动条，只移动视口，不换当前对比行、活动侧或选区；原有编辑焦点也会保留。详情滑块可从任意位置抓住拖动。
  两行都能放下时恢复短横，偏移归零。详情仍是每行最多 4 KiB 的预览，超出的部分以 `…` 标记；文件内容与上方编辑区不截断。
- 调整窗口大小时，两侧窗格、可见行数与滚动条按新的客户区重新布局；窄窗口的工具栏换行，不会把右窗格或行详情的滚动条挤出窗口。放宽到能容下当前行时，详情不再横移。
- 视图投影：All / Differences / Same / Context 区段折叠。
- **文内查找**（`Ctrl+F`）：只搜索活动窗格。Next / `Enter` / `F3` 查下一处，Prev / `Shift+Enter` / `Shift+F3` 查上一处；
  在查找框里可以连续按回车，勾选 Search Backwards 后两个方向对调。命中后选中匹配文本，两侧同步滚动；不折行时也会横向滚到命中位置，手动移动光标后从新位置继续。
  查找栏双箭头 **Wrap around** 默认开启，越过首尾从另一端继续并在状态栏提示；仅有一处时会重新定位到这一处。开关按标签页生效，
  与 Word Wrap、差异导航的回绕选项无关。没有匹配或关闭循环后当前方向已无匹配时，保持光标和选区，底部消息面板给出提示。
- 状态栏的 `Load time` 显示从应用收到本次比较参数到首个完整可交互帧的端到端耗时：不超过 1000 ms 时显示整数毫秒，超过 1000 ms 才显示 `x.xx s`，避免只统计文件读盘或把亚秒启动显示成 `0 ms`。
- **找不到差异时的消息面板**（参考：Options › Next Difference）：Next / Previous Difference
  （`Shift+Ctrl+N` / `Shift+Ctrl+P`）、Next / Previous Difference Section（`Ctrl+N` / `Ctrl+P`）以及 First / Last
  Difference 找不到目标时，光标不动，底部行详情与状态栏之间弹出浅黄色消息面板（信息图标 + **Difference not found.**），
  同时播放一次系统提示音（Windows `MessageBeep`）。下一次按键、文字输入或鼠标按下即关闭面板（鼠标移动、滚轮不关）；
  再次找不到会重新弹出并再响一次。Tools › Options › **Next Difference** 两个开关（[gui-shell.md](gui-shell.md)「偏好持久化」）：
  - **Wrap around to first difference**（默认关）：Next 越过最后一个差异区段时回到第一个，Previous 越过第一个时回到最后一个，
    不弹面板；口径与 First / Last Difference 相同（开启 Ignore Unimportant 时跳过只有不重要差异的区段）。整个比较没有差异时仍弹面板。
    First / Last Difference 本身不受影响。
  - **Show message panel**（默认开）：关闭后找不到差异时既不弹面板也不响。
  从文件夹比较打开的内嵌文本窗口同样遵循这两个开关（`DirCompareView::set_next_diff`）。
  面板为通用组件 `chrome::message_panel::NotFoundPanel`，表格、十六进制、合并、文件夹视图共用。
  规格：[`openspec/specs/difference-navigation-feedback/spec.md`](../../openspec/specs/difference-navigation-feedback/spec.md)；
  变更记录：[`openspec/changes/archive/2026-11-22-next-difference-options/`](../../openspec/changes/archive/2026-11-22-next-difference-options/)。
- **打开即定位首个差异**：打开文件对（或在会话里换一侧文件）后，首次比较完成时光标与滚动自动落到第一个差异区段的首行
  （与 First Difference 同口径：开启 Ignore Unimportant 时跳过只有不重要差异的区段）；两侧相同则停在首行。
  滚动时差异上方保留最多 5 行上下文（窗格较矮时不超过可见行数的三分之一），差异不会贴在窗格顶边。
  一次性：比较完成前已编辑或移动过光标则不跳；编辑后的重新对齐、Recompare 不会把光标拉回首个差异。
- 鼠标点窗格任意位置（包括只有对侧有内容的空隙行）都会把焦点和活动侧切到该窗格；
  空隙行上光标落到其后本侧第一行行首（`TextCompareView::place_in_gap`）。
- **行号栏复制箭头**（一键合并，外观对齐参考）：每个差异区块只在**首行**画一个 13×9 px、黄色渐变、
  深色描边的块箭头，指向另一侧；区块其余行画一条灰色竖括号线，末行带向右的脚。两侧都画——本侧是空隙
  （只有对侧有内容）的区块也有箭头，点击即用空白覆盖对侧，也就是删除对侧这些行。
  点击箭头把**整个区块**覆盖到另一侧；括号线只是标记，不可点。某侧有选区时，选区所跨的行改为**蓝色**
  选区箭头（选区首行）+ 括号线，点击只把**选中的行**覆盖到对侧对齐行（无对齐行时插入到对应位置），之后清除选区。
  两种都是一次可撤销编辑；点箭头不移动光标、不开始拖选；悬停显示手形光标与提示。
  不能覆盖时箭头为**灰色**（同形状），点击不修改内容，状态栏与悬停提示说明原因：
  目标侧 **Disable editing**（Session Settings 或 File properties 勾选，信息栏显示下划线的 **Editing disabled**，
  点击打开 File properties 可关掉）；编辑后对齐尚未完成时（差异着色暂缺）区块箭头暂不显示，选区箭头为灰色，对齐完成后恢复。
- **只读属性文件**（如 Perforce 未 checkout 的文件、P4V 历史版本对比时 p4 打印到临时目录的 `#2` / `#3` 两侧）：
  只读属性**不阻止**在 Matcha 里改动该侧——工具栏 Copy、行号栏箭头、键入都可用，信息栏显示下划线的 **Read-only**
  （悬停说明）。保存（Save、Ctrl+S、关闭/重载前的保存）时先弹 **Save over a read-only file?**：
  **Clear Read-only and Save** 清除文件只读属性后写入，**Cancel** 不保存（关闭/重载也一并取消）。
  若是从「保存后关闭/重载」走来，确认保存成功后继续原操作。表格比较、十六进制比较相同。
  代码：`crates/bc-gui/src/readonly_save.rs`（`has_attribute` / `clear_attribute` / `confirm`）；
  文本 `FileInfo::read_only_attr`、`TextCompareView::save` / `dialogs`；
  测试 `read_only_attribute_allows_copy_and_asks_before_saving`（文本、表格）、`saving_a_read_only_file_asks_then_clears_the_attribute`（Hex）。

## 代码地图

| 层 | 位置 | 内容 |
|---|---|---|
| 引擎 | `crates/bc-engine-text` | `TextContent`（单侧内容+EditStack）、`TextRules`、`TextMap`/`TextMapRow`、`importance`、`inline`、`merge`（已实现，见 [text-merge.md](text-merge.md)）、`jobs`（Align2/Realign2/Align3/Realign3）、`search` |
| GUI | `crates/bc-gui/src/text/` | `view.rs`（控制器/导航/保存）、`render.rs`+`gutter.rs`（自绘）、`syntax_style.rs`（按语言的语法风格）、`editor.rs`、`projection.rs`、`nav_bar.rs`（缩略条）、`worker.rs`（350ms 防抖 Realign2Job） |
| 查找 | `crates/bc-gui/src/text/` | `find_panel.rs`（查找栏和开关）、`view.rs`（活动侧、方向与回绕）、`render.rs`（选区可见性） |
| 字体 | `crates/bc-gui/src/chrome/` | `fonts.rs`（字体安装、CJK 回退对齐、运行时换编辑器字体）、`font_catalog.rs`（已安装等宽字体扫描）；`settings.rs`（`settings.txt` 持久化）；`dialogs/options.rs`（Appearance › Editor font） |
| 启动 | `apps/bcompare` | `matcha <left> <right>` 直接进入 |

## 关键语义

- **重要性三态**：`Same / Unimportant / Important`；块级传播规则见 spec §6 与
  `docs/decisions/003-smart-scoring.md`。**默认注释不重要**（与参考默认一致；`ElementImportance::default()`
  的 `unimportant = [Comment]`，GUI、CLI/脚本、文件夹规则比较共用）：只改了注释的行/文件是"不重要差异"。
  可在 Session Settings > Importance 把 Comment 勾回重要；文件夹规则比较用 `comments-important` 开关。
- **差异着色按行**：区块内每行按自身重要性着色（不重要行淡紫底、重要行粉底），与参考一致；
  行本身无分级时退回区块重要性。单侧差异行里，不重要元素（默认注释）的文字用不重要差异色（蓝），
  其余用重要差异色（红）。
- Live `TextContent` 只在 UI 线程；后台 worker 只拿 `snapshot()`（Send/Sync），
  过期修订号的结果直接丢弃。
- diff 显示经过 Myers  packing 与词吸附：见 ADR 005、006。
- 行模型、编码与 mmap 后端在 `bc-core`：见 ADR 001、002。
- 行号栏箭头：判定在 `TextCompareView::gutter_arrow`（种类 Section/Selection + 位置 `GutterMark`
  Arrow/Bracket + 禁用原因），绘制在
  `gutter.rs`，命中在 `render.rs`（箭头区独立于文本行的原始指针处理），点击延迟到本帧行循环之后由
  `apply_gutter_copy` 执行；区块走 `TextMap::copy_section`，选区走与 Copy Line to Other 相同的 `copy_lines`。
- 系统文件拖放：拖到哪一侧（窗格、路径栏、列头均可）就替换哪一侧；规则见 [gui-shell.md](gui-shell.md)「系统文件拖放落点」。

## 使用与验证

```powershell
cargo run --release -p bcompare -- a.txt b.txt                 # GUI
cargo test -p bc-engine-text                                   # 引擎测试
cargo test -p bc-gui --lib -- text::view::tests::find_ text::find_panel  # 查找栏、命中可见性与回绕
cargo test -p bc-gui --lib text::view::tests::details_          # 行详情绘制与滚动交互
cargo test -p bc-gui --lib -- drag_autoscroll drag_selection_past  # 拖选越界水平/竖直跟随滚动
cargo run --release -p bc-engine-text --example text_baseline  # 轻量基线
```

## 深入阅读

- `crates/bc-engine-text/README.md`（API 与缓存/快照约束）
- 编号书签：[text-bookmarks.md](text-bookmarks.md)
- 自动折行：[text-word-wrap.md](text-word-wrap.md)
- ADR：`docs/decisions/001…007`（STX 写规则、mmap、智能评分、tokenizer 优先级等）
- 行为对齐：`docs/reference-parity/text-compare.md`、`text-alignment-recovered.md`
- 变更过程：`openspec/changes/text-compare-core/`
