# CI：每日构建与正式发布（GitHub Actions）

> 在 GitHub 托管机器上构建 Windows + macOS 发行包：每天自动出 nightly，按指令把指定提交发布成正式 Release。状态：已实现（本地验证：actionlint 静态检查、mac 打包与 zip 内容、版本 / 提交 / tag 校验与发布说明生成；release 工作流尚未实际运行）（2026-12-13 更新；GitHub 上 nightly 双平台已跑通：Windows 1110 个测试 / mac 全部通过，两个 zip 内容已核对）

## 功能简介

- **nightly**（`.github/workflows/nightly.yml`）：每天北京时间 03:00 检查 master；自上次成功的 nightly 以来有新提交才构建，否则跳过。Actions 页面 **Run workflow** 可手动触发（手动时总是构建）。产物放在该次运行的 **Artifacts** 里，保留 14 天；不打 tag、不建 Release。
- **release**（`.github/workflows/release.yml`）：只能手动触发。输入版本号和提交，构建两个平台，打注解 tag `v<版本>`，直接创建**公开**的 GitHub Release。
- 两者共用 `.github/workflows/build.yml`：每个平台先跑 `cargo test --workspace --locked --no-fail-fast`（一次列出全部失败；**测试不过就不打包**），再 `cargo xtask dist`（release 构建），把发行目录压成 zip 上传。zip 以 `archive: false` 原样上传，Artifacts 里每项的名字就是 zip 文件名，下载即得 zip（不是 zip 套 zip）。

| 平台 | runner | 包内容 |
|---|---|---|
| `windows-x86_64` | `windows-latest` | `matcha.exe`、`matcha.com`、`matcha-comp.exe`、`README.txt` |
| `macos-aarch64` | `macos-latest`（Apple Silicon） | `Matcha.app` + `bin/` 两个符号链接 |

## 代码地图

| 文件 | 作用 |
|---|---|
| `.github/workflows/build.yml` | 可复用构建（`workflow_call`）：矩阵、缓存（`Swatinem/rust-cache`）、测试、`cargo xtask dist`、压缩、上传 artifact |
| `.github/workflows/nightly.yml` | 定时 + 手动；`check` job 用 `gh run list` 比较上次成功构建的提交 |
| `.github/workflows/release.yml` | 手动；`prepare` 校验 → `build` → `publish` 打 tag、算 `SHA256SUMS.txt`、建 Release |
| `tools/xtask/src/main.rs` | 发行目录布局（CI 与本地共用，CI 不另写布局） |

## 关键语义

- **版本号只有一个来源**：`Cargo.toml` 的 `[workspace.package] version`（与 `.agents/skills/matcha-publish/config.json` 保持一致），表示“下一个要发的版本”。CI 不改版本号。
- **nightly 命名**：`matcha-<Cargo 版本>-nightly.<UTC 日期>.<短 SHA>-<平台>.zip`，例如 `matcha-0.1.4-nightly.20261213.9af1005-macos-aarch64.zip`。程序里显示的仍是 `0.1.4`，日期和 SHA 只在文件名里。
- **正式版命名**：`matcha-<版本>-<平台>.zip`，与以往 Release 一致；Windows 另附四个散件，外加 `SHA256SUMS.txt`。zip 顶层是发行目录本身。
- **release 的守卫**（任一不满足就失败，不写远端）：
  1. `version` 形如 `x.y.z`，且**等于该提交 `Cargo.toml` 的版本**（不一致时先在 master 上升版再发）；
  2. `ref`（完整 / 短 SHA 或分支名，默认 `master`）必须在 master 上；
  3. tag `v<version>` 和同名 Release 都不存在。
- **发布说明**：`notes` 输入非空就原样使用；留空则按“上一正式版（Latest）到本提交”的提交标题生成，正文以 `## 相较 <上版> 的变化` 开头，末尾附对比链接。
- **发布后不自动升版**：CI 不往 master 推提交。发完回到本地把 `Cargo.toml` 和 `config.json` 改到下一版并提交。
- **macOS 包未签名、未公证**：从浏览器下载后首次打开会被 Gatekeeper 拦下，到“系统设置 › 隐私与安全性”点“仍要打开”，或执行 `xattr -dr com.apple.quarantine Matcha.app`。
- 与本地 `publish.ps1`（只发 Windows 包）并存；**同一个版本只走一条路**。
- GitHub 对公开仓库：60 天没有提交活动时会自动停用定时 workflow，需在 Actions 页面重新启用。

## 使用与验证

```sh
# 立即跑一次 nightly（不必等定时）
gh workflow run nightly.yml
# 把某个提交（如 nightly 文件名里的短 SHA）发布成 v0.1.4
gh workflow run release.yml -f version=0.1.4 -f ref=9af1005
# 带自写说明发布（多行 Markdown）
gh workflow run release.yml -f version=0.1.4 -f notes="$(cat notes.md)"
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
