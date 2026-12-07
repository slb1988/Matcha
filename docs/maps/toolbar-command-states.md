# 工具栏命令状态（Copy / Next / Prev 两态图标）与只读属性文件的编辑和保存

> 本地图描述 2026-12-07 之后（提交 `3052792`）的现状。行号以该提交为准；代码挪动后以函数名搜索为准。
> 来龙去脉见交接卡 [2026-12-07-toolbar-copy-nav-states-readonly-files](../handoffs/2026-12-07-toolbar-copy-nav-states-readonly-files.md)。

## 它是什么

三件互相咬合的东西：

1. **两态工具栏图标**：同一个图标有"可用"和"不可用"两种画法。可用时 Copy / Next / Prev（以及合并视图的 Take Left / Right）是琥珀色实心粗块箭头；不可用时**所有**图标都画成灰色空心线框，并且不响应悬停和点击。
2. **每个视图每帧计算按钮可用状态**：判断"现在点这个按钮会不会有效果"，用的是和命令执行时**同一个**"找目标"函数。
3. **只读属性 ≠ 禁止编辑**：文件带只读属性（例如 P4V 历史版本对比的两侧临时文件）时仍可在 Matcha 里改动（Copy、行号栏箭头、键入）；只在保存时弹框确认，确认后清除属性再写盘。真正阻止编辑的是用户勾选的 **Disable editing**。

输入：视图状态（光标行、活动窗格、选区、对齐是否过期、两侧是否可写、Wrap around 偏好）。
输出：`ToolItem.enabled` 与图标选择 → 工具栏绘制；点击 → 命令。保存时：文件属性 → 确认框 → 写盘。

### 容易混淆的东西

| 名字 | 是什么 | 不是什么 |
|---|---|---|
| 工具栏 **Copy** | 左右栏之间的覆盖复制：把活动侧的选中行（或光标所在差异区块）覆盖到另一侧 | 不是复制到剪贴板（剪贴板是 Edit › Copy / Ctrl+C） |
| `Icon::Copy` | 现在画的是"两张叠放的纸"（剪贴板图标），**没有任何工具栏在用** | 不是工具栏 Copy 的图标；工具栏 Copy 用 `Icon::ArrowLeft` / `Icon::ArrowRight` |
| `Icon::ArrowLeft/ArrowRight` | 横向琥珀块箭头字形；用于 Copy（指向目标侧）和合并视图 Take Left / Right | 名字是"字形"，不是"语义" |
| `Icon::CopyLeft/CopyRight` | 旧的方框 + 蓝箭头图标，早就没人用 | 和 Copy 按钮无关 |
| `read_only_attr`（文本、表格 `FileInfo`） | 文件在磁盘上的只读属性；只影响保存 | 不阻止编辑 |
| `TextContent::read_only` / 表格 `FileInfo::readonly` / `HexContent::read_only()` | **Disable editing**：阻止一切编辑，Copy 与箭头灰色 | 不再从文件属性自动设置 |
| 信息栏 **Read-only** | 文件有只读属性（可编辑，保存时确认） | — |
| 信息栏 **Editing disabled** | Disable editing 打开 | — |
| "Difference not found." 面板 | 键盘 / 菜单导航到头时的反馈 | 工具栏按钮灰了以后点不到，所以工具栏不会触发它 |

## 模块关系

```mermaid
flowchart LR
    subgraph views["各比较视图"]
        TV["text::view::TextCompareView"]
        TB["table::TableCompareView"]
        HX["hex::view::HexCompareView"]
        DV["dir_view::DirCompareView"]
        MG["merge::view"]
        TM["table_merge::view"]
    end
    TOOL["chrome::toolbar::show_impl"]
    ICON["chrome::icons::paint_state"]
    PAINT["chrome::icons::paint"]
    BLOCK["chrome::icons::block_arrow"]
    RO["readonly_save"]
    MODAL["chrome::modal::Modal"]
    MAP["bc_engine_text::map::TextMap"]

    TV -->|"Vec of ToolItem"| TOOL
    TB --> TOOL
    HX --> TOOL
    DV --> TOOL
    MG --> TOOL
    TM --> TOOL
    TOOL --> ICON
    ICON --> PAINT
    PAINT --> BLOCK
    TV -->|"nav_target"| MAP
    TV -->|"save / dialogs"| RO
    TB -->|"save / dialogs"| RO
    HX -->|"save_side / modal_dialogs"| RO
    RO --> MODAL
```

## 核心概念

### 1. `ToolItem.enabled`：工具栏组件早就支持禁用

- 定义：`chrome/toolbar.rs:13-22` 的 `ToolItem { label, action_id, kind, enabled, selected, icon, group }`。
- 组件对禁用的处理：`toolbar.rs:148` 禁用时只 `Sense::hover()`（点不了）；`:156` 禁用不算悬停（没有灰底）；`:114` 文字用 `TEXT_FAINT`；`:208` 图标调 `icons::paint_state(..., item.enabled)`；`:214` 只有 `item.enabled && body.clicked()` 才返回点击。
- 为什么需要知道：问题从来不在组件，而在视图传了什么。改动前文本视图一律传 `enabled: true`。

### 2. "目标函数"：命令和工具栏共用

每个视图都把命令里"找目标"的部分拆成**不改状态**的函数。命令执行时调它；工具栏每帧也调它，用 `.is_some()` 或 `bool` 决定按钮亮不亮。

| 视图 | 目标函数 | 命令入口 | 工具栏接线 |
|---|---|---|---|
| 文本比较 | `nav_target(next, edge)` `text/view.rs:658`；`can_copy_to_other()` `:684` | `navigate` `:646`；`"Copy to Other"` `:2173` → `copy_to` `:709` | `tool_enabled(id)` `:1945`，`enabled: self.tool_enabled(id)` `:1773` |
| 文本合并 | `change_target(forward)` `merge/view.rs:711` | `:700` | `:1342` |
| 表格合并 | （闭包）`can_go` `table_merge/view.rs:903`，与命令 `:415` 同口径 | `:415` | `:903` |
| 表格比较 | `can_navigate_rows(forward)` `table/commands.rs:332`；`can_copy_cells()` `:351` | `navigate` `:228`；`copy` `:387` | `table/chrome_ui.rs:555` |
| 十六进制 | `difference_target(forward)` `hex/view.rs:828` | `next_difference` `:809`；`copy_to_other_side` `:1107` | `enabled` 闭包 `:1196` |
| 文件夹 | 选中条目非空 | `"Copy to Side"` → `open_scope` `dir_view.rs:4531` | `dir_view.rs:4661` |

**注意**：表格比较的 `can_navigate_rows` 是照着 `navigate` 里"行导航"那条分支**另写**的一份，不是拆出来的同一个函数；`can_copy_cells` 也是另写的近似判定（见不变量 2）。文本、文本合并、Hex 才是真正共用。

### 3. 文本比较的三条规则

`text/view.rs:684-695`：

```rust
pub(crate) fn can_copy_to_other(&self) -> bool {
    let source = self.active;
    if self.map.is_stale() || self.content(1 - source).read_only {
        return false;
    }
    self.editors[source].selection().is_some()
        || self.row(self.current_row).section
            .and_then(|i| self.sections.get(i))
            .is_some_and(|section| section.importance != Importance::Same)
}
```

- `map.is_stale()`：编辑后对齐还没重算完，区块信息不可信（`copy_to` 此时也会报 "wait for comparison"）。
- `content(1 - source).read_only`：目标侧 **Disable editing**（不是文件只读属性）。
- 有选区 → 可用（会把选中行覆盖过去）；否则光标所在行在差异区块里 → 可用。
- 细节：`self.sections` 来自 `self.map.sections()`（`view.rs:457`），引擎的 `rebuild_sections`（`bc-engine-text/src/map.rs:97`）**只收非 Same 行**，所以 `importance != Same` 实际上恒为真，"在区块里"就等于"在差异里"。开启 Ignore Unimportant 时，次要差异区块里 Copy 仍亮（行号栏箭头却会隐藏，`gutter_arrow` `:743` 用了 `with_ignore_unimportant`）——这是一处已知不一致，待拍板。

Next / Prev：`nav_target` `:658`。对齐过期 → `None`；否则 `TextMap::next_difference / prev_difference`；找不到且 Wrap around 开 → `first_difference / last_difference`（`:484`）。

### 4. `TextMap::next_difference` 二分

`bc-engine-text/src/map.rs:303-334`。区块按起始行有序，`partition_point(|s| s.rows.start <= after)` 定位起点，再向后找第一个重要度够的区块；`prev` 对称（`:328`）。为什么改：工具栏每帧调两次，原来是从第 0 个区块线性扫。

### 5. `paint_state`：禁用外观是绘制后统一改色

`chrome/icons.rs:159-238`：

```mermaid
flowchart TD
    A["paint_state(painter, rect, icon, enabled)"] --> B{"enabled?"}
    B -->|"是"| C["paint(painter, rect, icon) 原样画"]
    B -->|"否"| D["start = graphics_mut: entry(layer).next_idx()"]
    D --> E["paint(painter, rect, icon)"]
    E --> F["对 start..next_idx 的每个形状 mutate_shape"]
    F --> G["disable_shape"]
    G --> H{"线条颜色"}
    H --> I["disabled_ink: 非透明一律 DISABLED_INK"]
    G --> J{"填充颜色"}
    J --> K["disabled_fill: 亮度 >= 0.65 则 DISABLED_PAPER，否则 DISABLED_INK"]
```

- 颜色：`AMBER (242,194,64)`、`AMBER_EDGE (168,118,18)`（`:149-150`）；`DISABLED_INK (A9,AF,B7)`、`DISABLED_PAPER (F7,F8,F9)`（`:152-153`）；阈值 `:181`。
- 为什么是 0.65：图标里的黄色亮度约 0.77（应变"纸面"，形成空心效果）；淡蓝约 0.60、灰色约 0.41 多用作线条和箭头头部（应变灰墨，否则会消失）。
- 依赖的 egui 0.37 公开 API：`Context::graphics_mut`、`GraphicLayers::entry`、`PaintList::next_idx`、`PaintList::mutate_shape`、`egui::layers::ShapeIdx(pub usize)`。

### 6. `block_arrow`：琥珀块箭头

`icons.rs:841`。七个顶点（杆半宽 0.15s、头半宽 0.36s、尾 -0.40s、尖 +0.42s），用 `painter.round_to_pixel_center` 吸附到像素中心；凹多边形拆成"头三角 + 杆四边形"两个凸块填充，再整体描边。`Icon::Next/Prev`（`:423`）方向 `(0, ±1)`，`Icon::ArrowLeft/ArrowRight`（`:427`）方向 `(±1, 0)`。

### 7. Copy 图标指向目标侧

- 文本：`self.active == 0` → `ArrowRight`，否则 `ArrowLeft`（`text/view.rs:1736`）。
- 表格：`self.grid.active`（`table/chrome_ui.rs:512`）。
- Hex：`self.active_side`（`hex/view.rs:1241`）。
- 文件夹：选中条目**全部**在右侧 → 向左；否则向右（混选时方向由范围对话框决定）（`dir_view.rs:4661`）。

### 8. 只读属性与 Disable editing

```mermaid
flowchart TD
    L["load: metadata.permissions().readonly()"] --> A["FileInfo.read_only_attr = true"]
    U["用户在 Session Settings / File properties 勾 Disable editing"] --> D["TextContent.read_only = true"]
    A --> E["编辑、Copy、箭头：照常可用"]
    A --> S["save: has_attribute(path) 为真 → 弹确认"]
    D --> X["编辑、Copy、箭头：全部禁止，Copy 灰色"]
```

- 文本：`FileInfo::read_only_attr`（`text/view.rs:116`），`load()` 只记属性（`:3120`）；信息栏标签 `:2481` 附近；File properties 勾选框 "Disable editing"（`:2606`）。
- 表格：`FileInfo::readonly`（Disable editing，`table/view.rs:108`）与 `read_only_attr`（`:110`）；打开时 `:269`，单侧打开 `table/commands.rs:1313`；信息栏 `table/chrome_ui.rs:689`。
- Hex：从来不读属性；`HexContent::read_only()` 只由 Session Settings 的 Disable editing 设置（`hex/settings.rs:61-62`）。
- 共享模块 `crates/bc-gui/src/readonly_save.rs`：`has_attribute`（`:17`）、`clear_attribute`（`:22`）、`confirm`（`:33`，按钮 0 = Cancel（Esc），1 = Clear Read-only and Save（Enter））。

### 9. "保存挂起确认"状态

每个视图一个 `readonly_save: Option<usize>`（文本 `text/view.rs:173`，表格 `table/view.rs:149`，Hex `hex/view.rs:180`）。

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Confirming: save 发现 has_attribute，readonly_save = Some(s)，返回 Ok(false)
    Confirming --> Confirming: 每帧 confirm 返回 None
    Confirming --> Idle: Cancel，文本和表格同时清掉 pending
    Confirming --> Saving: Clear Read-only and Save
    Saving --> Idle: clear_attribute 失败，写状态栏
    Saving --> Saved: 再调 save，属性已清，走 save_to
    Saved --> Resume: 文本和表格：有 pending 且两侧都不脏
    Resume --> Idle: perform(pending)，例如关闭标签页
    Saved --> Idle: Hex 不续接 pending
```

确认框打开期间，`dialogs()` / `modal_dialogs()` 直接 `return`，不显示"保存后关闭？"或磁盘变化确认，保证同一时间只有一个模态框。

## 主路径一：文本比较一帧里的工具栏（最典型场景）

场景：P4V 历史版本对比，左右都是只读属性文件。光标在第一个差异区块，没有选区，Wrap around 关。

```mermaid
sequenceDiagram
    participant UI as TextCompareView::ui
    participant TBar as TextCompareView::toolbar
    participant TE as tool_enabled
    participant NT as nav_target
    participant MAP as TextMap::next_difference
    participant SH as toolbar::show_impl
    participant PS as icons::paint_state

    UI->>UI: keyboard 先处理按键 (view.rs:1436)
    UI->>TBar: toolbar(ui, prefs) (view.rs:1448)
    TBar->>TBar: 组装 ToolItem 列表，Copy 图标按 active 选 ArrowRight (view.rs:1736)
    TBar->>TE: tool_enabled("Copy to Other") (view.rs:1945)
    TE->>TE: can_copy_to_other: 未过期、右侧未 Disable editing、光标在区块里 → true (view.rs:684)
    TBar->>TE: tool_enabled("Next Difference Section")
    TE->>NT: nav_target(true, false) (view.rs:658)
    NT->>MAP: next_difference(current_row, Unimportant) (map.rs:303)
    MAP-->>NT: Some(下一个区块首行)
    TBar->>TE: tool_enabled("Previous Difference Section")
    TE->>NT: nav_target(false, false)
    NT->>MAP: prev_difference (map.rs:319)
    MAP-->>NT: None（已是第一个），Wrap 关 → None
    TBar->>SH: show_wrapped(ui, items) (view.rs:1779, toolbar.rs:92)
    SH->>SH: Prev 禁用：Sense::hover，文字 TEXT_FAINT (toolbar.rs:148, 114)
    SH->>PS: paint_state(..., Icon::Prev, false) (toolbar.rs:208)
    PS->>PS: paint 后 disable_shape：琥珀填充变纸面、描边变灰 (icons.rs:159)
    SH-->>TBar: ToolbarResponse { clicked: None }
```

每一跳的数据与状态：

1. `ui`（`text/view.rs:1413`）：先 `keyboard`（`:1436`），所以同一帧里按键改过的光标会被工具栏看到。
2. `toolbar`（`:1680`）：只读状态，组装 `Vec<ToolItem>`；`enabled` 来自 `tool_enabled`（`:1773`）。
3. `tool_enabled`（`:1945`）：只认三个 id，其它一律 `true`。
4. `can_copy_to_other`（`:684`）：读 `map.is_stale()`、`content(1-active).read_only`、`editors[active].selection()`、`row(current_row).section`。只读属性文件这里 `read_only == false`（属性在 `files[s].read_only_attr`），所以亮。
5. `nav_target`（`:658`）→ `TextMap::next/prev_difference`（`map.rs:303/:319`），返回目标行或 `None`。
6. `show_wrapped` → `show_impl`（`toolbar.rs:92/:95`）：画背景、文字、图标；收集点击。
7. `paint_state`（`icons.rs:159`）：禁用时改色。

## 主路径二：点击 Copy 并保存到只读属性文件

```mermaid
sequenceDiagram
    participant SH as toolbar::show_impl
    participant TV as TextCompareView
    participant RO as readonly_save
    participant FS as 文件系统

    SH-->>TV: clicked = "Copy to Other" (toolbar.rs:219, view.rs:1780)
    TV->>TV: command → "Copy to Other": destination = 1 - active (view.rs:2173)
    TV->>TV: copy_to(destination) (view.rs:709)
    TV->>TV: 有选区 copy_lines (view.rs:840) 否则 copy_section_at (view.rs:727)
    Note over TV: 右侧内存已改，side_dirty(1) = true
    TV->>TV: 用户按 Ctrl+S → save(1) (view.rs:964)
    TV->>RO: has_attribute(path) (readonly_save.rs:17)
    RO-->>TV: true
    TV->>TV: readonly_save = Some(1)，返回 Ok(false)
    TV->>TV: 下一帧 dialogs (view.rs:2788, 2824)
    TV->>RO: confirm(ctx, "text-readonly-save", 1, path) (readonly_save.rs:33)
    RO-->>TV: Some(true)（Enter）
    TV->>RO: clear_attribute(path) (readonly_save.rs:22)
    RO->>FS: set_permissions(readonly = false)
    TV->>TV: save(1) 再来一次，属性已清
    TV->>TV: save_to (view.rs:924) → materialize_and_save (view.rs:945)
    TV->>FS: 写文件
    TV->>TV: read_only_attr = has_attribute(path) → false (view.rs:956)，状态栏 "Saved 路径"
    TV->>TV: 若有 pending（例如关闭）且两侧都不脏 → perform(pending) (view.rs:1003)
```

### 分支与失败路径

- **目标侧 Disable editing**：`can_copy_to_other` 返回 `false` → Copy 灰；即使走菜单 / 快捷键，`copy_to` 里 `ensure_writable()`（`bc-engine-text/src/content.rs:357`）报 "content is read-only"，写进状态栏。
- **对齐过期**（刚编辑完、后台正在重比较）：Copy、Next、Prev 都灰；`copy_to` 报 "wait for comparison before copying aligned sections"；`navigate` 报 "Wait for comparison before navigating differences"。
- **导航到头**：工具栏按钮灰、点不到；键盘 Ctrl+N（`view.rs:2701`）→ `navigate` → `not_found.not_found(next_diff)`（`message_panel.rs:97`）弹 "Difference not found."。
- **确认框点 Cancel**：`readonly_save = None` 且 `pending = None`，原来的"保存后关闭"也一起取消。
- **清属性失败**（权限不足等）：状态栏显示系统错误，不保存。
- **Save As / Save Target 选中一个只读文件**：走 `save_to`，**不弹确认**，直接得到系统错误（待拍板）。
- **Hex**：确认后只保存，不续接关闭（待拍板）。

## 不变量

1. **工具栏亮 ⇔ 命令有效果**（尽量）。破坏方式：在命令里加新的失败条件，却没加进目标函数 → 按钮亮着点了没用；反过来则按钮灰了但其实能做。守护：`*_grey_out_*` 四个测试。
2. **表格的 Copy 判定是近似**：按源行号区间 `[lo, hi]` 里的差异行判断，且最多抽查 4096 个（`table/commands.rs:374`）。过滤器隐藏了差异行时可能"亮着但无效果"。改它时别引入每帧全量扫描。
3. **工具栏判定函数必须无副作用、足够便宜**：每帧调用。`nav_target` 里不能调 `navigate`；`TextMap` 的查找必须保持二分。
4. **禁用图标只用两种颜色**：`DISABLED_INK`、`DISABLED_PAPER`，且一定有灰墨（否则看不见）。新图标若全是浅色填充、没有描边，禁用后会"消失"。守护：`disabled_icons_are_grey_outlines_on_paper`（`icons.rs:1010`）。
5. **每个图标几何互不相同**（`icons.rs:935` 测试）。所以 Copy 不能新增一个和 `ArrowRight` 一模一样的变体。
6. **文件只读属性永远不进"禁止编辑"标志**：文本 `content.read_only`、表格 `files[s].readonly`、Hex `read_only()`。如果有人在加载 / 重载里重新写回去，P4V 历史对比又会变成"一直灰"。守护：`read_only_attribute_allows_copy_and_asks_before_saving`（`text/view_tests.rs:3358`、`table/tests.rs:690`）。
7. **`save()` 返回 `Ok(false)` 表示"这次没写盘"**（弹了 Save As 对话框或只读确认）。调用方不能把 `Ok(false)` 当成功；"保存后关闭"流程靠这一点停下。
8. **同一时刻只显示一个模态框**：只读确认打开时，`dialogs()` / `modal_dialogs()` 提前返回。

## 决策与取舍

| 决定 | 谁定的 | 取舍 | 出处 |
|---|---|---|---|
| Copy 箭头随活动窗格转向 | 我（"1 可以"） | 一眼看出复制方向，比参考工具固定朝右多一层信息 | [交接卡](../handoffs/2026-12-07-toolbar-copy-nav-states-readonly-files.md) |
| 六个视图一起改 | 我（"2一起改，他们应该是通用的"） | 一致性优先于改动面 | 同上 |
| 只读属性允许改、保存时确认 | 我（选了 "Allow copy, warn on save (Recommended)"） | 支持"看历史、把块拿过来"的工作流；风险后移到保存那一刻，由确认框兜底 | 同上 |
| Copy 复用 `ArrowLeft/ArrowRight` 字形 | AI | 满足"图标几何唯一"测试；副作用是合并视图 Take 按钮也换了样式 | 同上，"替我做的决定"第 1 条 |
| 禁用画法用绘制后改色 | AI | 一处代码覆盖全部图标；代价是依赖 egui 绘制列表 API | 第 2 条 |
| 亮度阈值 0.65 与四个颜色值 | AI | 让黄色变空心、淡蓝/灰色线条保持可见 | 第 3 条 |
| 所有图标的禁用外观一起换 | AI | 一致 | 第 4 条 |
| Wrap around 开时 Next/Prev 只要有差异就亮 | AI | 点了会回绕，符合"有效果"；单区块时近似 | 第 5 条 |
| 菜单与快捷键不禁用 | AI | 保留 "Difference not found." 反馈 | 第 6 条（待拍板 3） |
| 表格 Copy 抽查上限 4096、按源行号区间 | AI | 每帧成本 vs 精确度 | 第 7、8 条 |
| 文件夹 Copy 只看是否有选中 | AI | 简单，与菜单 "Copy to Side" 的可用规则一致 | 第 9 条 |
| `TextMap` 导航改二分 | AI | 每帧调用的成本 | 第 10 条 |
| 规则写在 `gui-shell.md` 一处 | AI | AGENTS.md "分工不双写" | 第 11 条 |
| Hex Copy 判定不比较字节内容 | AI | 每帧逐字节比较太贵 | 第 12 条 |
| 只读属性也不阻止键入 | AI | 和放开 Copy 保持自洽 | 第 13 条 |
| 信息栏 "Editing disabled" / "Read-only" 分开、勾选框改名 | AI | 让两个概念在界面上可区分 | 第 14 条 |
| 确认框文案与 Cancel 连带取消待办 | AI | Cancel 的含义保持"什么都不做" | 第 15 条 |
| `#[allow(clippy::permissions_set_readonly_false)]` | AI | Windows 上就是清属性 | 第 16 条 |
| 保存后刷新 `read_only_attr` | AI | 保存后信息栏标签消失 | 第 17 条 |
| Hex 的 `Icon::Copy` 剪贴板图标 | AI（基于错误判断，已不再使用） | 留着无害；可删 | 交接卡"不一致的地方"第 1 条，待拍板 5 |

## 待决与未验证

待拍板（详见[交接卡 · 需要我拍板的事](../handoffs/2026-12-07-toolbar-copy-nav-states-readonly-files.md)）：

1. Save As / Save Target 到只读文件要不要也确认。
2. Hex 确认保存后要不要续接关闭。
3. 菜单项要不要也禁用。
4. Ignore Unimportant 时次要差异区块里 Copy 亮、箭头隐藏的不一致。
5. 删不删没人用的 `Icon::Copy`（剪贴板）/ `CopyLeft` / `CopyRight`。
6. 是否 push。

未验证（详见[交接卡 · 尚未验证的假设](../handoffs/2026-12-07-toolbar-copy-nav-states-readonly-files.md)）：

1. 真实窗口里的点击与外观。
2. "P4V 把历史版本临时文件写成只读"（推断）。
3. 高 DPI 下块箭头是否清晰。
4. 整体淡化的 UI 里禁用图标是否被"变实"。
5. 文本合并 / 表格合并 / 文件夹视图工具栏状态（无专门测试、无截图）。
6. 大文件每帧判定的开销。
7. 命名会话不会恢复 Disable editing（推断，改动前就如此）。
8. 重载后 Disable editing 被重置（推断）。

## 怎么亲眼看到它工作

**跑测试**（Git Bash，仓库根目录）：

```bash
cargo test -p bc-gui --lib grey_out
# test chrome::icons::tests::disabled_icons_are_grey_outlines_on_paper ... ok
# test text::view::tests::toolbar_copy_and_section_buttons_grey_out_when_they_would_do_nothing ... ok
# test table::tests::navigation::toolbar_copy_and_row_navigation_grey_out_when_they_would_do_nothing ... ok
# test hex::view::tests::toolbar_copy_and_navigation_grey_out_when_they_would_do_nothing ... ok

cargo test -p bc-gui --lib read_only_attribute
# test text::view::tests::read_only_attribute_allows_copy_and_asks_before_saving ... ok
# test table::tests::read_only_attribute_allows_copy_and_asks_before_saving ... ok

cargo test -p bc-gui --lib saving_a_read_only_file
# test hex::view::tests::saving_a_read_only_file_asks_then_clears_the_attribute ... ok
```

**看图**：

```bash
powershell -ExecutionPolicy Bypass -File tools/dev-build.ps1
./target/debug/matcha.exe "--snapshot=text-basic" "--snapshot-out=tmp/icons/text-basic.png" "--window-size=1280x800"
./target/debug/matcha.exe "--snapshot=icon-catalog" "--snapshot-out=tmp/icons/icon-catalog.png" "--window-size=1280x800"
# 预期输出：snapshot.saved=tmp/icons/text-basic.png size=1280x800 ready=true quiet_frames=2
# text-basic：Copy、Next Section 琥珀色，Prev Section 灰色空心
# icon-catalog：每个图标三列，第三列是禁用态
```

**手工复现只读场景**：

```bash
mkdir -p /tmp/ro && printf 'a\nb\nc\n' > /tmp/ro/l.txt && printf 'a\nB\nc\n' > /tmp/ro/r.txt
attrib +R "$(cygpath -w /tmp/ro/l.txt)"; attrib +R "$(cygpath -w /tmp/ro/r.txt)"
./target/debug/matcha.exe "$(cygpath -w /tmp/ro/l.txt)" "$(cygpath -w /tmp/ro/r.txt)"
# 预期：两侧信息栏都有下划线的 Read-only；光标在第 2 行时工具栏 Copy 为琥珀色；
# 点 Copy → 右侧变成 b；Ctrl+S → "Save over a read-only file?"；Enter → 状态栏 "Saved ..."
attrib "$(cygpath -w /tmp/ro/r.txt)"   # 预期不再有 R
```

**断点**（在 IDE 里调试 `matcha.exe`）：

- `text/view.rs:1945 tool_enabled`，条件 `id == "Copy to Other"`：看每帧 Copy 的判定输入。
- `text/view.rs:684 can_copy_to_other`：看 `self.active`、`self.current_row`、`self.content(1 - self.active).read_only`。
- `chrome/icons.rs:159 paint_state`，条件 `!enabled`：看哪些图标在走禁用画法。
- `text/view.rs:968`（`has_attribute(&path)` 为真那一行）：看保存被挂起。
- `readonly_save.rs:22 clear_attribute`：看确认后清属性。

**状态栏文字**（没有日志文件，靠状态栏 / `self.message`）：`Saved <路径>`、`content is read-only`、`wait for comparison before copying aligned sections`、`Wait for comparison before navigating differences`。

## 相关文档

- [`docs/features/gui-shell.md`](../features/gui-shell.md)「工具栏按钮的可用 / 不可用两态」：面向用户的规则全貌。
- [`docs/features/text-compare.md`](../features/text-compare.md)「行号栏复制箭头」「只读属性文件」。
- [`docs/features/hex-compare.md`](../features/hex-compare.md)：Copy to Other Side（Ctrl+R）。
- [`CHANGELOGS.md`](../../CHANGELOGS.md) 2026-12-07 三条。

## 相关交接卡

- 2026-12-07 [toolbar-copy-nav-states-readonly-files](../handoffs/2026-12-07-toolbar-copy-nav-states-readonly-files.md)：新图标与两态、六个视图的可用判定、修正 Hex Copy、只读属性允许编辑并在保存时确认。
