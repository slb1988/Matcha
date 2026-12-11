# 系统地图索引

一个系统一份地图，讲它现在怎么工作（概念、主路径、不变量、取舍）。某次任务的来龙去脉见 [`docs/handoffs/`](../handoffs/README.md)。

## 开发流程

| 系统 | 一句话说明 | 代码入口 | 掌握情况 |
|---|---|---|---|
| [git-merge-conflict-workflow](git-merge-conflict-workflow.md) | 把 origin/master 合进本地分支、解冲突、验证、提交的标准流程，以及本仓库的额外规矩 | `AGENTS.md`（第 9、13–16 行）、`CHANGELOGS.md:3` | 只做了地图；拍板已落地（union + check-changelog.ps1） |

## GUI

| 系统 | 一句话说明 | 代码入口 | 掌握情况 |
|---|---|---|---|
| [toolbar-command-states](toolbar-command-states.md) | 工具栏 Copy / Next / Prev 两态图标、各视图可用判定，以及只读属性文件的编辑与保存确认 | `crates/bc-gui/src/chrome/icons.rs`、`crates/bc-gui/src/chrome/toolbar.rs`、`crates/bc-gui/src/readonly_save.rs` | 只做了地图；待拍板 6 |
| [gui-fonts](gui-fonts.md) | 按平台选系统字体（Windows Segoe/Consolas/雅黑，macOS SF Pro/Menlo/苹方）装进 egui 字体族，并让编辑器字形与中文回退放进固定行几何 | `crates/bc-gui/src/chrome/fonts.rs`、`crates/bc-gui/src/chrome/font_catalog.rs` | 只做了地图；待拍板 4，未验证 5 |

## 平台集成

| 系统 | 一句话说明 | 代码入口 | 掌握情况 |
|---|---|---|---|
| [macos-open-documents](macos-open-documents.md) | macOS 上 P4V / Finder / `open -a` 经 LaunchServices“打开文档”事件把文件交给 Matcha.app，接住、配对、开比较标签页 | `apps/bcompare/src/mac_open.rs`、`apps/bcompare/src/main.rs`（`run_gui` / `open_documents`）、`tools/xtask/src/main.rs`（`info_plist`） | 只做了地图；待拍板 2（P4V Merge、launch.log），未验证 5 |
