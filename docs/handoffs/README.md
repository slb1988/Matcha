# 交接卡索引

一次任务一份，记录做了什么、怎么解决的、替用户做的决定、未结事项。系统怎么工作见 [`docs/maps/`](../maps/README.md)。按日期倒序。

| 日期 | 任务 | 项目 / 系统 | 类型 | 核心思路（一句话） | 未结 |
|---|---|---|---|---|---|
| 2026-12-07 | [merge-origin-master-changelog-conflict](2026-12-07-merge-origin-master-changelog-conflict.md) | Matcha / git 合并（CHANGELOGS.md） | 工具配置 / 版本管理 | 合并前用 `log --stat` 两个方向比，交集就是冲突候选；“双方顶部追加”型冲突两边都留、按日期倒序 | 已拍板 2（12-07），未验证 1（另 1 条部分验证） |
| 2026-12-07 | [toolbar-copy-nav-states-readonly-files](2026-12-07-toolbar-copy-nav-states-readonly-files.md) | Matcha / bc-gui 工具栏与图标、各视图工具栏可用状态、只读属性文件保存 | 新功能 | “按钮可用”＝“命令有目标”，命令和工具栏调用同一个无副作用的目标函数；文件只读属性与“禁止编辑”拆成两个概念 | 待拍板 6，未验证 8 |
