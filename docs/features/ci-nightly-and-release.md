# CI：每日构建与正式发布（GitHub Actions）

> 在 GitHub 托管机器上构建 Windows + macOS 发行包，自动更新 nightly，按指令发布正式版。状态：已实现（2026-12-26 更新）。nightly 已跑通。[v0.1.4 的 Actions 运行](https://github.com/slb1988/Matcha/actions/runs/51813647231)完成了双平台测试和打包，校验时误读仓库的 `assets/icon/`，未打标签。随后用同次构建的原始附件完成[发布](https://github.com/slb1988/Matcha/releases/tag/v0.1.4)并核对下载内容。独立目录修复已在本地验证，待下次正式发布验证线上流程。

## 功能简介

- **nightly**（`.github/workflows/nightly.yml`）：每天北京时间 03:23 检查 master（05:23 再补一次）；自上次成功的 nightly 以来有新提交才构建，否则跳过。Actions 页面 **Run workflow** 可手动触发（手动时总是构建）。构建通过后**滚动更新同一个预发布 Release**：tag 固定为 `nightly`、标题 **Matcha Nightly**，旧的 nightly 被替换，固定下载地址为 `https://github.com/slb1988/Matcha/releases/download/nightly/matcha-nightly-<平台>.zip`。该次运行的 **Artifacts** 里另有带日期和短 SHA 的同款 zip，保留 14 天，便于追溯。
- **release**（`.github/workflows/release.yml`）：只能手动触发。输入版本号和提交，构建两个平台，打注解 tag `v<版本>`，直接创建**公开**的 GitHub Release。
- 两者共用 `.github/workflows/build.yml`：每个平台先跑 `cargo test --workspace --locked --no-fail-fast`（一次列出全部失败；**测试不过就不打包**），再 `cargo xtask dist`（release 构建），把发行目录压成 zip 上传。zip 以 `archive: false` 原样上传，Artifacts 里每项的名字就是 zip 文件名，下载即得 zip（不是 zip 套 zip）。发布 job 用 `download-artifact` 取回时必须加 `skip-decompress: true`，否则 zip 会被自动解开成目录。

| 平台 | runner | 包内容 |
|---|---|---|
| `windows-x86_64` | `windows-latest` | `matcha.exe`、`matcha.com`、`matcha-comp.exe`、`README.txt` |
| `macos-aarch64` | `macos-latest`（Apple Silicon） | `Matcha.app` + `bin/` 两个符号链接 |

发行包随附仓库根目录的 [MITNC-1.0 许可证](../../LICENSE)全文。解压后可在 Windows 的 `README.txt` 末尾或 macOS 的 `Matcha.app/Contents/Resources/LICENSE` 核对。

## 代码地图

| 文件 | 作用 |
|---|---|
| `.github/workflows/build.yml` | 可复用构建（`workflow_call`）：矩阵、缓存（`Swatinem/rust-cache`）、测试、`cargo xtask dist`、压缩、上传 artifact |
| `.github/workflows/nightly.yml` | 定时 + 手动；`check` job 用 `gh run list` 比较上次成功构建的提交；`publish` job 改名为固定文件名、算 `SHA256SUMS.txt`，删掉旧的 `nightly` Release 与 tag 后在本次提交上重建 |
| `.github/workflows/release.yml` | 手动；`prepare` 校验 → `build` → `publish` 打 tag、算 `SHA256SUMS.txt`、建 Release |
| `tools/xtask/src/main.rs` | 发行目录布局（CI 与本地共用，CI 不另写布局） |

## 关键语义

- **版本号只有一个来源**：`Cargo.toml` 的 `[workspace.package] version`（与 `.agents/skills/matcha-publish/config.json` 保持一致），表示“下一个要发的版本”。CI 不改版本号。
- **nightly 命名**：Release 里统一叫 `nightly`——tag `nightly`、资产 `matcha-nightly-windows-x86_64.zip` / `matcha-nightly-macos-aarch64.zip` + `SHA256SUMS.txt`，版本、提交和构建时间写在 Release 说明里。Actions Artifacts 里的 zip 仍带日期和 SHA：`matcha-<Cargo 版本>-nightly.<UTC 日期>.<短 SHA>-<平台>.zip`。程序里显示的仍是 Cargo 版本（如 `0.1.4`）。nightly 是预发布且不标 Latest，不影响正式版的“上一版”判断和发布说明。
- **正式版命名**：`matcha-<版本>-<平台>.zip`，与以往 Release 一致；Windows 另附四个散件，外加 `SHA256SUMS.txt`。zip 顶层是发行目录本身。
- **release 的守卫**（任一不满足就失败，不写远端）：
  1. `version` 形如 `x.y.z`，且**等于该提交 `Cargo.toml` 的版本**（不一致时先在 master 上升版再发）；
  2. `ref`（完整 / 短 SHA 或分支名，默认 `master`）必须在 master 上；
  3. tag `v<version>` 和同名 Release 都不存在。
- **正式版附件检查**：在 runner 临时目录中汇合两个 zip 和四个 Windows 散件，不使用仓库的 `assets/`。打标签前检查名称、数量和非空性；缺件、空文件或多余条目都应阻止发布。`SHA256SUMS.txt` 只列这六个文件，Release 共七个附件。
- **发布说明**：正文直接从第一条变更开始，不加版本对比标题。`notes` 留空时，按上一正式版（Latest）以来的提交标题生成列表，末尾附完整提交对比链接；自写 `notes` 也按此格式提供，工作流原样使用。
- **发布后不自动升版**：CI 不往 master 推提交。发布核验通过后，在本地把 `Cargo.toml` 和 `config.json` 改到下一版，运行 `cargo build -p bcompare` 刷新 `Cargo.lock`，三个文件一起提交。
- **macOS 包未签名、未公证**：从浏览器下载后首次打开会被 Gatekeeper 拦下，到“系统设置 › 隐私与安全性”点“仍要打开”，或执行 `xattr -dr com.apple.quarantine Matcha.app`。
- 与本地 `publish.ps1`（只发 Windows 包）并存；**同一个版本只走一条路**。
- **定时任务避开整点**：GitHub 的 `schedule` 尽力而为，整点负载最高时会延迟甚至丢弃（最初定在 UTC 19:00 时一次都没触发），所以定在 :23，并在两小时后补跑一次；前一次已成功构建同一提交时补跑直接跳过。
- GitHub 对公开仓库：60 天没有提交活动时会自动停用定时 workflow，需在 Actions 页面重新启用。

## 使用与验证

```sh
# 立即跑一次 nightly（不必等定时），完成后更新 nightly Release
gh workflow run nightly.yml
# 下载最新 nightly（固定文件名）
gh release download nightly -p 'matcha-nightly-macos-aarch64.zip'
# 假设当前提交已在远端 master 上、版本为尚未发布的 0.1.5，以下两条二选一：
gh workflow run release.yml -f version=0.1.5 -f ref="$(git rev-parse HEAD)"
# 带自写说明发布（多行 Markdown）
gh workflow run release.yml -f version=0.1.5 -f ref="$(git rev-parse HEAD)" -F notes=@notes.md
# 查看运行与下载 artifact（原样拿到 zip）
gh run list --workflow nightly.yml
gh api repos/slb1988/Matcha/actions/runs/<run-id>/artifacts --jq '.artifacts[] | "\(.id) \(.name)"'
gh api repos/slb1988/Matcha/actions/artifacts/<artifact-id>/zip > <name>.zip
```

> 不要用 `gh run download` 取 mac 包：它会把 zip 自动解开，而且解压时丢掉 `bin/` 下的符号链接（变成 40 字节的普通文件）。浏览器里从 Artifacts 下载、或用上面的 `gh api`，拿到的都是原样 zip，用访达或 `ditto -x -k` 解开即可。

改 workflow 后可用 [actionlint](https://github.com/rhysd/actionlint) 做静态检查：`actionlint .github/workflows/*.yml`。

## 深入阅读

- 发行目录布局：`tools/xtask/src/main.rs` 顶部注释
- 本地 / GitHub 发布流程：`.agents/skills/matcha-publish/SKILL.md`
