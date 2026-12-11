# bc-gui 字体加载：按平台选系统字体 → egui 字体族 → 编辑器行内几何

> 本地图描述 2026-12-11 提交 `c35f195` 之后的现状。行号以该提交为准；代码挪动后按函数名搜索。
> 来龙去脉见交接卡 [2026-12-11-macos-system-fonts-cjk-editor-fit](../handoffs/2026-12-11-macos-system-fonts-cjk-editor-fit.md)。

## 它是什么

Matcha 的 GUI（egui / epaint 0.37）不捆绑字体文件，启动时从系统读字体，装进 egui 的 `FontDefinitions`。这块东西负责：

1. **决定读哪些文件**：`FontPlan`（`crates/bc-gui/src/chrome/fonts.rs:25`）列出 5 个“槽位”的路径和 TTC 成员号——界面常规、界面粗体、编辑器常规、编辑器粗体、中文。按平台生成：Windows `FontPlan::from_dir`（`:48`），macOS `FontPlan::macos`（`:69`），由 `FontPlan::platform`（`:90`）选择。
2. **把文件装成 egui 字体族**：`load`（`:291`）读文件 → `FontData`（带 `FontTweak`）→ 组装 `Proportional`（界面）、`Monospace`（编辑器）以及两个具名族 `matcha-strong`、`matcha-editor-bold` 的回退链。
3. **让编辑器字形放进固定的行几何**：`editor_fit`（`:445`）在字体过高时整体上移字形；`editor_cjk_tweak`（`:515`）把中文回退字体缩放并对齐到编辑器基线。
4. **列出可选的编辑器字体**：`font_catalog.rs` 扫描字体目录，只读表头，供 Options › Appearance › Editor font 使用；`face_index`（`font_catalog.rs:90`）也用来在苹方 TTC 里挑成员。
5. **启动时与建窗并行**：`prefetch`（`:192`）在后台线程 `matcha-fonts` 里做第 1、2 步，`install`（`:236`）在 UI 线程取结果并 `ctx.set_fonts`。

输入：平台、已保存的编辑器字体族名（`settings.txt` 的 `editor.font.family`）、系统字体文件。
输出：egui 上下文里的字体集合与 `TextStyle` 字号。

### 各平台装了什么

| 槽位（内部键名） | Windows | macOS | 其他（Linux 等） |
|---|---|---|---|
| 界面常规 `matcha-system-message` | 系统消息字体（通常 Microsoft YaHei UI，`msyh.ttc` 成员 1；否则 `segoeui.ttf`） | `SFNS.ttf`（SF Pro 可变字体，`opsz 17`、`wght 400`） | 找不到 → egui 内置 Ubuntu-Light |
| 界面粗体 `matcha-system-message-bold` | `msyhbd.ttc` 成员 1 或 `segoeuib.ttf` | 同一个 `SFNS.ttf`，`wght 600` | 内置 |
| 编辑器常规 `matcha-consolas` | `consola.ttf` 或用户所选字体 | `Menlo.ttc` 成员 0 或用户所选字体 | 内置 Hack |
| 编辑器粗体 `matcha-consolas-bold` | `consolab.ttf` | `Menlo.ttc` 成员 1 | 内置 |
| 中文 `matcha-microsoft-yahei` | `msyh.ttc` 成员 0 | 苹方 SC Regular（`AssetsV2/…/PingFang.ttc`，按名称找成员，本机为 3）→ `Hiragino Sans GB.ttc` 成员 0 → `STHeiti Light.ttc` 成员 1 | 无 → 中文显示方框 |
| 编辑器中文 `matcha-editor-cjk`（派生） | 中文槽的同一份字节 + 缩放/上移 tweak | 同左 | 无 |

**内部键名是历史名字**：mac 上 `matcha-consolas` 装的是 Menlo，`matcha-microsoft-yahei` 装的是苹方。排障时按槽位理解，别按名字理解（`fonts.rs:10–:17`）。

### 容易混淆的东西

| 名字 | 是什么 | 不是什么 |
|---|---|---|
| `FontPlan` | 5 个槽位的路径 + TTC 成员号 + 两个可变轴开关（`ui_variable`、`editor_bold_wght`） | 不含字体字节；不含 tweak |
| `FontData.tweak`（epaint `FontTweak`） | 每个字体的缩放 `scale`、纵向偏移 `y_offset_factor × 字号 × scale + y_offset`、可变轴坐标 `coords` | **只影响绘制，不影响排版**（galley 尺寸、光标命中、行高都不变）——这是 `editor_fit` 能安全上移字形的前提 |
| 行盒（line box）vs 墨迹（ink） | 行盒 = hhea/OS2 的 `ascent + descent + gap`，epaint 用它排版；墨迹 = 实际字形边界（`glyph_metrics().bounds()`） | 苹方行盒 1.4 em，但 `中` 的墨迹只有 0.928 em：按行盒缩放会让汉字偏小 |
| 编辑器行几何 | 文本比较：行高 `字号 + 1.667`（`text/view.rs:2390`），文字画在行顶 `+2 px`（`text/render.rs:396`、`:420`） | 不是 epaint 的行盒；它是按 Consolas 定的固定值。合并视图另有一套：行高 `ceil(1.125 × 字号)`、起点 `+1 px`（`merge/view.rs:488`、`:1740`） |
| `DEFAULT_FAMILY` | 平台默认编辑器字体名（Windows `Consolas`，macOS `Menlo`，`crates/bc-session/src/prefs.rs:64–:68`） | 不保证已安装；它的作用是让 `with_editor_family` 走“直接用计划里的文件、不扫描”的快路径 |
| `font_catalog` | 扫描字体目录得到“等宽字体族”列表（Options 下拉框、`with_editor_family` 查找） | 不加载字体；只读 `name` / `OS/2` / `post` / `fvar` 表头 |
| `system_message_font` | 只在 Windows 有实现（`SPI_GETNONCLIENTMETRICS`）；macOS 上返回 `None`（`fonts.rs:271`） | mac 上界面字体来自 `FontPlan::macos`，与系统设置无关 |

## 为什么是现在这样

| 决定 | 更直觉的做法 | 取舍 | 谁定的 |
|---|---|---|---|
| 运行时读系统字体，不捆绑 | 把 Noto Sans CJK 等打进二进制 | 二进制小、外观随系统；代价是每个平台要单独写路径 | 从代码推断（早于本次，`fonts.rs:1–5` 注释） |
| 按平台生成计划（`FontPlan::platform`） | 在 `from_dir` 里加 mac 目录 | mac 的 5 个文件分散在两个目录、苹方路径要查找、SF Pro 要设可变轴，不是“换个目录”能解决的 | AI（[交接卡](../handoffs/2026-12-11-macos-system-fonts-cjk-editor-fit.md) 决定 1–4） |
| mac 界面 SF Pro + `opsz 17` + 粗体 `wght 600` | Helvetica Neue；粗体 700 | SF Pro 是系统界面字体；默认 `opsz 28` 是显示切面，字距紧，13 pt 文字取文本切面 | AI（决定 1、2） |
| mac 编辑器默认 Menlo | SF Mono | Menlo 必定存在、静态、有真粗体；SF Mono 是隐藏可变字体（`.SF NS Mono`，默认字重 294.67 = Light） | AI（决定 3），**待拍板 4** |
| 苹方按目录查找、按名称挑 TTC 成员 | 写死路径和成员号 3 | 路径含资产代号与哈希，系统更新会变；成员顺序也不保证 | AI（决定 4） |
| 下伸部问题用 `FontTweak` 上移字形 | 改行高，或去掉 `+2 px` | 行高 / 内边距与参考工具像素对齐，被滚动、Word Wrap、缩略图等多处使用；tweak 只动绘制 | AI（决定 6） |
| 上移“刚好放下 + 0.5 px” | 墨迹在行内居中 | 本来放得下的字体（Consolas）完全不动；`Monospace` 族也被表格 / 十六进制 / 合并视图使用，移得越少影响越小 | AI（决定 7） |
| 编辑器中文：行盒缩放与“墨迹 ≥ 1.2 × 大写字母高度”取大 | 只按行盒缩放（原实现） | 雅黑上原算法合适；苹方行盒留白多，原算法缩到 0.83 倍、汉字比大写字母还矮。1.2 是经验值 | AI（决定 8） |
| 扫描器读 Mac Roman / Unicode 名称记录，隐藏 `.` 开头族名 | 只读 Windows 记录（原实现） | 苹果老字体（Menlo、Monaco、Courier）只有 Mac 平台记录 | AI（决定 9） |
| Monaco / Courier 不列出 | 按 `hmtx` 字宽判等宽 | 中文字体大部分字形同宽，会被误判 | AI（决定 9），**待拍板 2** |

## 模块关系

```mermaid
flowchart LR
    subgraph session["bc-session"]
        PREFS["prefs.rs<br/>EditorFont::DEFAULT_FAMILY"]
    end
    subgraph gui["bc-gui"]
        LIB["lib.rs:91<br/>fonts::prefetch"]
        APP["app.rs:303 fonts::install<br/>app.rs:358 fonts::set_editor_family"]
        SET["settings.rs<br/>settings.txt editor.font.family"]
        FONTS["chrome/fonts.rs<br/>FontPlan / load / editor_fit / editor_cjk_tweak"]
        CAT["chrome/font_catalog.rs<br/>scan / find / face_index"]
        OPT["dialogs/options.rs:300<br/>Editor font 下拉框"]
        RENDER["text/render.rs:396<br/>galley 画在行顶 +2"]
    end
    subgraph egui_crate["epaint 0.37"]
        TL["text_layout.rs:1100<br/>基线 = font_face_ascent + ..."]
        FF["font_face.rs:607<br/>y_offset 只影响绘制"]
    end
    LIB --> SET
    LIB --> FONTS
    APP --> FONTS
    FONTS --> PREFS
    FONTS --> CAT
    OPT --> CAT
    FONTS -- "ctx.set_fonts" --> egui_crate
    RENDER --> TL
    TL --> FF
```

## 主路径：macOS 冷启动，默认字体（Menlo）

### 总览（时序）

```mermaid
sequenceDiagram
    participant Main as lib.rs run
    participant BG as 线程 matcha-fonts
    participant Plan as FontPlan
    participant Cat as font_catalog
    participant Load as fonts::load
    participant UI as app.rs 建窗回调
    participant Egui as egui Context

    Main->>BG: prefetch(settings::load().editor_font.family)  lib.rs:91 / fonts.rs:192
    BG->>Plan: FontPlan::platform()  fonts.rs:90
    Plan->>Plan: macos()  fonts.rs:69
    Plan->>Cat: macos_cjk → face_index(PingFang.ttc, "PingFang SC", 400)  fonts.rs:142 / font_catalog.rs:90
    Cat-->>Plan: 成员号 3
    BG->>BG: system_message_font() = None  fonts.rs:271
    BG->>BG: BASE = (plan, None)  fonts.rs:215
    BG->>Plan: with_editor_family("Menlo")  fonts.rs:101
    Plan-->>BG: 等于 DEFAULT_FAMILY 且 Menlo.ttc 存在 → 原样返回
    BG->>Load: definitions(plan) → load(plan)  fonts.rs:221 / :291
    Load-->>BG: FontDefinitions
    UI->>BG: install: PREFETCH.take().join()  fonts.rs:236
    UI->>Egui: ctx.set_fonts(definitions)  fonts.rs:256
    UI->>Egui: set_sizes(UI_SIZE = 13)  fonts.rs:547
```

### 逐跳说明

| # | 位置 | 传了什么 / 状态怎么变 |
|---|---|---|
| 1 | `crates/bc-gui/src/lib.rs:91` | 读 `settings.txt`（mac 上在 `~/.config/Matcha/settings.txt`，`settings.rs:32` 经 `bc_formats::registry::user_formats_dir`）拿到族名；没有设置文件时是 `Prefs::default()` 的 `DEFAULT_FAMILY` = `"Menlo"`。调用 `prefetch(family)`。 |
| 2 | `fonts.rs:192–:199` | 起后台线程 `matcha-fonts` 跑 `resolve(&family)`，`JoinHandle` 存进静态 `PREFETCH`。 |
| 3 | `fonts.rs:202` → `:90` → `:69` | `FontPlan::platform()` 在 `cfg!(target_os = "macos")` 时调 `macos()`：`ui = ui_bold = /System/Library/Fonts/SFNS.ttf`，`ui_variable = true`；`editor = Menlo.ttc`/0，`editor_bold = Menlo.ttc`/1；`(cjk, cjk_index) = macos_cjk()`。 |
| 4 | `fonts.rs:142–:170` | 列 `/System/Library/AssetsV2` 下名字以 `com_apple_MobileAsset_Font` 开头的目录，**按名字倒序**（Font8 先于 Font7，`:155`）；每个 `*.asset/AssetData/PingFang.ttc` 用 `face_index(path, "PingFang SC", 400)` 找成员；都找不到时退到 `Hiragino Sans GB.ttc`/0（`:165`），再退到 `STHeiti Light.ttc`/1（`:169`）。 |
| 5 | `font_catalog.rs:90–:99` | `read_faces` 读 TTC 头和每个成员的 `name` / `OS/2` 表，筛族名匹配且非斜体的成员，取字重最接近 400 的，返回成员号（本机 3）。 |
| 6 | `fonts.rs:204–:215` | `system_message_font()` 在非 Windows 上返回 `None`（`:271`），所以计划不改；`BASE` 存 `(plan, None)`，供以后 `set_editor_family` 复用。 |
| 7 | `fonts.rs:101–:118` | `with_editor_family("Menlo")`：等于 `DEFAULT_FAMILY` 且 `self.editor.is_file()` → 原样返回，**不触发字体目录扫描**。族名是别的时调用 `font_catalog::find`（`font_catalog.rs:84`），它会同步等待扫描完成（`get()`，`:74`）。 |
| 8 | `fonts.rs:291–:319` | `load`：对 `entries()`（`:120`）里的 5 个槽位 `std::fs::read` 整个文件，建 `FontData { index, tweak }`。`ui_variable` 时给两个界面槽设 `coords = [opsz 17, wght 400/600]`（`:307–:315`）。读失败的路径记入 `missing`。 |
| 9 | `fonts.rs:321–:334` | `editor_fit(&EDITOR_FONT)` 算出 `(factor, offset)`；Menlo 实测为 `(-0.1431, -0.8333)`。**同一组值**加到编辑器常规和粗体两个槽的 tweak 上。 |
| 10 | `fonts.rs:335–:353` | 复制中文槽（共享字节）为 `matcha-editor-cjk`，用 `editor_cjk_tweak` 算缩放与基线对齐，再把第 9 步的上移量换算后叠加（`factor / scale`，`offset` 原样）。苹方实测 `scale = 0.9427`、`y_offset_factor = -0.1445`、`y_offset = -0.8333`。 |
| 11 | `fonts.rs:355–:410` | 组装字体族：`Proportional = [界面常规, 界面粗体, 中文, 内置…]`；`Monospace = [编辑器常规, 编辑器中文, 内置 Hack…]`；`matcha-strong = [界面粗体] + Proportional`；`matcha-editor-bold = [编辑器粗体] + Monospace`。 |
| 12 | `fonts.rs:412–:419` | 有缺失文件时 stderr 打印一次 `matcha: system font fallback for N missing file(s): …`。 |
| 13 | `crates/bc-gui/src/app.rs:303` → `fonts.rs:236–:262` | UI 线程 `install`：取出 `PREFETCH` 并 `join`（没有预取时当场 `resolve`）；`MATCHA_PERF` 打开时打印 `matcha.font: no system message font; using the platform plan`；`ctx.set_fonts`；`set_sizes(13)`。 |

### 细节：`load()` 内部流程

```mermaid
flowchart TD
    A["entries: 5 个槽位 路径+成员号"] --> B{"fs::read 成功?"}
    B -- 否 --> M["记入 missing<br/>该槽位不进任何族"]
    B -- 是 --> C["FontData index=成员号"]
    C --> D{"槽位=编辑器粗体<br/>且 editor_bold_wght?"}
    D -- 是 --> D1["coords wght 700"]
    C --> E{"槽位=界面<br/>且 ui_variable?"}
    E -- 是 --> E1["coords opsz 17 + wght 400 或 600"]
    C --> F["editor_fit 编辑器常规"]
    F --> G{"返回 Some?"}
    G -- 是 --> G1["常规 + 粗体 tweak 叠加 factor/offset"]
    G -- 否 --> H
    G1 --> H["复制中文槽为 matcha-editor-cjk"]
    H --> I["editor_cjk_tweak: scale 与基线对齐"]
    I --> J["叠加同一上移量 factor/scale, offset"]
    J --> K["组装 Proportional / Monospace / matcha-strong / matcha-editor-bold"]
    M --> K
```

### 细节：编辑器一行的纵向坐标（10 pt = 13.333 px，行高 15 px）

```mermaid
flowchart TD
    R0["行顶 y=0"] --> O["绘制起点 y=2<br/>render.rs:396"]
    O --> BL0["修复前 Menlo 基线<br/>2 + 0.928×13.333 = 14.38"]
    BL0 --> G0["修复前 g 下沿 14.38 + 2.86 = 17.24<br/>超出行底 15，被下一行背景盖住"]
    O --> BL1["修复后基线 14.38 − 2.74 = 11.63<br/>上移 = −0.1431×13.333 − 0.833"]
    BL1 --> G1["g 下沿 11.63 + 2.86 = 14.50<br/>离行底 0.5"]
    BL1 --> C1["大写字母顶 11.63 − 9.72 = 1.91"]
    BL1 --> Z1["中 墨迹 顶 1.31 底 12.98<br/>苹方 12.57 px = 13.333 × 0.9427"]
```

`fit_offset` 的公式（`fonts.rs:457–:466`），字号为 `s`、额外行高 `extra = 15 − EDITOR_SIZE = 1.667`：

- 下沿 = `EDITOR_TEXT_TOP + (ascent + descent) × s`；行底 = `s + extra`。
- 在默认字号下超出（`overflow > 0`）才处理；`factor = min(0, 1 − ascent − descent)`，`offset = extra − EDITOR_TEXT_TOP − EDITOR_FIT_MARGIN = −0.833`。
- 代入得：修正后下沿 = `s + extra − 0.5`，**对任何字号都等于行底 − 0.5 px**。
- Consolas（ascent 约 0.743，下伸约 0.21，**估算值**）：`2 + 0.953 × 13.333 − 15 ≈ −0.29 < 0` → 不处理。临界点是 `ascent + 下伸 ≤ 0.975 em`。

## 分支：Options 里换编辑器字体

```mermaid
sequenceDiagram
    participant Opt as dialogs/options.rs
    participant Cat as font_catalog
    participant App as app.rs:358
    participant F as fonts.rs

    Opt->>Cat: warm() 后台扫描  options.rs:88
    Opt->>Cat: ready() 不阻塞取列表  options.rs:300
    Note over Opt: 当前族名不在列表里时插到最前
    Opt->>App: OK/Apply 族名改变
    App->>F: set_editor_family(ctx, family)  fonts.rs:229
    F->>F: BASE 取启动时的计划，没有则 FontPlan::platform()
    F->>Cat: with_editor_family → find(family)
    Cat-->>F: Family 常规 / 粗体 / 可变字重
    F->>F: load → editor_fit 按新字体重新计算
    F->>App: ctx.set_fonts
```

- 找不到族名（如 mac 上存着 `Consolas`）：`with_editor_family` 保持计划里的编辑器字体（Menlo），显示正常，下拉框仍显示那个名字。
- 新字体只有可变字重、没有粗体面：粗体槽 = 同一文件 + `wght 700`（`fonts.rs:110–:115`、`:303–:306`）。
- `editor_fit` 针对每个新字体重算：新字体放得下就不上移。

## 分支：扫描器怎么判断“等宽字体族”

`scan`（`font_catalog.rs:130`）→ 每个文件 `read_faces`（`:195`）→ `read_face`（`:214`）：

1. 族名：`family_name`（`font_catalog.rs:261`），候选记录优先级 `rank = (是否 legacy id 1) × 4 + platform_rank`（`:313`）；`platform_rank`：Windows en-US 0、其他 Windows 1、Unicode 平台 2、Mac Roman 英文 3（`:283`）。所以 typographic family（id 16）总比 legacy family（id 1）优先，同类中 Windows 记录优先。
2. 等宽：`OS/2` PANOSE 是“拉丁文本 + 等宽”（`:237`），或 `post.isFixedPitch ≠ 0`（`:242`）。
3. 组族（`families`，`:155`）：只要等宽、且族名不以 `.` 开头（`:160`）；常规面要求字重 300–500，粗体取 ≥600 中最接近 700 的。

本机 mac 扫描结果：`Andale Mono`、`Courier New`（有粗体）、`GB18030 Bitmap`、`Menlo`（有粗体）、`PT Mono`（有粗体）。**Monaco / Courier 不在**：族名能读到，但两项等宽标记都没设。

## 失败路径：修复前 mac 上发生了什么（用于理解症状）

1. `FontPlan::from_dir(windows_font_dir())`：没有 `WINDIR` → `C:\Windows\Fonts\…`。
2. `load` 里 5 个 `fs::read` 全失败 → `FontDefinitions::default()`：`Proportional = [Ubuntu-Light, …]`、`Monospace = [Hack, Ubuntu-Light, …]`，没有中文字形 → 方框（截图里的 `□`）。
3. 没有 `matcha-editor-cjk`，没有 `editor_fit`；Hack 与 Menlo 同源（度量都是 0.928 / 0.236），基线 14.38、`g` 下沿 17.24 → 截图里的 `Graoh`。
4. stderr 有一行 `matcha: system font fallback for 5 missing file(s): C:\Windows\Fonts\segoeui.ttf, …`（只打印一次）——**这是判断“没加载系统字体”最直接的证据**。

## 不变量

1. **编辑器常规与粗体的上移量必须相同**（`fonts.rs:327–:333` 用同一组值）。否则关键字粗体与正文不在一条基线上。
2. **编辑器中文回退必须叠加同一上移量**（`:345–:348`，`factor` 要除以自己的 `scale`，因为 epaint 把 `y_offset_factor` 乘的是 `字号 × scale`，见 `epaint font_face.rs:607`）。否则中文比英文低约 2.7 px。
3. **`EDITOR_TEXT_TOP`（`fonts.rs:433`）必须等于 `text/render.rs:396`、`:420` 里的 `2.0`；行高公式必须是 `字号 + (EDITOR_LINE_HEIGHT − EDITOR_SIZE)`（`text/view.rs:2390`）。** 这是重复写的常量，没有编译期关联。有人改了渲染内边距或行高而没改这里，`editor_fit` 会悄悄算错（下伸部又被切，或上移过多）。
4. **tweak 只影响绘制**：光标、选区、命中测试仍按未上移的 galley 算。所以上移量不能大到让字形明显偏离选区框；目前 Menlo 2.74 px，在行内。
5. **`DEFAULT_FAMILY` 要和计划里的编辑器文件一致**（Windows Consolas ↔ `consola.ttf`，macOS Menlo ↔ `Menlo.ttc`）。不一致时每次启动都会在 `with_editor_family` 里走 `font_catalog::find` 并同步等待全盘扫描（发生在后台线程 `matcha-fonts`，但会推迟字体就绪）。
6. **槽位缺失必须安全**：任何文件读不到，该键不进字体族，后面依赖它的步骤都以 `if let Some` 跳过（测试 `missing_font_paths_are_safe_and_order_is_stable`，`fonts.rs:574`）。
7. **苹方的成员号按名称查，不写死**：`face_index` 找不到 `PingFang SC` 时走回退，不会装错成繁体或别的字重。

## 待决与未验证

均来自交接卡 [2026-12-11-macos-system-fonts-cjk-editor-fit](../handoffs/2026-12-11-macos-system-fonts-cjk-editor-fit.md)：

- **待拍板**：是否推送 `c35f195`（建议先在 Windows 验证）；Monaco / Courier 是否列出；Linux 是否支持；mac 编辑器默认 Menlo 还是 SF Mono。
- **未验证**：Windows 上 `editor_fit` / 1.2 倍下限不生效、雅黑 UI 成员号挪位后不变（假设 1）；mac 上表格 / 十六进制 / 合并视图在上移后的观感（假设 2）；大字号中文不顶出行（假设 3）；Retina 实机窗口观感（假设 4）；其他 macOS 版本的苹方路径（假设 5）。
- **已验证**：启动耗时（假设 6，debug 版 `fonts:load-files took 38.4ms`，在后台线程，不阻塞）。

## 怎么亲眼看到它工作

**看实际加载了什么（最快）**

```sh
cd /tmp && (MATCHA_PERF=1 /Users/sun/Documents/GitHub/Matcha/target/debug/matcha > /tmp/perf.log 2>&1 & pid=$!; for i in 1 2 3 4 5 6; do /bin/sleep 1; done; kill $pid); grep -i font /tmp/perf.log
```

预期（mac，2026-12-11 实测）：

```
[table-perf] t=     10.4ms fonts:system-query took 0.0ms
[table-perf] t=     49.6ms fonts:load-files took 38.4ms
[table-perf] t=    732.0ms fonts:resolved took 0.0ms
matcha.font: no system message font; using the platform plan
[table-perf] t=    732.0ms app:fonts-installed
```

如果看到 `matcha: system font fallback for N missing file(s): …`，说明有槽位文件没找到——先看列出的路径。（macOS 没有 `timeout` 命令，所以用后台进程 + `kill`。）

**跑测试**

```sh
cargo test -p bc-gui --lib chrome::font
```

预期 `test result: ok. 8 passed`。mac 上包含 `macos_plan_uses_installed_system_faces`（检查 5 个文件存在、`中文汉字` 在两个族里都有字形、Menlo 被上移）和 `macos_catalog_lists_menlo_and_hides_dot_families`。

**看像素**：快照模式，在仓库根目录用自带语料：

```sh
cd /Users/sun/Documents/GitHub/Matcha && target/debug/matcha --snapshot=text-basic --snapshot-out=/tmp/text.png
```

预期 stdout：`snapshot.saved=/tmp/text.png size=2768x1922 ready=true quiet_frames=2`。想用自己的中英混排文本：建临时目录，复刻 `tools/visual/corpus/text-basic-left.txt` / `-right.txt` 两个相对路径写入文本，从临时目录运行同一命令（见交接卡“逐步复现”第 9 步）。其他视图换 `hex-basic`、`table-basic`、`merge-basic`。放大看：`sips -c 200 1000 --cropOffset 180 0 /tmp/text.png --out /tmp/crop.png && sips -Z 2000 /tmp/crop.png --out /tmp/crop2.png`。

**打印 tweak 实际值**：在 `fonts.rs` 末尾临时加测试，`load(&FontPlan::macos())` 后打印 `font_data[k].index / tweak.scale / tweak.y_offset_factor / tweak.y_offset / tweak.coords`，`cargo test -p bc-gui --lib <名字> -- --nocapture`；跑完还原。2026-12-11 的输出见交接卡“怎么验证的”。

**断点**（`rust-lldb target/debug/matcha` 或 IDE）：

| 断点 | 条件 | 看什么 |
|---|---|---|
| `fonts.rs:159`（`face_index` 返回处） | 无 | 苹方路径和成员号 |
| `fonts.rs:326`（`if let Some((factor, offset)) = fit`） | 无 | `fit` 的值；换字体后再次命中（`set_editor_family`） |
| `fonts.rs:345`（CJK 叠加上移） | 无 | `data.tweak.scale` |
| `fonts.rs:106`（`with_editor_family` 进入扫描） | `family != "Menlo"` | 是否走了全盘扫描 |
| `epaint-0.37.0/src/text/font_face.rs:607` | 字号 13.33 | `y_offset_in_points`：Menlo 约 −2.74 |

## 相关文档

- 功能文档：[gui-shell.md](../features/gui-shell.md)（字体来源分平台说明）、[text-compare.md](../features/text-compare.md)（编辑器字体、下伸部、中文对齐）
- crate 说明：[crates/bc-gui/README.md](../../crates/bc-gui/README.md)（字体一行）

## 相关交接卡

- 2026-12-11 [macos-system-fonts-cjk-editor-fit](../handoffs/2026-12-11-macos-system-fonts-cjk-editor-fit.md)：mac 上改用 SF Pro / Menlo / 苹方，加 `editor_fit` 与中文墨迹下限，扫描器支持 mac 目录与 Mac Roman 名称记录。
