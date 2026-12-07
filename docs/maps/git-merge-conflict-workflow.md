# git 合并冲突处理流程（Matcha 仓库）

这份地图讲 **git 合并（merge）从开始到提交的标准流程**，以及在 Matcha 这个仓库里要额外守的规矩。例子用 2026-12-07 那次真实合并（`561f636`）。来龙去脉见交接卡 [2026-12-07-merge-origin-master-changelog-conflict](../handoffs/2026-12-07-merge-origin-master-changelog-conflict.md)。

## 它是什么

- **职责**：把另一条分支（通常是 `origin/master`，即 GitHub 上的 master 在本地的副本）上的提交并入当前分支；git 自动合并不了的地方（冲突）由人决定结果；最后生成一个有两个父提交的“合并提交”。
- **输入**：当前分支 `HEAD`（ours）、要并入的分支（theirs）、两者的共同祖先 merge-base（base）。
- **输出**：一个新的合并提交，或者（没有分叉时）分支指针直接前移（fast-forward，不产生新提交）。
- **在整体里的位置**：`git pull` = `git fetch` + `git merge`（或 `git rebase`，看 `pull.rebase` 配置；本机未设，默认 merge）。“更新代码”本质就是 fetch + 合并。
- **容易混淆的**：
  - **merge vs rebase**：merge 保留两条线、加一个合并提交，不改已有提交；rebase 把本地提交逐个“重放”到对方最新提交之上，改写本地提交的 hash，历史变成直线。已推送的提交不要 rebase。
  - **ours/theirs 在 rebase 里是反的**：merge 时 ours = 当前分支，theirs = 被并入的；rebase 时 ours = 上游（你正在重放到它上面），theirs = 你自己的提交。
  - **fetch vs pull**：fetch 只更新 `origin/master` 这个远端跟踪引用，不动你的分支和工作区；pull 才会合并。

## 总览：标准流程

```mermaid
flowchart TD
    A["1 预检<br/>git status --short"] --> B{工作区干净?}
    B -- 否 --> B1["单独提交 / git stash / 放弃改动"]
    B1 --> C
    B -- 是 --> C["2 拉取<br/>git fetch origin"]
    C --> D["3 摸底<br/>rev-list --left-right --count<br/>log --stat 两个方向<br/>merge-base"]
    D --> E{"右边(远端领先)=0?"}
    E -- 是 --> Z0["无需合并"]
    D --> F{"左边(本地领先)=0?"}
    F -- 是 --> Z1["fast-forward<br/>git merge --ff-only origin/master"]
    E -- 否 --> G["4 合并<br/>git merge origin/master"]
    G --> H{有冲突?}
    H -- 否 --> K
    H -- 是 --> I["5 列冲突文件<br/>git diff --name-only --diff-filter=U"]
    I --> J["6 逐个解决<br/>理解两边意图→编辑→去标记"]
    J --> J2["git add 文件"]
    J2 --> J3{还有 U 文件?}
    J3 -- 是 --> J
    J3 -- 否 --> K["7 验证<br/>无残留标记 + 编译 + 测试"]
    K --> K1{通过?}
    K1 -- 否 --> J
    K1 -- 否, 想放弃 --> AB["git merge --abort<br/>回到合并前"]
    K1 -- 是 --> L["8 提交<br/>git commit"]
    L --> M["9 审计<br/>git show --remerge-diff / --cc"]
    M --> N["10 推送(需用户确认)<br/>git push"]
```

每一步的命令和判断依据：

| 步骤 | 命令 | 看什么 / 为什么 |
|---|---|---|
| 1 预检 | `git status --short` | 有未提交改动时：若和对方改动的文件重叠，git 会拒绝合并（`Your local changes to the following files would be overwritten by merge`）；不重叠时能合，但脏改动会和合并结果混在一起，出问题难分清。所以先清干净 |
| 2 拉取 | `git fetch origin` | 只更新 `origin/master`。**没有输出 = 远端没有新东西** |
| 3 摸底 | `git rev-list --left-right --count master...origin/master` | 输出 `左	右`：左 = 本地有远端没有的提交数，右 = 远端有本地没有的提交数。`0 N` → 可快进；`N 0` → 只需推送；`M N` → 分叉，要真合并 |
| | `git log --oneline --stat master..origin/master` 和 `origin/master..master` | 两边各改了哪些文件。**交集就是可能冲突的文件**，合并前就能预判 |
| | `git merge-base master origin/master` | 分叉点（三方合并里的 base） |
| 4 合并 | `git merge origin/master`（`--no-edit` 用默认信息） | 输出 `CONFLICT (content): Merge conflict in X` 的就是冲突文件 |
| 5 列冲突 | `git status --short` 或 `git diff --name-only --diff-filter=U` | 状态码见下面“核心概念” |
| 6 解决 | 编辑文件；`git add 文件` | `git add` 的含义是“这个文件我解决完了” |
| 7 验证 | `grep -n '^<<<<<<<\|^=======\|^>>>>>>>' 文件`；`git diff --cached --check`；编译；测试 | git **不会**阻止你 add 带标记的文件，要自己查 |
| 8 提交 | `git commit`（合并中不带 `-m` 会用 `.git/MERGE_MSG` 作默认信息） | 提交后 `.git/MERGE_HEAD` 被删除，合并状态结束 |
| 9 审计 | `git show --remerge-diff <合并提交>`；**本仓库另加** `powershell -ExecutionPolicy Bypass -File tools/check-changelog.ps1` | remerge-diff 只显示“人在 git 自动结果之上改了什么”；CHANGELOG 检查见下一节 |
| 10 推送 | `git push` | 本仓库需用户确认（`AGENTS.md:15`） |

## 本仓库的特例：CHANGELOGS.md 自动合并 + review（2026-12-07 起）

`.gitattributes` 里 `CHANGELOGS.md merge=union`（`git check-attr merge -- CHANGELOGS.md` → `CHANGELOGS.md: merge: union`）。union 驱动在冲突块里不写标记，而是**先放 ours 的行、再放 theirs 的行**；两边相同的行（比如同一个日期标题）会对齐成一份。所以 `CHANGELOGS.md` 不会再出现在 `UU` 列表里，合并若没有别的冲突会**直接自动提交**。代价是 union 出错不报错，于是 `AGENTS.md:21` 要求每次合并后跑检查脚本。

```mermaid
flowchart TD
    M["git merge / pull / rebase"] --> U["CHANGELOGS.md 走 union<br/>ours 行在前, theirs 行在后, 不报冲突"]
    U --> O{其他文件有冲突?}
    O -- 是 --> H["照常手工解决 → git add"]
    H --> C
    O -- 否 --> AC["git 自动生成合并提交"]
    AC --> C["check-changelog.ps1"]
    C --> R{exit 0?}
    R -- 是 --> D["完成（仍需编译 + 测试）"]
    R -- 否 --> T["整理: 同日期并一段, 新日期在上,<br/>补标题前空行, 条目内容不改"]
    T --> A{合并提交已推送?}
    A -- 否 --> AM["git commit --amend 并入合并提交"]
    A -- 是 --> FX["单独提交 docs(changelog): …"]
    AM --> C
    FX --> C
```

`tools/check-changelog.ps1` 查四件事（证据：`tools/check-changelog.ps1:21`、`:26`、`:29`、`:34`）：

| 检查 | 报错原文 | union 什么时候会造成它 |
|---|---|---|
| 残留冲突标记（`<<<<<<<` / `=======` / `>>>>>>>` / `\|\|\|\|\|\|\|` 开头） | `N: leftover conflict marker: …` | union 本身不会；驱动被绕过（例如 `.gitattributes` 不在当前提交里）时会 |
| 重复日期标题 | `N: duplicate section '## D' (first at line M)` | 两边加的日期段不在同一位置对齐时 |
| 日期不是倒序 | `N: '## D' is newer than '## P' above it (line M)` | 对方（theirs）加的日期比我方新：union 固定 ours 在前 |
| 日期标题前没有空行 | `N: no blank line before '## D' …` | union 拼接时经常吞掉段间空行 |

2026-12-07 的三个实验（详见交接卡“后续”）：重放 `3052792`+`6118b61` → 自动合并成功，只比手工结果少一个空行；两边同日期各加一条 → 正确地并成一段；对方日期更新 → 顺序错 + 重复，脚本报出。

## 核心概念

### 三方合并（three-way merge）
- **定义**：git 拿 base、ours、theirs 三个版本逐块比较。某块只有一边相对 base 改了 → 用改了的那边；两边改成一样 → 用它；**两边相对 base 改得不一样且位置重叠/相邻** → 冲突。
- **为什么需要 base**：没有 base，git 分不清“A 加了一行”还是“B 删了一行”。
- **证据**：这次的 base 是 `f237f8b`（`git merge-base master origin/master` 输出）。`README.md` 只有远端改了 → 自动取远端；`CHANGELOGS.md` 两边都在第 4 行之后插入 → 冲突。

### 冲突类型（看 `git status --short` 前两列）
| 码 | 含义 | 常见解法 |
|---|---|---|
| `UU` | 两边都修改（both modified） | 最常见；编辑合并 |
| `AA` | 两边都新增了同名文件 | 合并内容或改名 |
| `UD` / `DU` | 一边改、一边删（modify/delete） | 先搞清为什么删；保留用 `git add`，删除用 `git rm` |
| `M `（左列） | 已自动合并并已暂存 | 不需要处理，但建议看一眼 |

这次：`UU CHANGELOGS.md`，其余 4 个是 `M `。

### 冲突标记
```
<<<<<<< HEAD
（ours：当前分支的版本）
||||||| merged common ancestors      ← 只有 conflictstyle=diff3/zdiff3 才有
（base：分叉点的版本）
=======
（theirs：被并入分支的版本）
>>>>>>> origin/master
```
- 本机 `merge.conflictstyle` 未设置（默认 `merge`），所以这次冲突块里**没有 base 段**。推荐 `git config --global merge.conflictstyle zdiff3`（git ≥ 2.35），看得到 base 才判断得出“谁改了什么”。
- 对已经处于冲突状态的文件，可以临时换风格重新生成：`git checkout --conflict=diff3 -- 文件`（会覆盖你已做的编辑）。

### 索引的 stage 1/2/3
- **定义**：冲突期间，索引里同一路径同时存三份：stage 1 = base，stage 2 = ours，stage 3 = theirs；正常文件是 stage 0。
- **为什么重要**：`git add 文件` 的实际效果是“用工作区文件写入 stage 0、清掉 1/2/3”——这就是“标记为已解决”。`git status` 里的 `U` 就是“这个路径还有 1/2/3”。
- **命令**：`git ls-files -u`（列出未合并条目及其 stage）；`git show :1:CHANGELOGS.md` / `:2:` / `:3:` 分别取三个版本；`git checkout --ours -- 文件` / `--theirs` 整体取某一边。

```mermaid
stateDiagram-v2
    [*] --> Stage0: 合并前（正常跟踪）
    Stage0 --> Unmerged: git merge 冲突<br/>写入 stage 1/2/3<br/>工作区写入带标记的文件
    Unmerged --> Unmerged: 编辑工作区文件<br/>（索引不变，仍是 U）
    Unmerged --> Resolved: git add 文件<br/>（写 stage 0，删 1/2/3）
    Resolved --> Unmerged: git checkout -m -- 文件<br/>（重新制造冲突）
    Resolved --> Committed: git commit<br/>（全部路径都 Resolved 才允许）
    Unmerged --> Stage0: git merge --abort
    Resolved --> Stage0: git merge --abort
    Committed --> [*]
```

### 合并状态文件
- `.git/MERGE_HEAD`：存被并入的提交 hash。它存在 = “正在合并中”，`git status` 会显示 `You have unmerged paths` 或 `All conflicts fixed but you are still merging`。
- `.git/MERGE_MSG`：默认合并提交信息（如 `Merge remote-tracking branch 'origin/master'`）。
- `git merge --abort`：用 `ORIG_HEAD` 把 HEAD、索引、工作区恢复到合并前。合并前工作区若有脏改动，abort 不一定能完整恢复——这也是第 1 步要清干净的原因之一。

### 合并提交
- 有两个父提交：第一父 = 合并时的 HEAD（ours），第二父 = 被并入的提交。这次 `561f636` 的父提交是 `5b6d39e`（本地）和 `6118b61`（远端），由 `git log -1 --format='%H %P' 561f636` 证实。
- `git log --first-parent` 只沿第一父走，能看到“本分支视角”的历史。
- 审计：`git show 合并提交` 默认是 `--cc`（只显示相对两个父提交都不同的块）；`git show --remerge-diff`（git ≥ 2.36，本机 2.45.1）显示“git 自动合并（含冲突标记）→ 最终提交”的差别，即人工动了什么。

### 语义冲突
- 文本上没冲突、git 自动合并成功，但合并后代码不对。例：A 改了函数名，B 在别处新增了对旧名的调用 → 合并后编译失败。
- 只有编译和测试能发现，所以合并提交前必须编译 + 测试（`AGENTS.md:16`）。

### 换行符警告
- `warning: in the working copy of 'X', LF will be replaced by CRLF the next time Git touches it`：本机 `core.autocrlf=true` 的正常提示，与冲突无关，可忽略。

## 主路径：2026-12-07 这次合并

```mermaid
gitGraph
    commit id: "f237f8b update version (base)"
    branch origin-master
    commit id: "ec4c668 README"
    commit id: "fa70164 perf(table)"
    commit id: "6118b61 docs(readme)"
    checkout main
    commit id: "f133940 feat(gui) icons"
    commit id: "b5b9cdc fix(hex) copy"
    commit id: "3052792 feat(gui) read-only"
    commit id: "5b6d39e chore Cargo.lock"
    merge origin-master id: "561f636 merge"
```

（图中 `main` 即本地 `master`，`origin-master` 即 `origin/master`；mermaid 的 gitGraph 默认主干名为 main。）

```mermaid
sequenceDiagram
    participant U as 操作者
    participant WT as 工作区
    participant IDX as 索引
    participant REF as refs(HEAD/origin/master)
    U->>REF: git fetch origin（无输出，origin/master 仍是 6118b61）
    U->>REF: rev-list --left-right --count → 3 3（分叉）
    U->>IDX: git add Cargo.lock
    U->>REF: git commit → 5b6d39e（HEAD 前移）
    U->>REF: git merge --no-edit origin/master
    REF->>IDX: README/align.rs/demand_access.rs/table-compare.md 自动合并，写 stage 0
    REF->>IDX: CHANGELOGS.md 写 stage 1/2/3（UU）
    REF->>WT: CHANGELOGS.md 写入冲突标记（第 5/13/17 行）
    REF->>REF: 写 .git/MERGE_HEAD=6118b61
    U->>WT: sed 去标记（两边都留，12-07 在上）
    U->>WT: dev-build.ps1 + cargo test -p bc-engine-table（全通过）
    U->>IDX: git add CHANGELOGS.md（写 stage 0）
    U->>REF: git commit --no-edit → 75d7c0f（删 MERGE_HEAD）
    U->>REF: git commit --amend（加署名）→ 561f636
    Note over REF: 之后 14:38:25 本机 push，origin/master=561f636
```

逐跳说明（命令原文见交接卡“逐步复现”）：

1. **预检**：`git status --short` → ` M Cargo.lock`。工作区不干净；lock 只是版本号 0.1.3→0.1.4（`Cargo.toml:6` 已是 `0.1.4`）。
2. **拉取 + 摸底**：`fetch` 无输出；计数 `3	3`；`log --stat` 显示远端改了 `CHANGELOGS.md`、`README.md`、`crates/bc-engine-table/src/align.rs`、`crates/bc-engine-table/tests/demand_access.rs`、`docs/features/table-compare.md`；本地提交也都改过 `CHANGELOGS.md` → 预判冲突只在 `CHANGELOGS.md`。
3. **清工作区**：单独提交 lock → `5b6d39e`。
4. **合并**：`CONFLICT (content): Merge conflict in CHANGELOGS.md`；状态 `UU CHANGELOGS.md`，其余 `M `。
5. **看冲突**：`CHANGELOGS.md` 第 5 行 `<<<<<<< HEAD`，6–12 行本地 `## 2026-12-07` 三条，13 行 `=======`，14–16 行远端 `## 2026-11-28` 一条，17 行 `>>>>>>> origin/master`。
6. **解决**：依据 `CHANGELOGS.md:3`“最新在最上”，两边都留、12-07 在上；去标记后结构是 `CHANGELOGS.md:5`（12-07）→ `:13`（11-28）→ `:17`（11-26）。
7. **验证**：残留标记数 `0`；`tools/dev-build.ps1` 通过；`cargo test -p bc-engine-table` 全部 ok。
8. **提交**：`git add CHANGELOGS.md` → `git commit --no-edit` → `75d7c0f`；计数 `5	0`。
9. **amend** 加署名 → `561f636`。
10. **审计（事后）**：`git show --remerge-diff 561f636` 只列 `CHANGELOGS.md`：删 `<<<<<<<`、`>>>>>>>` 两行，`=======` 变空行——人工只做了去标记。

### 分支 / 失败路径

```mermaid
flowchart TD
    S["git merge origin/master"] --> R1{"error: Your local changes ... would be overwritten"}
    R1 -- 出现 --> F1["合并根本没开始；状态未变<br/>→ 提交或 git stash 后重来"]
    S --> R2{冲突太复杂/解错了}
    R2 -- 想重来 --> F2["git merge --abort<br/>（或某个文件：git checkout -m -- 文件）"]
    S --> R3{解完编译/测试失败}
    R3 -- 是 --> F3["不提交（AGENTS.md:16）<br/>继续改，或 abort"]
    S --> R4{已提交才发现解错}
    R4 -- 未推送 --> F4["修改后 git commit --amend<br/>或 git reset --hard ORIG_HEAD 重做"]
    R4 -- 已推送 --> F5["新提交修正<br/>（必要时 git revert -m 1 合并提交）"]
```

## 不变量

| 规则 | 破坏了会怎样 |
|---|---|
| 合并开始前工作区干净（至少和对方改动不重叠） | 重叠 → git 拒绝合并；不重叠 → 脏改动混进合并结果，`merge --abort` 也可能恢复不干净 |
| 提交前**没有残留冲突标记** | git 允许 add 带标记的文件；标记进了提交 → 代码编译失败，或 Markdown/配置文件里出现 `<<<<<<<` 垃圾 |
| 合并提交前编译 + 测试通过（`AGENTS.md:16`） | 语义冲突带进 master |
| 解冲突时**理解两边意图**，不无脑取一边 | 用 `--ours`/`--theirs` 整体取一边会静默丢掉对方的改动，而且不报任何错 |
| 已推送的提交不 rebase、不 amend | 改写已共享的历史，别人再 pull 会产生重复提交或冲突 |
| 本仓库只暂存自己的改动，不 `git add -A` | 有并发会话在同一工作区改文件，`-A` 会把别人做了一半的改动提交进去 |
| 合并 / 推送需用户确认（`AGENTS.md:9`、`AGENTS.md:15`） | 违反项目纪律 |
| `CHANGELOGS.md` 新的在上（`CHANGELOGS.md:3`） | 解冲突时顺序放反 = 文档错误 |
| 每次 merge / pull / rebase 后跑 `tools/check-changelog.ps1` 且 exit 0（`AGENTS.md:21`） | union 不报冲突，重复日期标题、顺序颠倒、标题粘在上一条后面都会静默进入提交 |

## 决策与取舍

| 决定 | 谁定的 | 取舍 | 出处 |
|---|---|---|---|
| 用 merge 而非 rebase | 用户（原话“合并”）+ AI 落实 | merge 不改写本地提交、一次解完所有冲突；代价是历史里多一个合并提交。rebase 历史直线，但改写 hash、冲突要逐个提交解 | [交接卡](../handoffs/2026-12-07-merge-origin-master-changelog-conflict.md) 决定 2 |
| 脏 `Cargo.lock` 先单独提交，不 stash | AI | 独立有意义的改动 → 独立提交（`AGENTS.md:14`）；stash/pop 多一步且 pop 可能冲突 | 交接卡决定 1 |
| CHANGELOG 冲突两边都留、按日期倒序 | AI（依据 `CHANGELOGS.md:3`） | 两边是不同改动的记录，没有二选一的理由 | 交接卡决定 3 |
| 用 sed 机械去标记 | AI | 快，但必须先 grep 确认 `=======` 只出现在冲突里 | 交接卡决定 4 |
| 验证只做 bcompare 编译 + bc-engine-table 测试 | AI | 远端代码改动只在 bc-engine-table；全量测试慢。代价：可能漏掉跨 crate 影响 | 交接卡决定 5 |
| **`CHANGELOGS.md` 用 `merge=union` 自动合并，合并后跑 `tools/check-changelog.ps1` review，必要时整理**（`.gitattributes`、`AGENTS.md:18`–`22`，提交 `0789bc5`） | **用户（2026-12-07）**；AI 当初推荐不配，被否 | 省掉每次手工解 CHANGELOG 冲突；union“出错不报”的缺点由强制 review 兜底。实验：同日期两边追加 → union 自动并成一段（正确）；对方日期更新 → 顺序错 + 重复标题，脚本报出 | [交接卡](../handoffs/2026-12-07-merge-origin-master-changelog-conflict.md)“需要我拍板”1 ✅、“后续” |
| 合并 `CHANGELOGS.md` 里 5 个重复的 `## 2026-11-15`；不改 `fa70164` 那条的 `## 2026-11-20` 日期 | **用户（2026-12-07）**拍板整理；“不改已有日期”由 AI 定 | 只删标题不动条目（`dcee38f`，8 行删除）；日期标工作日还是提交日无法判断，保持原样 | 交接卡“需要我拍板”2 ✅ |
| 不开 rerere | AI（2026-12-07） | rerere 复用“同一个冲突”的解法，CHANGELOG 每次冲突内容都不同，用不上；union 已覆盖 | 交接卡“需要我拍板”1 |
| 本机 `merge.conflictstyle` 保持默认 | 从配置推断（没人改过） | 默认风格看不到 base 段；推荐 zdiff3，但属于个人全局配置，没改 | 本地图“冲突标记”一节 |

## 待决与未验证

- 未验证：合并后全 workspace `cargo test` 通过 → [交接卡 未验证 1](../handoffs/2026-12-07-merge-origin-master-changelog-conflict.md)
- 部分验证：自动合并文件语义正确（remerge-diff 已证明人工只动了 CHANGELOG；语义只由编译 + 单 crate 测试担保）→ [交接卡 未验证 2](../handoffs/2026-12-07-merge-origin-master-changelog-conflict.md)

## 怎么亲眼看到它工作

不用动 master，用一个临时分支 + 临时 worktree 复现一次冲突：

```bash
cd /d/Github/Matcha
git worktree add ../matcha-merge-lab f237f8b        # 从这次的分叉点开一个独立目录
cd ../matcha-merge-lab
git switch -c lab-ours 3052792                     # 本地侧
git merge --no-edit 6118b61                        # 并入远端侧
```
预期输出：
```
Auto-merging CHANGELOGS.md
CONFLICT (content): Merge conflict in CHANGELOGS.md
Automatic merge failed; fix conflicts and then commit the result.
```
接着观察：
```bash
git status --short
git ls-files -u
for s in 1 2 3; do echo "stage $s: $(git show :$s:CHANGELOGS.md | grep -m1 '^## ')"; done
cat "$(git rev-parse --git-path MERGE_HEAD)"     # worktree 里 .git 是文件，要用 rev-parse 找真实路径
git checkout --conflict=zdiff3 -- CHANGELOGS.md  # 换成带 base 段的标记
grep -n '^<<<<<<<\|^|||||||\|^=======\|^>>>>>>>' CHANGELOGS.md
git merge --abort                                # 放弃，回到 3052792
git log --oneline -1
```
2026-12-07 实际跑出的输出：
```
UU CHANGELOGS.md
M  README.md
M  crates/bc-engine-table/src/align.rs
M  crates/bc-engine-table/tests/demand_access.rs
M  docs/features/table-compare.md
100644 ffb2413bd6e2986de7198797e1968010ceff6f42 1	CHANGELOGS.md
100644 4709e6957c24eee4b441184f406563e8e2e801e0 2	CHANGELOGS.md
100644 54424fa65f0cd7f5cf81c5d85392a7fb4ca7e38f 3	CHANGELOGS.md
stage 1: ## 2026-11-26
stage 2: ## 2026-12-07
stage 3: ## 2026-11-28
6118b6154efb1fbfea697657e78a76b4d2b3732a
5:<<<<<<< ours
13:||||||| base
14:=======
18:>>>>>>> theirs
3052792 feat(gui): read-only files stay editable; saving asks before clearing the attribute
```
读法：
- 三个 stage 的第一个日期标题分别是 base（11-26）、ours（12-07）、theirs（11-28），对上“stage 1/2/3”的定义。
- zdiff3 风格下 `||||||| base`（第 13 行）和 `=======`（第 14 行）之间是**空的**：base 在这个位置什么都没有，说明两边都是纯新增。看到空 base 段，就可以放心“两边都留”。这正是默认风格（没有 base 段）看不出来的信息。
做完清理：
```bash
cd /d/Github/Matcha
git worktree remove ../matcha-merge-lab
git branch -D lab-ours
```
（注：这个复现里 ours 是 `3052792`，没有 lock 提交，所以不会涉及 `Cargo.lock`；它也早于 `.gitattributes`（`0789bc5`），所以冲突照样出现。想看 union 的效果，在 `git merge` 之前先执行 `echo 'CHANGELOGS.md merge=union' > .gitattributes`，预期输出变成 `Merge made by the 'ort' strategy.`，再跑 `powershell -ExecutionPolicy Bypass -File /d/Github/Matcha/tools/check-changelog.ps1 -Path CHANGELOGS.md`——因为是旧提交，会报出当时那 4 个重复的 `## 2026-11-15`。）

## 相关文档

- `AGENTS.md`：分支纪律（第 9 行）、提交纪律（第 13–16 行）、合并纪律（第 18–22 行）
- `.gitattributes`：`CHANGELOGS.md merge=union`
- `tools/check-changelog.ps1`：合并后 review `CHANGELOGS.md` 的检查脚本
- `CHANGELOGS.md:3`：“最新在最上”规则

## 相关交接卡

- 2026-12-07 [merge-origin-master-changelog-conflict](../handoffs/2026-12-07-merge-origin-master-changelog-conflict.md)：把 origin/master 的 3 个提交合进本地 master，手工解 `CHANGELOGS.md` 的“双方顶部追加”冲突，单独提交了 `Cargo.lock`。
