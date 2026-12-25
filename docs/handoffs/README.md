# 交接卡索引

一次任务一份，记录做了什么、怎么解决的、替用户做的决定、未结事项。系统怎么工作见 [`docs/maps/`](../maps/README.md)。按日期倒序。

| 日期 | 任务 | 项目 / 系统 | 类型 | 核心思路（一句话） | 未结 |
|---|---|---|---|---|---|
| 2026-12-25 | [macos-p4v-isolate-concurrent-diffs](2026-12-25-macos-p4v-isolate-concurrent-diffs.md) | Matcha / macOS P4V Diff | 排障 | 以原发送进程身份区分并发调用，在同组内独立判左右；用交错、逆序和同名路径验证 | 待拍板 0，未验证 4（用户已验收） |
| 2026-12-11 | [macos-system-fonts-cjk-editor-fit](2026-12-11-macos-system-fonts-cjk-editor-fit.md) | Matcha / bc-gui 字体加载（chrome/fonts.rs、chrome/font_catalog.rs、bc-session prefs） | 排障 | 先问“实际加载了哪几个字体文件”（mac 上一个都没加载）；下伸部被切按“绘制起点 +2 → 基线 → 字形下沿 → 行底”逐像素算，用只影响绘制的 FontTweak 上移 | 待拍板 4，未验证 5（启动耗时已验证） |
| 2026-12-11 | [macos-p4v-open-documents-pairing](2026-12-11-macos-p4v-open-documents-pairing.md) | Matcha / macOS 外部调用入口（LaunchServices 打开文档事件、Info.plist） | 排障 | 系统错误框原文指认 LaunchServices；被调用方自记 argv+odoc、进程表轮询调用方命令，一次复现看清 P4V 用 `open -a` 且文件被拆成两条事件，再配对还原 | 待拍板 3（push 已完成），未验证 8 |
| 2026-12-07 | [merge-origin-master-changelog-conflict](2026-12-07-merge-origin-master-changelog-conflict.md) | Matcha / git 合并（CHANGELOGS.md） | 工具配置 / 版本管理 | 合并前用 `log --stat` 两个方向比，交集就是冲突候选；“双方顶部追加”型冲突两边都留、按日期倒序 | 已拍板 2（12-07），未验证 1（另 1 条部分验证） |
| 2026-12-07 | [toolbar-copy-nav-states-readonly-files](2026-12-07-toolbar-copy-nav-states-readonly-files.md) | Matcha / bc-gui 工具栏与图标、各视图工具栏可用状态、只读属性文件保存 | 新功能 | “按钮可用”＝“命令有目标”，命令和工具栏调用同一个无副作用的目标函数；文件只读属性与“禁止编辑”拆成两个概念 | 待拍板 6，未验证 8 |
