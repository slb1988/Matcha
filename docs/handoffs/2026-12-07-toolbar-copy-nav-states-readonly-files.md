---
date: 2026-12-07
project: Matcha（D:\Github\Matcha，Rust workspace，主程序 apps/bcompare → matcha.exe）
system: bc-gui 工具栏与图标（crates/bc-gui/src/chrome/{icons,toolbar}.rs）、各比较视图的工具栏可用状态（text/table/hex/dir_view/merge/table_merge）、只读属性文件的编辑与保存（crates/bc-gui/src/readonly_save.rs）
type: 新功能
map: docs/maps/toolbar-command-states.md
---
# 工具栏 Copy / Next / Prev 的两态图标、各视图可用判定，以及只读属性文件可覆盖复制、保存时确认

## 摘要

**做了什么**

我原本要的（第一轮原话，附三张截图：Matcha 工具栏、Beyond Compare 工具栏、BC 的灰色 Copy 按钮）：

> 这个图标没有 [BC] 设计的简洁清晰，另外 Copy 是有两个形态的 [灰色 ⇨] 如果执行没有效果就灰色，点击类似无效果，如果是有作用的，就黄色 这种有亮色的效果 Next Section 也是类似的道理，设计下优化方案

先出方案后，我对两个问题的回答：

> 1 可以，2一起改，他们应该是通用的

（问题 1 = Copy 箭头随活动窗格换方向；问题 2 = 只改文本比较还是所有视图一起改。）

做完后我在真实窗口里发现问题，第四轮原话：

> Copy 怎么是一直 disable的状态，选中内容应该允许复制到另外一边， 你的Copy是不是理解错了，是左右栏，内容的覆盖复制，不是复制到剪切板

之后 AI 用选择题问"目标侧只读时 Copy 该怎么办"，我选了 **Allow copy, warn on save (Recommended)**。

最后交付了三个本地提交（都在 master，未 push）：

| 提交 | 内容 |
|---|---|
| `f133940` feat(gui): amber block-arrow Copy/Next/Prev icons that grey out when they would do nothing | 新图标 + 通用禁用画法 + 六个视图的可用判定 |
| `b5b9cdc` fix(hex): toolbar Copy copies the selection to the other side, not the clipboard | 修正第一次提交里对 Hex Copy 的误解 |
| `3052792` feat(gui): read-only files stay editable; saving asks before clearing the attribute | 只读属性不再阻止编辑，保存时确认 |

逐个文件（行号为 `3052792` 之后的现状）：

- `crates/bc-gui/src/chrome/icons.rs`
  - 新增 `paint_state(painter, rect, icon, enabled)`（:159）：`enabled=false` 时先照常 `paint`，再用 `ctx.graphics_mut` 把这次新增的形状逐个改色（`disable_shape` :196）：线条一律变灰墨 `DISABLED_INK`，填充按亮度分流（`disabled_fill` :175，亮度 ≥ 0.65 → 纸面色 `DISABLED_PAPER`，否则 → 灰墨）。为什么：原来工具栏禁用只是把彩色图标调成 35% 透明，黄色变淡黄，看起来像"浅色但能点"。
  - 新增 `block_arrow`（:841）：琥珀实心 `AMBER` + 深琥珀描边 `AMBER_EDGE`（:149-150）的粗块箭头，顶点吸附像素中心。`Icon::Next/Prev`（:423）画竖向，`Icon::ArrowLeft/ArrowRight`（:427）画横向。为什么：原 Next/Prev 是 2px 细黄线 + 一笔无意义的深色斜线，原 Copy 是白框里一根细黄线，16px 下看不出含义。
  - `Icon::Copy`（:404）改画成"两张错位叠放的纸"（剪贴板复制图标）。**这是基于后来被证明是错的判断做的**（见"不一致的地方"），现在没有任何工具栏用它，只出现在图标目录里。
  - 新增两个测试（:1010、:1024）。
- `crates/bc-gui/src/chrome/toolbar.rs:208`：去掉 `painter.set_opacity(0.35)`，改调 `icons::paint_state(..., item.enabled)`。
- `crates/bc-gui/src/snapshot.rs`：图标目录场景的"禁用"列改用 `paint_state`；合成工具栏里的 Copy 改用 `Icon::ArrowRight`。
- `crates/bc-engine-text/src/map.rs:303/:319`：`TextMap::next_difference / prev_difference` 由从头线性 `find` 改成 `partition_point` 二分定位起点再向后/向前找。为什么：工具栏现在每帧算两次可用状态。
- `crates/bc-gui/src/text/view.rs`
  - `navigate` 拆出 `nav_target(next, edge) -> Option<usize>`（:658），命令和工具栏共用；`can_copy_to_other`（:684）；`tool_enabled(id)`（:1945）；工具栏 Copy 图标随 `self.active` 选左右箭头（:1736），`enabled: self.tool_enabled(id)`（:1773）。
  - 第三个提交：`FileInfo::read_only_attr`（:116）记录文件只读属性；`load()`（:3111/:3120）不再把属性写进 `content.read_only`；`save()`（:964/:968）遇到只读属性先置 `readonly_save = Some(s)` 并返回 `Ok(false)`；`dialogs()`（:2824）里弹确认框；信息栏标签分成 "Editing disabled" / "Read-only"（:2481 附近）；File properties 勾选框改名 "Disable editing"（:2606）。
- `crates/bc-gui/src/merge/view.rs:711`：新增 `change_target(forward)`，命令（:700）与工具栏（:1342）共用；Next/Prev Change 的 enabled 由"有任何改动"改成"有目标"。
- `crates/bc-gui/src/table_merge/view.rs:903`：工具栏 `can_go` 闭包（本 sheet 有下一个/上一个改动区段，或其它 sheet 有改动，或 Wrap around 可回绕）。
- `crates/bc-gui/src/table/commands.rs`：`can_navigate_rows`（:332）、`can_copy_cells`（:351，大选区最多抽查 4096 个差异行 :374）；`save()`（:1175/:1182）只读确认；`dialogs()`（:1842）确认框。`table/chrome_ui.rs`：Copy 图标随 `grid.active`（:512），enabled 映射（:555），信息栏状态文字 `lock`（:689）。`table/view.rs`：`FileInfo::read_only_attr`（:110）、`readonly_save`（:149），打开时写属性不写 `readonly`（:269）。
- `crates/bc-gui/src/hex/view.rs`：`difference_target(forward)`（:828）命令与工具栏共用；工具栏 Copy 的 action 由 `edit.copy`（剪贴板）改为 `edit.copy-other`（:1198/:1241/:1268，调用已有的 `copy_to_other_side` :1107）；`save_side`（:1137）只读确认；`modal_dialogs`（:1639/:1645）确认框；`readonly_save`（:180）。
- `crates/bc-gui/src/dir_view.rs:4661`：文件夹 Copy 仅当有选中条目时可用；只选了右侧条目时箭头向左，否则向右。
- 新文件 `crates/bc-gui/src/readonly_save.rs`：`has_attribute`（:17）、`clear_attribute`（:22）、`confirm` 弹框（:33）、测试（:53）。`lib.rs` 注册模块。
- 测试：`text/view_tests.rs:3316`、`:3358`；`table/navigation_tests.rs:451`；`table/tests.rs:690`；`hex/view_tests.rs:1426`、`:1477`。
- 文档：`docs/features/gui-shell.md`（工具栏两态一节、代码地图一行）、`docs/features/text-compare.md`（"只读属性文件"一节，改写行号栏箭头灰色的原因）、`CHANGELOGS.md`（2026-12-07 三条）。
- AI 记忆：`C:\Users\admin\.claude\projects\D--Github-Matcha\memory\toolbar-states-generic.md`（+ MEMORY.md 一行）。

和我原本要的不一致的地方：

1. **第一次交付时 Hex 的 Copy 被当成"复制到剪贴板"**，还专门把 `Icon::Copy` 重画成剪贴板图标。原因：AI 只看了 Hex 工具栏的 `"edit.copy"` 分支（把选中字节以十六进制文本放进 `pending_copy_text`），没搜到同一文件里已有 `copy_to_other_side`（Ctrl+R）。我指出后改正（`b5b9cdc`）。剪贴板图标留在 `Icon::Copy` 里没删，现在没人用。
2. **第一次交付后，文本比较里我看到的 Copy "一直是灰色"**。根因不是 Copy 判定写错，而是只读：P4V 历史版本对比的两侧临时文件带只读属性，Matcha 加载时把属性当成"禁止编辑"。这是改动前就有的规则（`docs/features/text-compare.md` 原文："目标侧只读——加载时读取文件只读属性（如 Perforce 未 checkout 的文件、p4 打印到临时目录的历史版本）"），工具栏只是把它显示了出来。按我的选择改为"允许改、保存时确认"（`3052792`）。
3. **"允许改"范围比选项文字宽**：选项写的是 "Copy and gutter arrows still work on a read-only side"，实现里键入也放开了（因为阻止编辑的是同一个 `content.read_only` 标志，见"替我做的决定"第 13 条）。

**三条结论**

1. 工具栏按钮的可用状态**每帧**由视图算出、和命令共用同一个"目标计算"函数（文本 `nav_target` / `can_copy_to_other`，Hex `difference_target`，合并 `change_target`，表格 `can_navigate_rows` / `can_copy_cells`）。改命令语义时只改这一个函数，工具栏自动跟上；如果有人在命令里加了新条件却没放进这个函数，就会出现"按钮亮着点了没用"或反过来。
2. **"只读"现在是两个概念**：文件只读属性（`read_only_attr`，只影响保存：弹框确认后清属性再写）和 Disable editing（`TextContent::read_only` / 表格 `FileInfo::readonly` / `HexContent::read_only()`，阻止一切编辑，Copy 灰色）。排查"Copy 为什么是灰的"先看信息栏写的是 **Editing disabled** 还是 **Read-only**。
3. 坏消息 / 没覆盖到的：菜单和快捷键**没有**跟着禁用（Ctrl+N 到头仍弹 "Difference not found."，这是有意的）；**Save As / Save Target 到一个只读文件不会弹确认**，会直接报系统错误；Hex 在确认保存后**不会**继续原来的关闭操作；这些改动**都没在真实窗口里点过**，只有无头测试和截图。

**需要我拍板的事**

1. **Save As / Save Target 选中一个带只读属性的已有文件时要不要也弹确认？**
   - 选项：A 也弹同一个确认框；B 保持现状（系统错误 "Access is denied" 之类写进状态栏）。
   - 推荐 A：规则一致，用户不会遇到"Save 会问、Save As 直接失败"的落差。代价：要改三个视图的 Save As 路径（文本 `view.rs:2808` 一带的 `save_to`，表格 `save_to`，Hex `save_side_as` :572）。
   - 不决定：只影响"另存到只读文件"这个少见场景，不卡其它事。
2. **Hex 确认保存后要不要接着执行原来的关闭/退出？**
   - 选项：A 像文本/表格一样续上；B 保持现状（需要再点一次关闭）。
   - 推荐 A，但优先级低。Hex 的关闭确认流程（`exit_confirm`）结构和文本不同，要单独接。
3. **菜单项（Copy to Left/Right、Next/Previous Difference Section 等）要不要也按同样规则禁用？**
   - 选项：A 保持可用（现状），到头时由 "Difference not found." 面板反馈；B 与工具栏一起禁用。
   - 推荐 A：键盘用户保留反馈；工具栏是视觉提示。不决定不卡任何事。
4. **开启 Ignore Unimportant 时，光标在"次要差异"区块里，工具栏 Copy 是亮的，但行号栏箭头是隐藏的**，两者不一致。
   - 选项：A 保持（Copy 确实会改内容，亮着合理）；B 跟箭头一致（变灰）。
   - 推荐 A，但请确认。
5. **`Icon::Copy` 的剪贴板图标和早就没人用的 `Icon::CopyLeft/CopyRight` 要不要删？**
   - 推荐删或留都可，删要同步 `Icon::ALL` 数组长度和 `every_catalog_icon_has_a_label` 里的 40。
6. **是否 push 三个提交。** AGENTS.md 规定 push 需你确认。

**你替我做了、但我没要求的决定**

1. **图标的"字形"与"语义"分开**：Copy 不新增图标变体，直接用 `Icon::ArrowLeft/ArrowRight`（这两个原本就是合并视图 Take Left/Right 的块箭头）。为什么：`icons.rs` 的测试 `each_icon_emits_distinct_vector_geometry_without_text_placeholders` 要求每个图标几何不同，新增"Copy 向右"会和 `ArrowRight` 完全相同而失败。放弃的备选：新增 `CopyToLeft` 变体、给 Copy 加"源侧竖条"做区分。改回去的代价：小。副作用：合并视图的 Take Left/Right 也被换成新琥珀色样式（你没要求）。
2. **禁用画法做成通用后处理，而不是每个图标两套颜色**：`paint_state` 在 egui 的绘制列表上改色（`mutate_shape`）。放弃：(a) egui 自带 `Painter::set_fade_to_color`（内部 `tint_shape_towards` 只是向某色混合，不是统一灰），(b) 给 600 行图标代码逐个改成调色板参数（改动面太大）。代价：依赖 egui 的 `GraphicLayers::entry / PaintList::next_idx / mutate_shape` 这几个公开 API，升级 egui 时要留意。
3. **亮度阈值 0.65 和颜色值**：`DISABLED_INK (A9,AF,B7)`、`DISABLED_PAPER (F7,F8,F9)`、`AMBER (242,194,64)`、`AMBER_EDGE (168,118,18)`。阈值的依据：图标里黄色亮度约 0.77 应变纸面，`PALE_BLUE` 约 0.60、`GREY` 约 0.41 是线/箭头头部应变灰墨。
4. **所有工具栏图标的禁用外观都换了**（不只 Copy/Next/Prev），比如文件夹视图的 Stop。
5. **Wrap around 开启时 Next/Prev 只要有任何差异就不变灰**（因为点了会回绕）。代价：只有一个差异区块且光标就在里面时，点 Next 只是跳回区块首行，几乎"无效果"却是亮的。
6. **菜单与快捷键不禁用**（见拍板第 3 条）。
7. **表格 Copy 大选区抽查上限 4096 个差异行**，超过即视为可用。为什么：每帧都要算，全选百万行的表不能每帧全扫。
8. **表格 Copy 判定按"源行号区间 [lo, hi] 内的差异行"**，没有按当前过滤器下实际显示的行（`selection()` 会分配整份行列表，每帧调用太贵）。代价：Show Same 过滤下选区跨过被隐藏的差异行时，Copy 可能亮着但点了无效果。
9. **文件夹 Copy**：有选中条目就可用（不看是否在扫描中、不看两侧文件是否相同）；混选两侧时箭头默认向右（方向由弹出的范围对话框定）。
10. **文本 `TextMap::next/prev_difference` 改二分**（引擎 crate，你没提）。
11. **文档放在 `gui-shell.md` 一处写全各视图规则**，没有分散写进每个视图的 feature 文档（AGENTS.md 的"分工不双写"）。
12. **Hex 工具栏 Copy 可用条件 = 活动侧有非空选区 + 目标侧 `ensure_writable()` 通过**（大文件 mmap 只读也算不可写），不检查选中字节是否和对侧已相同（逐字节比较每帧太贵）。
13. **只读属性不阻止键入**（不只 Copy 和箭头）：把"属性"从 `content.read_only` 里拆出去后，所有编辑入口自然放开。为什么：只放开 Copy 而禁止键入，保存时又要确认，行为不自洽。代价：如果你只想放开 Copy，需要再加一个标志区分入口。
14. **信息栏标签改名**："Disable editing" 生效时显示 **Editing disabled**（之前一律叫 Read-only）；File properties 的勾选框从 "Read-only" 改名为 "Disable editing"（与 Session Settings 同名）。
15. **确认框文案**：标题 "Save over a read-only file?"，按钮 "Cancel" / "Clear Read-only and Save"（Enter = 后者，Esc = Cancel）。Cancel 时连带取消"保存后关闭/重载"的待办（`pending = None`）。
16. **清除属性的写法**：`Permissions::set_readonly(false)`，并 `#[allow(clippy::permissions_set_readonly_false)]`（这个 lint 在 Unix 上提醒会变成所有人可写；Windows 上只是清属性）。
17. **保存后刷新 `read_only_attr`**（文本 `save_to` :956，表格 `save` :1187），这样信息栏的 Read-only 标签在保存后消失。
18. **把一条偏好写进了 AI 记忆**（toolbar-states-generic.md）："工具栏/外框改动六个视图一起改"。

**尚未验证的假设**

1. **真实窗口里的点击与外观**：AI 只跑了无头 egui 测试和 `--snapshot` 截图。验证：`powershell -ExecutionPolicy Bypass -File tools/dev-build.ps1` 后用 P4V 打开一个历史版本对比，选中几行 → 工具栏 Copy 应为琥珀色 → 点击 → 对侧被覆盖 → Ctrl+S → 弹 "Save over a read-only file?" → Enter → 状态栏 "Saved <路径>"。
2. **"P4V 把历史版本临时文件写成只读"是推断**：`recent.txt` 里的路径都是 `...\Temp\p4v\...#50.py` 形式，但文件已被删除，`attrib` 没跑成（输出全是 `missing:`）。不成立会怎样：那你看到的"一直灰"另有原因，比如"Disable editing"被勾上了。验证：下次打开 P4V 对比时，看信息栏是否出现 **Read-only**，或在 Git Bash 里 `attrib "<临时文件路径>"` 看有没有 `R`。
3. **高 DPI（缩放 125%/150%）下块箭头是否仍清晰**：截图是 1280×800、缩放 1.0。`round_to_pixel_center` 理论上按物理像素吸附。验证：Windows 显示缩放调到 150% 后看工具栏。
4. **在整体被淡化的 UI 里（例如弹框打开、底层 UI 半透明）禁用图标是否仍正确**：`paint_state` 会把颜色覆盖成不透明的灰，可能把 painter 已经施加的透明度"覆盖掉"。验证：开一个模态框，看背后工具栏里灰图标是否比其它元素更"实"。
5. **文本合并、表格合并、文件夹视图的工具栏状态没有专门的单元测试，也没截图**；只有编译通过 + 原有测试通过。验证：分别打开这三个视图看按钮状态。
6. **每帧计算的开销**：文本 `nav_target` 在 Wrap around 打开且无目标时会走 `first_difference`（线性扫 `self.sections`）；表格 `can_copy_cells` 每帧分配一个列向量。没测过大文件。验证：`docs/` 里有 perf 配方（AI 记忆 perf-measurement-recipe），或打开 100 MB 文本、开 Wrap around、观察 CPU。
7. **"Disable editing" 在保存的命名会话里不会被恢复**（从代码推断：`bc-session` 的 `SessionSpecs::read_only`（session.rs:138）存在，但 `bc-gui` 没有把它应用到文本视图）。这是改动前就有的情况，这次没碰。
8. **重载（Reload / 磁盘变化自动重载）后 Disable editing 会被重置为关**（从代码推断：`load()` 新建的 `TextContent` 默认 `read_only=false`）。改动前重载会按属性重新设置；现在属性不再进这个标志。

**下一步**

1. （可直接做）你在真实窗口里按"未验证 1"的步骤点一遍，顺带看"未验证 2"。
2. （等拍板）拍板 1–5。
3. （等拍板）push 三个提交。
4. （可直接做）如果拍板 1 选 A，再给 Save As 路径加确认。

## 怎么解决的

### 问题

- 要解决什么：工具栏 Copy / Next Section / Prev Section 图标不够清楚；按钮"点了无效果"时外观上看不出来。BC 的同类按钮有两种形态：可用是黄色实心，不可用是灰色空心。
- 难在哪里：
  1. 图标全是代码里用矢量拼的（`icons.rs` 注释："No reference-tool bitmap is embedded here"），不能贴图。
  2. "无效果"的判定在六个视图里各不相同，而且必须和命令真正执行时的判断一致，否则会出现"亮着却没效果"。
  3. 禁用外观要对所有图标都成立，不能只给 Copy 画一套灰色。
- 开始时的状态：`text/view.rs` 工具栏所有按钮写死 `enabled: true`；`toolbar.rs` 禁用时 `painter.set_opacity(0.35)`；文本 `navigate` 里把找目标和跳转写在一起，没法只问"有没有目标"。

### 解决过程（按实际顺序）

1. **定位**：搜 "Next Section" 找到 `icons.rs`（标签表）、`text/view.rs`（工具栏项列表）、`snapshot.rs`。读 `toolbar.rs` 发现两件事：工具栏组件早就支持 `enabled`（禁用时 `Sense::hover()` 不响应点击），只是文本视图从没传过 `false`；禁用画法是半透明。→ 判断：机制在，缺的是"判定"和"画法"。
2. **读命令实现找判定口径**：`navigate`（找下一个差异，找不到弹 "Difference not found."）、`copy_to`（`map.is_stale()` 报错、`ensure_writable` 报错、有选区复制选中行否则复制光标所在区块）、行号栏 `gutter_arrow` / `gutter_disabled`（已有一套"什么时候箭头灰"的规则）。→ 判断：工具栏 Copy 的规则应与 `copy_to` 的失败条件逐条对应。
3. **看其它视图**：搜 `Icon::Copy`、`Icon::Next` 的使用处，发现表格、Hex、文件夹、两个合并视图都用。Hex 的工具栏 Copy 分支是"复制到剪贴板"。→ **这里判断错了**：AI 认定 Hex 的 Copy 语义就是剪贴板，于是在方案里建议给它画剪贴板图标。当时没在 `hex/view.rs` 里搜 "Copy to Other"，其实就在同一文件（`copy_to_other_side`，菜单 Ctrl+R）。后来你指出才发现。
4. **出方案、问两个问题**，你回答"1 可以，2 一起改"。
5. **图标身份的两难**：想让 Copy 的箭头随活动窗格转向，自然想到新增 `CopyToLeft` 变体。但图标测试要求所有图标几何互不相同，而新块箭头和 `ArrowLeft/ArrowRight` 必然一样。→ 决定：图标按"字形"命名，Copy 直接用 `ArrowLeft/ArrowRight`。
6. **禁用画法的三种做法**：
   - 试想 egui 自带的 `Painter::set_fade_to_color`。查 egui 0.37 源码：`painter.rs:201 transform_shape` 调 `tint_shape_towards`，是向某色混合，不是统一成灰，否决。
   - 每个图标改成接收调色板：600 行代码，而且 Rust 里 `let BLUE = …` 会和同名常量撞成"模式匹配"，要整体改名，否决。
   - **最后**：画完后回头改刚画进去的形状。egui 的 `ctx.graphics_mut(|g| g.entry(layer))` 拿到这一层的 `PaintList`，`next_idx()` 前后两次取索引，中间这段就是这个图标画的；`mutate_shape` 逐个改色。规则：线条 → 灰墨；填充按亮度 → 纸面或灰墨。
7. **测试时预见到的坑**：`test_frame` 会先画一个面板背景，形状列表里不只有图标。→ 先跑一帧空帧记下形状数量，再画图标，`drain(..frame)` 去掉前面的部分（`icons.rs:1005`）。第一次跑就 4 个测试全过。
8. **每帧计算的性能**：`TextMap::next_difference` 是从第 0 个区块线性 `find`，每帧两次（Next 和 Prev）。区块按起始行有序（`rebuild_sections` 按行顺序 push），改成 `partition_point` 二分。
9. **各视图接线**：每个视图都先把"找目标"从命令里拆成只读函数，命令和工具栏都调它。一次编译通过。
10. **验证**：单元测试 → 全量测试 → dev-build → `--snapshot` 渲染 `text-basic` 和 `icon-catalog` 两个场景 → 用 PIL 放大 4 倍看箭头边缘。
11. **格式检查**：`rustfmt --check` 发现仓库里本来就有大量未格式化代码（别的会话留下的）。只修自己写的四处，不整文件格式化（AI 记忆里有"并发会话、不要整 crate fmt"的规则）。
12. **提交 `f133940`**，之后开始写交接卡，被你打断。
13. **你说"Copy 一直是灰的"**：
    - 先怀疑判定写错：写了一个临时探针测试，用真实的鼠标事件跑多帧。第一次拖选在一个只有 1 个字符的行里横向拖，起止都被夹到行尾，没形成选区（`sel=None`），这是探针写错了，不是代码错。改成纵向跨行拖，看到 `copy=true`。→ 结论：文本判定本身没错。
    - 再看 Hex：在 `hex/view.rs` 搜 "Copy to Other"，找到 `copy_to_other_side`。→ 确认第 3 步的误解，修正。
    - 再找"一直灰"的真正原因：只读。`load()` 里 `content.read_only = metadata.permissions().readonly()`；看 `%APPDATA%\Matcha\recent.txt` 最后五条，全是 P4V 临时目录下的 `#2` vs `#3` 形式（文件已删，属性没能直接核实）。`docs/features/text-compare.md` 也写明只读时行号栏箭头是灰的。→ 判断：两侧都只读，Copy 永远灰；这是既有规则，不是新 bug，但它确实挡住了你的工作流。
14. **问你只读时怎么办**，你选"允许复制、保存时确认"。
15. **实现**：把"文件属性"和"禁止编辑"拆开（文本/表格加 `read_only_attr`；Hex 本来就没从属性读）；`save()` 遇到属性先挂起确认（复用"返回 `Ok(false)` = 这次没保存"的既有约定，Save As 对话框也是这么返回的）；确认框放在各视图处理弹框的函数最前面，打开期间不显示别的确认框；确认后清属性再保存，成功且原来有"保存后关闭/重载"待办就继续执行。
16. 中间几次小失败（见逐步复现）。全量测试 537 通过，提交 `3052792`。

### 核心思路

1. **"按钮可用"＝"命令有目标"，用同一个函数回答两边。** 把命令里"找目标"的部分拆成无副作用的函数（`nav_target`、`difference_target`、`change_target`、`can_*`），命令执行时调它，工具栏每帧也调它。这样两者不可能不一致。
2. **禁用外观是"渲染后处理"，不是"每个图标两套画法"。** 在 egui 的绘制列表上，按"这次新画的那一段"整体改色，所有图标自动得到一致的灰色空心形态。
3. **（第二阶段）"只读"其实是两个概念，混在一个布尔里就会互相误伤。** 拆开后，文件属性只在"写回磁盘"那一刻有意义，编辑期间不该被它拦住。

### 怎么验证的

| 手段 | 实际结果 |
|---|---|
| `cargo test -p bc-gui --lib chrome::icons` | `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 530 filtered out` |
| `cargo test -p bc-gui --lib grey_out` | 4 个新测试全部 `ok`（icons、text、table、hex） |
| `cargo test -p bc-gui -p bc-engine-text`（第一次提交前） | `test result: ok. 533 passed; 0 failed; 4 ignored` |
| `--snapshot=text-basic` 截图 + PIL 放大 | Copy、Next Section 琥珀色，Prev Section 灰色空心（光标在第一个差异） |
| `--snapshot=icon-catalog` 截图 | 第三列（禁用）所有图标统一为灰线框 |
| 临时探针测试（已删除） | `click diff: ... copy=true`；`drag right: ... sel=Some(...) copy=true` |
| `cargo test -p bc-gui --lib hex::` | `test result: ok. 50 passed` |
| `cargo test -p bc-gui --lib read_only_attribute` | 文本、表格两个只读测试 `ok` |
| `cargo test -p bc-gui --lib saving_a_read_only_file` | Hex 只读测试 `ok` |
| `cargo test -p bc-gui`（最终） | `test result: ok. 537 passed; 0 failed; 4 ignored` |

没验证到的部分：真实窗口点击、高 DPI、合并/文件夹视图的状态、大文件每帧开销（见"尚未验证的假设"）。

### 可迁移的做法

1. **工具栏/菜单可用状态与命令共用"目标函数"**
   - 适用：任何"按钮该不该亮"取决于"命令会不会有效果"的地方。
   - 做法：
     ```rust
     // 命令
     fn navigate(&mut self, next: bool) {
         match self.nav_target(next) { Some(r) => self.goto_row(r), None => self.not_found() }
     }
     // 只读的目标函数，命令和工具栏都调
     pub(crate) fn nav_target(&self, next: bool) -> Option<usize> { /* 不改状态 */ }
     // 工具栏
     enabled: self.nav_target(true).is_some(),
     ```
   - 证据：`text/view.rs:646/:658/:1945`；四个 `*_grey_out_*` 测试。
2. **egui 里对"刚画的一段形状"做后处理**
   - 适用：想给一批已有绘制代码统一加效果（灰化、换色、描边），又不想改每个绘制函数。
   - 做法：
     ```rust
     let layer = painter.layer_id();
     let ctx = painter.ctx();
     let start = ctx.graphics_mut(|g| g.entry(layer).next_idx());
     draw(painter);
     ctx.graphics_mut(|g| {
         let list = g.entry(layer);
         for i in start.0..list.next_idx().0 {
             list.mutate_shape(egui::layers::ShapeIdx(i), |s| recolor(&mut s.shape));
         }
     });
     ```
   - 证据：`icons.rs:159-172`；测试 `disabled_icons_are_grey_outlines_on_paper`。
3. **无头 egui 测试里只取"自己画的"形状**
   - 适用：`ctx.run_ui` 的输出里混有面板背景等形状。
   - 做法：同一个 `ctx` 先跑一帧空闭包记下 `shapes.len()`，再跑真正的帧，`shapes.drain(..baseline)`。
   - 证据：`icons.rs:990-1006`。
4. **判定"是不是逻辑错了"之前，先用真实输入事件跑多帧探针**
   - 适用：用户说"在真实窗口里某按钮状态不对"，而单元测试是直接改字段的。
   - 做法：在 `view_tests.rs` 临时加一个测试，用已有的 `frame` / `click` 辅助函数发 `PointerMoved` / `PointerButton`，每帧后 `eprintln!` 关键状态，`cargo test ... -- --nocapture`；看完删掉。
   - 证据：探针输出 `drag right: row=4 active=1 sel=Some(...) copy=true`。
   - 注意：拖选要跨行或在足够长的行里拖，否则起止点被夹到同一个位置，`selection()` 为 `None`。
5. **用户报"在真实使用里不对"，先看用户实际打开过什么**
   - 适用：本地测试都对，用户说不对。
   - 做法：Matcha 的最近记录 `%APPDATA%\Matcha\recent.txt`（制表符分隔：纪元秒、类型、左、右）。
     ```bash
     cd "$APPDATA/Matcha" && tail -5 recent.txt
     ```
   - 证据：这次直接看出是 P4V 历史版本对比（`#50.py` vs `#51.py`）。
6. **改 GUI 后在当前会话里自己看图**
   - 做法：
     ```bash
     ./target/debug/matcha.exe "--snapshot=text-basic" "--snapshot-out=tmp/icons/text-basic.png" "--window-size=1280x800"
     python -c "from PIL import Image; im=Image.open('tmp/icons/text-basic.png').crop((610,28,880,75)); im.resize((im.width*4,im.height*4),Image.NEAREST).save('tmp/icons/zoom.png')"
     ```
     然后用 Read 工具打开 png。
7. **仓库格式不干净时只检查自己的改动**
   - 做法：`rustfmt --edition 2021 --check --config skip_children=true <文件>`，只看落在自己改动行上的 diff，手工改；不要整文件或整 crate `cargo fmt`（会把别人的改动也卷进来）。
8. **"保存"需要中途确认时，复用"返回 `Ok(false)` = 这次没保存"的约定**
   - 适用：已有 `save() -> Result<bool>`，`false` 表示弹了对话框还没写盘。
   - 做法：在 `save()` 里挂起确认状态并返回 `Ok(false)`；确认框里完成后再调一次 `save()`；成功后检查是否有挂起的"保存后关闭/重载"，有就继续。
   - 证据：`text/view.rs:964-972`、`:2824-2856`。

### 如果重来

1. **第 3 步搜得不够**：看到 Hex 工具栏 Copy 是剪贴板时，应该再搜一次 `"Copy to Other\|copy_to_other"`。多一条命令就能避免 `b5b9cdc` 那次返工（一轮对话 + 一次提交）。
2. **方案阶段就该问"目标侧只读时怎么办"**：AI 当时已经读到 `gutter_disabled` 里有"只读 → 箭头灰"的规则，也知道你常用 P4V，却没想到 P4V 历史对比两侧都只读。如果在方案里提出来，就能省掉"交付 → 你发现一直灰 → 排查 → 再改"这一整轮。
3. **探针第一次拖选在 1 字符的行里横拖**，白跑一轮编译（约 1 分钟）。直接纵向跨行拖。
4. **Python 改写脚本里匹配含行尾 `\` 续行的字符串**失败了一次。直接用"找起止标记，按下标切片替换"更稳。

更短的路径：定位 → 读命令和 `gutter_*` → **同时搜所有视图里的"Copy to Other"和只读来源** → 方案里带上"只读"问题 → 实现 → 测试 + 截图。

### 逐步复现

**环境**

- Windows 11 Pro 10.0.26100；Git Bash（POSIX sh）；仓库 `D:\Github\Matcha`，分支 master。
- Rust 工具链（`cargo`、`rustfmt`），egui/eframe 0.37（`Cargo.toml:43`）。
- PowerShell（跑 `tools/dev-build.ps1`）。
- Python 3 + Pillow（截图裁剪放大）。
- 起点提交：`f237f8b update version`（三个提交之前）。

```bash
cd /d/Github/Matcha
git log --oneline -4
# 3052792 feat(gui): read-only files stay editable; saving asks before clearing the attribute
# b5b9cdc fix(hex): toolbar Copy copies the selection to the other side, not the clipboard
# f133940 feat(gui): amber block-arrow Copy/Next/Prev icons that grey out when they would do nothing
# f237f8b update version
```

**第一阶段：定位与方案**

1. 搜图标与工具栏位置（Grep 工具，等价命令）：
   ```bash
   rg -n "Next Section|NextSection|Prev Section" crates
   ```
   输出：
   ```
   crates\bc-gui\src\text\view.rs:1702:                "Next Section",
   crates\bc-gui\src\chrome\icons.rs:108:            Self::Next => "Next Section",
   crates\bc-gui\src\snapshot.rs:658:        ("Next Section", "next", Normal, Icon::Next, Some("section")),
   ```
   判断：图标在 `icons.rs`，文本视图工具栏项在 `view.rs` 1650 行附近（改动前行号）。
2. 读 `icons.rs`、`toolbar.rs` 全文，`view.rs` 1600–1780。关键发现：`view.rs` 里 `.map(... ToolItem { ... enabled: true, ...})`；`toolbar.rs` 原 209 行 `painter.set_opacity(0.35)`。
3. 看图标的历史和其它使用处：
   ```bash
   git log --oneline -8 -- crates/bc-gui/src/chrome/icons.rs crates/bc-gui/src/chrome/toolbar.rs
   grep -rn "Icon::Copy\b\|Icon::Next\b" crates/bc-gui/src --include=*.rs
   ```
   输出（节选）：`dir_view.rs:4658 Icon::Copy`、`hex/view.rs:1208 normal("Copy", "edit.copy", Icon::Copy)`、`table/chrome_ui.rs:510 Icon::Copy`、`merge/view.rs:1353 Icon::Next`。
4. 找命令实现：
   ```bash
   rg -n '"Copy to Other"|"Next Difference Section"|"Previous Difference Section"|fn update_menus|fn checked' crates/bc-gui/src/text
   rg -n 'fn navigate\b|fn copy_to\b|fn gutter_arrow' crates/bc-gui/src/text
   rg -n 'pub fn copy_section|pub fn next_difference|pub fn prev_difference' -A25 crates
   ```
   判断：`TextMap::next_difference` 线性 `find`；`copy_section` 对非区块行报 "row is not a difference section"。
5. 看 Hex 的 Copy（**这一步的结论是错的**）：
   ```bash
   sed -n 1225,1245p crates/bc-gui/src/hex/view.rs
   ```
   看到 `"edit.copy" => { if let Some(bytes) = self.copy_selection(...) { ... self.pending_copy_text = Some(hex); } }`，据此认定 Hex Copy 是剪贴板。漏搜：`rg -n "copy_to_other" crates/bc-gui/src/hex`。
6. 在对话里给出方案和两个问题，等你回答。

**第二阶段：实现图标与通用禁用画法**

7. 查 egui 版本和 API：
   ```bash
   grep -n "eframe" Cargo.toml   # eframe = { version = "0.37", ... }
   cd ~/.cargo/registry/src/*/egui-0.37.0/src
   grep -n "fade_to_color\|fn transform_shape\|fn add(" painter.rs
   grep -n "pub fn" layers.rs
   grep -n "pub struct ShapeIdx" layers.rs     # layers.rs:109: pub struct ShapeIdx(pub usize);
   grep -n "pub mod layers" lib.rs              # lib.rs:411
   grep -n "pub fn round_to_pixel_center" painter.rs  # painter.rs:189
   ```
   判断：`fade_to_color` → `tint_shape_towards` 只做混色，否决；`PaintList::next_idx / mutate_shape` 可用。
8. 用 Python 脚本改 `icons.rs`：替换 `Icon::Copy`、`Icon::Next | Icon::Prev`、`Icon::ArrowLeft | Icon::ArrowRight` 三段；在 `const DARK` 后插入 `AMBER`、`AMBER_EDGE`、`DISABLED_INK`、`DISABLED_PAPER`、`paint_state`、`disabled_fill`、`disabled_ink`、`disable_shape`；在 `fn arrow_line` 前插入 `block_arrow`。（脚本是一次性的，内容就是现在 `icons.rs:149-238` 与 `:841-878` 的代码。）
9. 加测试 `disabled_icons_are_grey_outlines_on_paper`、`copy_and_section_arrows_are_amber_blocks_that_turn_hollow_when_disabled`，`render` 里先跑空帧取基线再 `drain`。
   ```bash
   cargo test -p bc-gui --lib chrome::icons
   ```
   输出：
   ```
   test chrome::icons::tests::every_catalog_icon_has_a_label ... ok
   test chrome::icons::tests::each_icon_emits_distinct_vector_geometry_without_text_placeholders ... ok
   test chrome::icons::tests::copy_and_section_arrows_are_amber_blocks_that_turn_hollow_when_disabled ... ok
   test chrome::icons::tests::disabled_icons_are_grey_outlines_on_paper ... ok
   test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 530 filtered out
   ```
   （另有一条 `view_tests.rs:2105` 的 `Id::new` 弃用警告，与本任务无关，之前就有。）
10. `toolbar.rs`：去掉透明度，改 `icons::paint_state(ui.painter(), icon, item.icon, item.enabled)`；`snapshot.rs` 两处同步。

**第三阶段：各视图接线**

11. 文本视图：拆 `nav_target`、加 `can_copy_to_other`、`tool_enabled`，Copy 图标按 `self.active`。`map.rs` 改 `partition_point`。确认区块有序：
    ```bash
    sed -n 85,125p crates/bc-engine-text/src/map.rs   # rebuild_sections 按行顺序 push，只收非 Same 行
    ```
12. 合并 `change_target`；表格合并 `can_go`；表格 `can_navigate_rows`、`can_copy_cells`；Hex `difference_target`、enabled 闭包；文件夹 Copy。
    ```bash
    cargo build -p bc-gui 2>&1 | grep -E "^(error|warning)" -A6 | head -60
    ```
    输出为空（编译通过）。
13. 测试：
    ```bash
    cargo test -p bc-gui --lib toolbar_copy_and_section
    cargo test -p bc-gui --lib grey_out
    cargo test -p bc-gui -p bc-engine-text 2>&1 | grep -E "^test .*FAILED|test result|panicked"
    ```
    关键输出：`test result: ok. 533 passed; 0 failed; 4 ignored`。
    表格测试第一次写了 `// Prev 无目标` 注释却没断言，补了 `assert_eq!(same, 0)` 和 `assert!(!v.can_navigate_rows(false))`。

**第四阶段：看图**

14. ```bash
    powershell -ExecutionPolicy Bypass -File tools/dev-build.ps1
    mkdir -p tmp/icons
    for s in icon-catalog text-basic; do ./target/debug/matcha.exe "--snapshot=$s" "--snapshot-out=tmp/icons/$s.png" "--window-size=1280x800"; echo "$s $?"; done
    python -c "
    from PIL import Image
    im=Image.open('tmp/icons/text-basic.png').crop((610,28,880,75)); im=im.resize((im.width*4,im.height*4),Image.NEAREST); im.save('tmp/icons/zoom.png')
    "
    ```
    输出：`Debug build ready: D:\Github\Matcha\target\debug\matcha.exe`；`snapshot.saved=tmp/icons/text-basic.png size=1280x800 ready=true quiet_frames=2`。
    产物：`tmp/icons/text-basic.png`（整窗）、`tmp/icons/zoom.png`（Copy / Next / Prev 放大）、`tmp/icons/icon-catalog.png`（全部图标三列）。

**第五阶段：文档、格式、提交**

15. 更新 `docs/features/gui-shell.md`、`CHANGELOGS.md`。
16. 格式检查：
    ```bash
    for f in <改过的文件>; do rustfmt --edition 2021 --check --config skip_children=true "$f" 2>/dev/null | grep "^Diff in"; done
    ```
    输出很多 `Diff in ...`，大部分是仓库原有的；只改了自己的四处（表格测试里的 `Cursor {...}` 字面量、合并 `change_target`、Hex `edge`、图标测试断言）。
17. 只暂存自己的文件（`Cargo.lock` 开始前就是脏的，不提交）：
    ```bash
    git add CHANGELOGS.md crates/bc-engine-text/src/map.rs crates/bc-gui/src/chrome/icons.rs crates/bc-gui/src/chrome/toolbar.rs crates/bc-gui/src/dir_view.rs crates/bc-gui/src/hex/view.rs crates/bc-gui/src/hex/view_tests.rs crates/bc-gui/src/merge/view.rs crates/bc-gui/src/snapshot.rs crates/bc-gui/src/table/chrome_ui.rs crates/bc-gui/src/table/commands.rs crates/bc-gui/src/table/navigation_tests.rs crates/bc-gui/src/table_merge/view.rs crates/bc-gui/src/text/view.rs crates/bc-gui/src/text/view_tests.rs docs/features/gui-shell.md
    git commit   # → f133940
    ```
18. 开始写交接卡（`/pi:absorb`），**被你打断**，卡没写成。

**第六阶段：你报"Copy 一直灰"**

19. 先确认 `current_row` / `active` 在点击时会更新：
    ```bash
    grep -n "current_row = \|self.active = " crates/bc-gui/src/text/*.rs | head -40
    ```
    `render.rs:614-636`、`view.rs:464` 等处都会更新。
20. 临时探针测试（追加到 `text/view_tests.rs` 末尾，测完删除）：
    ```bash
    cargo test -p bc-gui --lib probe_copy_enabled -- --nocapture 2>&1 | grep -E "start|ro:|click|drag|panicked|test result"
    ```
    第一次（**探针写错**：在 1 字符的行里横拖 20px）：
    ```
    start: row=1 active=0 copy=true stale=false
    ro: false false
    click same: row=0 active=0 caret=Caret { line: 0, byte: 1 } sel=None copy=false
    click diff: row=1 active=0 caret=Caret { line: 1, byte: 1 } copy=true
    drag same right: row=2 active=1 sel=None copy=false
    ```
    发现 `sel=None` 是因为起止都夹到了行尾。对照已有测试 `drag_selection_past_pane_edges_scrolls_horizontally_and_extends`（`view_tests.rs:997`）后改成纵向拖两行，第二次：
    ```
    drag right: row=4 active=1 sel=Some((Caret { line: 2, byte: 1 }, Caret { line: 4, byte: 1 })) copy=true
    after frame: copy=true
    ```
    判断：文本判定正确。
21. 查 Hex：
    ```bash
    grep -n "Copy to Left\|Copy to Right\|Copy to Other\|fn copy_to\|CopyTo" crates/bc-gui/src/hex/*.rs
    ```
    输出：`hex/menu.rs:170: item("Copy to Other Side", Some("Ctrl+R"), vec![])`、`hex/view.rs:1104: pub fn copy_to_other_side(...)`。判断：Hex 工具栏 Copy 接错了。
22. 查只读来源与你最近打开的文件：
    ```bash
    grep -rn "read_only = \|read_only:" crates/bc-gui/src/text/*.rs crates/bc-engine-text/src/*.rs
    # view.rs:3054: content.read_only = metadata.permissions().readonly();
    cd "$APPDATA/Matcha" && tail -5 recent.txt | while IFS=$'\t' read -r t kind l r; do echo "$kind"; for f in "$l" "$r"; do if [ -e "$f" ]; then attrib "$(cygpath -w "$f")" 2>/dev/null | head -1; else echo "missing: $f"; fi; done; done
    ```
    输出（节选）：
    ```
    text
    missing: C:\Users\admin\AppData\Local\Temp\p4v\...\PLAnimationToolset#2.h
    missing: C:\Users\admin\AppData\Local\Temp\p4v\...\PLAnimationToolset#3.h
    text
    missing: C:\Users\admin\AppData\Local\Temp\p4v\...\api#50.py
    missing: C:\Users\admin\AppData\Local\Temp\p4v\...\api#51.py
    ```
    判断：都是 P4V 历史版本对比；文件已删，属性无法直接核实（列为未验证）。
    ```bash
    grep -n -i -B2 -A4 "read-only\|readonly\|read only" docs/reference-parity/text-compare.md docs/features/text-compare.md
    ```
    `text-compare.md:66-68` 原文写明只读时箭头灰色。
23. 删探针（按标记切掉文件尾部），修 Hex：`edit.copy` → `edit.copy-other`，调 `copy_to_other_side`；扩展 Hex 测试。只读设置用 `set_read_only`（`HexContent::read_only` 是私有字段，第一次 `sed` 写错后改）。
    ```bash
    cargo test -p bc-gui --lib hex::   # test result: ok. 50 passed
    cargo test -p bc-gui --lib          # test result: ok. 533 passed; 0 failed; 4 ignored
    ```
    提交 `b5b9cdc`（只暂存 `hex/view.rs`、`hex/view_tests.rs`、`gui-shell.md`、`CHANGELOGS.md`）。
    之后 `git status` 显示 `text/view_tests.rs` 为 `M`，但 `git diff` 为空：Python 重写文件时把换行统一成 CRLF，git 按 autocrlf 规范化后内容相同。`git update-index --refresh` 后仍显示 M，未处理（无内容差异，无害）。
24. 问你只读时怎么办（选择题），你选 "Allow copy, warn on save (Recommended)"。

**第七阶段：只读属性与保存确认**

25. 摸清现状：
    ```bash
    grep -n "read_only" crates/bc-gui/src/text/*.rs | grep -v _tests
    grep -n "readonly" crates/bc-gui/src/table/*.rs | grep -v _tests
    grep -rn "set_read_only\|read_only()" crates/bc-gui/src/hex/*.rs crates/bc-engine-bin/src/hex/*.rs | grep -v _tests
    ```
    判断：文本/表格加载时从属性设"禁止编辑"；Hex 只由 Session Settings 设，从不读属性（所以 Hex 改动不受属性影响，但保存会失败）。
26. 新建 `crates/bc-gui/src/readonly_save.rs`，`lib.rs` 注册。
27. 文本视图（Python 脚本）：`FileInfo.read_only_attr`、`readonly_save` 字段、`load()`、`save()`、`save_to()` 刷新属性、`dialogs()` 确认框。信息栏标签那段第一次替换失败：
    ```
    AssertionError: label
    ```
    原因：要匹配的原文里有行尾 `\` 续行，Python 字符串转义没对上。改成"找起止标记按下标切片"（脚本 `tmp/edit_label.py`）后成功。同时 `cargo build` 报：
    ```
    warning: variable does not need to be mutable
        --> crates\bc-gui\src\text\view.rs:3097:9
    ```
    去掉 `let mut content` 的 `mut`。
28. 表格（脚本 `tmp/edit_table.py`）：编译错误
    ```
    error[E0308]: mismatched types
       --> crates\bc-gui\src\table\chrome_ui.rs:716:14
        |
    716 |             (state, false),
        |              ^^^^^ expected `&str`, found `String`
    ```
    改为 `state.as_str()`。
29. Hex（脚本 `tmp/edit_hex.py`）：第一次断言失败
    ```
    AssertionError: ('crates/bc-gui/src/hex/view.rs', '    pub reload_confirm: bool,')
    ```
    该字段实际是私有的 `reload_confirm: bool,`（`hex/view.rs:178`），改脚本后成功。
30. 测试：
    ```bash
    cargo test -p bc-gui --lib read_only_attribute_allows
    cargo test -p bc-gui --lib table::tests::tests::read_only_attribute   # 写错模块路径：running 0 tests
    cargo test -p bc-gui --lib read_only_attribute                        # 2 passed（文本、表格）
    cargo test -p bc-gui --lib saving_a_read_only_file                     # 1 passed（Hex）
    cargo test -p bc-gui 2>&1 | grep -E "FAILED|panicked|test result"     # test result: ok. 537 passed; 0 failed; 4 ignored
    ```
31. 文档（脚本 `tmp/edit_docs.py`）：`text-compare.md` 改写箭头灰色原因并新增"只读属性文件"一节；`gui-shell.md`；`CHANGELOGS.md`。
32. 格式：文本视图确认框那段需要重排（脚本 `tmp/fmt_text.py`），重排后 `rustfmt --check` 里不再出现 `readonly`。
33. dev-build，提交 `3052792`（暂存 13 个文件，包括新文件 `readonly_save.rs`；不含 `Cargo.lock`）。

中间产物：

| 路径 | 对应步骤 |
|---|---|
| `tmp/icons/text-basic.png`、`tmp/icons/icon-catalog.png`、`tmp/icons/zoom.png` | 第 14 步截图 |
| `tmp/edit_label.py` | 第 27 步 |
| `tmp/edit_table.py` | 第 28 步 |
| `tmp/edit_hex.py` | 第 29 步 |
| `tmp/edit_docs.py` | 第 31 步 |
| `tmp/fmt_text.py` | 第 32 步 |

被打断或未执行的：第 18 步的交接卡（本文件就是补写）；`attrib` 核实临时文件属性（文件已删，没能执行到）。

## 关键概念与细节

（第四步复述之后补写。）

## 后续

- 2026-12-07：补写本交接卡与地图 `docs/maps/toolbar-command-states.md`。
