# AGENTS.md

Rust workspace：Matcha（Beyond Compare 风格比较工具）。主程序为 `apps/bcompare`，产出可执行文件 `matcha`。

## 分支纪律

- **不要随便创建分支**。默认在当前分支（通常是 `master`）上直接工作。
- 只有在用户明确要求时才创建新分支；创建前先说明理由并征得同意。
- 合并、推送等破坏性/发布性操作同样先确认再执行。

## 提交纪律

- **每次修改告一段落就自动提交一版**，不用等用户提醒：一个逻辑完整的改动（代码 + 测试 + feature 文档 + `CHANGELOGS.md`）编译通过、相关测试通过后，立即在当前分支 `git commit`。
- 一次提交只放一件事；提交信息用 Conventional Commits 风格（`feat(gui): …`、`fix(text): …`）。
- 自动提交**只到本地 commit**；`git push` 仍需用户明确要求或确认。
- 构建或测试失败时不提交，先修复。
- **只格式化本次改动的文件**：`rustfmt --config skip_children=true <改动的 .rs 文件…>`（仓库根有 `rustfmt.toml`，edition 自动生效；可先加 `--check` 预览）。不要跑整 crate / 整 workspace 的 `cargo fmt`：仓库里有不少未格式化的旧文件，会被一起改掉，混进本次提交。`skip_children` 防止从 `lib.rs`、`mod.rs` 顺着 `mod` 声明格式化到子模块。提交前用 `git status --short` 确认只动了该动的文件。

## 合并纪律

- **`CHANGELOGS.md` 冲突先自动处理**：`.gitattributes` 把它设为 `merge=union`，两边追加的条目都保留，git 不再报冲突（merge / pull / rebase / cherry-pick 都生效），合并会直接自动提交。
- **每次合并后必须 review `CHANGELOGS.md`**（不论有没有冲突）：运行 `powershell -ExecutionPolicy Bypass -File tools/check-changelog.ps1`（查残留冲突标记、重复日期标题、日期未按倒序、标题前缺空行），再看 `git diff ORIG_HEAD -- CHANGELOGS.md` 确认条目没被拼坏。有问题就整理：同日期并成一段、新日期在上、条目内容不改；合并提交未推送时用 `git commit --amend` 并入，已推送则单独提交 `docs(changelog): …`。
- 其他文件的冲突照常手工解决：先看两边改动意图，解完编译 + 相关测试通过再提交合并。

## 文档纪律

- **每次变动更新 `CHANGELOGS.md`**（仓库根目录，最新在最上）。
- **功能文档在 `docs/features/`**：每个用户可感知的功能一篇（索引与维护约定见 `docs/features/README.md`）。这是 AI/新人了解功能的入口：先读这里，再按链接进 crate README 与 ADR。
- **新功能落地前**：先建/更新对应 feature 文档（功能简介、验收方式），再写代码；文件名 kebab-case，尽量与 openspec change 同名。
- **功能行为变化时**（语义、开关、退出码、UI 交互、文件格式任一）：同一次提交同步更新对应 feature 文档；文档与代码冲突视为缺陷。
- **分工不双写**：feature 文档只写功能全貌+代码地图；crate 内部 API 留在 `crates/*/README.md`，决策原因留在 `docs/decisions/`，参考工具对齐证据留在 `docs/reference-parity/`。

## 编译发布纪律

- **每次修改完成后自动编译 debug 版**（无需用户再要求）：每完成一个可编译的逻辑阶段（而非攒一大堆改动）就执行

  ```powershell
  powershell -ExecutionPolicy Bypass -File tools/dev-build.ps1
  ```

  - 等价于 `cargo build -p bcompare`，产物 `target\debug\matcha.exe`；不打包、不改版本号。
  - 脚本会先自动结束从本仓库 `target\debug\` 运行的 `matcha` 进程（否则 exe 被占用导致链接失败）；release/dist/安装版不受影响。
- 构建失败必须当场修复，不要把编译错误留给下一阶段。
- release 构建与打包只在需要时执行（用户要求发布/打包时）：`cargo build --release -p bcompare`；完整发布包（含 `matcha-comp`/`matcha-compc`、按平台布局组装到 `target/dist/`）用 `cargo xtask dist`。
- **本地发布的交付位置**：macOS 为 `/Applications/Matcha.app`，Windows 为 `D:\Program Files\Matcha`。按 [matcha-publish](.agents/skills/matcha-publish/SKILL.md) 自动覆盖安装并核对，不用再次询问。`target/dist/`（或沙箱 `CARGO_TARGET_DIR`）只是中间产物；普通 debug 编译或明确要求「只打包、不安装」时不更新安装目录。

## 常用命令

- 构建（release）：`cargo build --release`
- 测试：`cargo test`
- 日常编译（debug）：`powershell -ExecutionPolicy Bypass -File tools/dev-build.ps1`
- 发布打包：`cargo xtask dist`（`--debug` 打 debug 包）
- 发布到 GitHub Releases：`powershell -ExecutionPolicy Bypass -File .agents/skills/matcha-publish/publish.ps1`（版本号见 `.agents/skills/matcha-publish/config.json`，发布成功后最后一位自动 +1 并同步 workspace 版本；`-DryRun` 只检查不发布）

## 常用文档入口

- 功能索引：`docs/features/README.md`（文本/文件夹/表格比较、CLI 与脚本、报告、会话与格式、GUI 架构）
- CLI 速查：`.agents/skills/matcha-cli/SKILL.md`
- 项目总览：`README.md`；决策记录：`docs/decisions/`
