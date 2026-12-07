# 提案：消除数学摘要 Step 6 风格漏检、M21 习题误报及 `verify` 断链越界归因

Owner: Xingtong Chen

| 项目 | 值 |
|---|---|
| **状态** | 经审草案 — 已根据 Astra（`gpt-6.2-astra`，`high`，会话 `01a242b8-395c-7f91-920e-e2c4fc598d5e`，2026-12-04）审计修订：采纳全部实 bug，驳回过度设计与过度防御建议（`§5`）；待实现 |
| **日期** | 2026-12-04 |
| **代码基线** | `zt-check 0.24.0`，`zt-digest 0.67.0`，`zt-digest-base 5.13.1`，`zt-math-digest 5.15.1` |
| **实证基线** | 《Principles of Mathematical Analysis》（第 3 版，Walter Rudin，1976；`rudin1976principles`）全书 11 章 + 参考文献完整跑批结果（实时库 `D:\zt`，写入闸门处于 `stage advisory` 模式：共 `5,229` 张卡、`429` 个模型、`418` 个术语、`11` 张理论卡，覆盖率 `3079/3079 = 100%`） |
| **英文版** | [`docs/math-digest-step6-m21-audit-fixes-proposal.md`](math-digest-step6-m21-audit-fixes-proposal.md)（共享决策编号 `F1`–`F4` 与章节编号 `§0`–`§5`） |
| **相关文档** | [`docs/math-digest-p1a-design.md`](math-digest-p1a-design.md)、[`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md)、[`docs/agents/workflow-principles.md`](agents/workflow-principles.md)、[`docs/digest-reliability-delivery-status.md`](digest-reliability-delivery-status.md) |

---

## 0. 摘要（Executive Summary）

在 `/zt-math-digest-swarm` 对《Baby Rudin》（`rudin1976principles`）全书 11 章的完整摘要运行中，Step `0a`–`5d` 全部完成：原文覆盖率 `100%`（`3079/3079`），层规则硬故障 `0`，非自足模型 `0/429`，本书断链 `0`。但在 Step `6`（`6a step6-plan`、`6c step6-finish`）与 Step `6d`（`verify`）处暴露出上游产出与终检闸门之间的**三类结构性失配**：

1. **15 处 `blocked` 故障阻断首次 `6a step6-plan`（`branch=unresolved`）：** 在 `D:\zt` 的 `stage advisory` 写入模式下（`rule version 11`），**14** 处发生在 **`3c` 关账之后** 的 **`3e`（`math-boundary`）** 与 **`3f`（`math-proof`）** 风格故障，以及 **1** 处 **`0d-3`（`math::notation_table`）** 编译器自己生成的 `R7` 故障被写入档案；而 `finalize` 将这些类别排除在 `WRITABLE` 之外（`["idea", "event", "finding", "anchor"]`，见 `tools/zt-digest/src/finalize.rs:64`），使 Step 6 无法自我修复。
2. **20 处 `M21` 阻断导致 `6c-2 math-check` 失败（`blocking: 20`）：** `D:\zt-digest\rudin1976principles\math-audit.json` 中的全部阻断项均为 `M21`（`exercise_faults`，`tools/zt-digest/src/math.rs:293-390`）。其中 `10` 项（`after-2.19-1`..`10`）在纯数字 `title_label` 规则下不可能匹配任何标题；`6` 项因 **Step `4a`（`cards-book`）** 在 `**题目**`/`**提示**` 原文句中插入跨卡链接导致前缀比对失败；`1` 项因提示跨度 `col: 103` 多带入前导 `。`；`1` 项源于深层文献附注卡标题按空格误判撞号（`69|a|9|a`）；`2` 项源于卡片按数学原意改写了本地排印版中自身印错的公式（`8|a|9`、`69|a|16`）。
3. **`6d verify`（`cmd_verify`）混淆全库断链与单书断链：** `audit.json` 已清楚区分 `books[0]["broken_links"] = 0`（`rudin1976principles`）与 `workspace["broken_links"] = 1`（历史遗留于未动过的 `mascolell1995microeconomic/3|d|h|a|b -> thompson1914calculus/36|f`），但 `_read_verify_metrics`（`zt_digest_swarm_core.py:5457`）读取 `workspace["broken_links"]` 作为单书通过判据。

### 决策摘要（`F1`–`F4`）

| 编号 | 决策 | 涉及文件 | 修改内容 |
|---|---|---|---|
| **`F1`** | 对齐 `0d-3`、`3e`、`3f`（`+ 3g`）的风格检查，且不复制策略清单 | `tools/zt-digest/src/math.rs` | 修改 `notation_table` 句式（`math.rs:725`）消除 `R7`；对渲染后的 `notation`（`0d-3`）、`boundary`（`3e`）、`proof`（`3f` 拼接后的主卡与修复分卡，以及 `3g` `explain-drain`）直接调用 `zt-check` 在 agent 工作区生效的全套数字 `R` 规则（与 `model/compiler.rs:1399` 一致，不另写子集清单；`5-pre` 理论卡仍保留为 `D18` 待完成项）。 |
| **`F2`** | 修复 `M21`（`exercise_faults`）身份识别与文本比对缺陷 | `tools/zt-digest/src/math.rs`、`src/math/source.rs`、`cards-book` 提示词 | （`F2a`）无编号 `after-*` 习题以“来源行号定位 + `opening()` 题干核验”做严格双向一一匹配（消除 `after-2.19-5` 与 `after-2.19-7` 开头 12 字完全相同导致的互换风险）；（`F2b`）规范 `4a` / 写手提示，禁止往 `**题目**`/`**提示**`/`**答案**` 引文内部插入 `[[addr]]` 链接，统一放在引文外 `另见` 行；（`F2c`）仅在明确匹配 `提示`/`Hint` 前导时剥离前导标点并校验提示跨度起点；（`F2d`）`title_label` 仅接受 `：`/`:` 分隔符（不以空格切分），在不误伤嵌套习题 `14\|a\|19..28` 的前提下排除 `69\|a\|9\|a`；本地排印印误通过“保留原文引文 + 后附校注”或 Stage 0 规范化（`D4`/`D9`）处理。 |
| **`F3`** | `6d verify` 严格按目标书匹配终审报告校验 `broken_links` | `zt_digest_swarm_core.py` | 按准确 `key` 匹配 `finalize/final-audit/audit.json`（优先读取 `finalize/final-report.json` 指向的生效终审报告，缺省回退根 `audit.json`），从 `book["broken_links"]` 读取单书断链（不再回退全库值），并将 `workspace_broken_links` 作为全局诊断单列。 |
| **`F4`** | `rudin1976principles` 当前运行的账本恢复收尾方案 | `D:\zt-digest\rudin1976principles`、复本库回归 | 基于实际账本状态（`math-check/book@1` 已 `done` 且 `blocking=20`、依赖 `audit/book@2`、指向 `audit/book@3`；`cleanup/book@1` 为 `ready`），先在复本库回归验证 `math-check -Recheck` → `cleanup`，备份实时库 `D:\zt`，再对 9 张受影响习题卡做规范修复，执行 `6c step6-finish` → `6d verify` → `6.5 tail-lists`。 |

---

## 1. 实测证据与精确根因溯源

### 1.1 首次 `step6-plan` 15 处 `blocked` 故障的精确来源（`3c` 占比 `0/15`）

核对 `D:\zt-digest\rudin1976principles\math\boundary\state.json` 与 `D:\zt-digest\rudin1976principles\math\proof\applied.json` 可见全部 15 处阻断均来自 `3c` 之后或 `0d-3`：

- **`0/15` 来自 `3c`（`models`）：** `model/compiler.rs:1399,5105` 已在 `3c-7`（`models-close`）调用 `zt-check --model --skip-shared` 并转发全部阻塞级数字 `R` 规则。
- **`1/15` 来自 `0d-3`（`math-notation`）：** `rudin1976principles/1|ah`（`R7`）由 `math::notation_table`（`math.rs:725`）固定写入 `"本书的单元用左列的符号表示中列的对象。"`，三连 `"的"` 命中 `NOUN_PHRASE`（`core.rs:25-27`），而 `is_literature_note`（`core.rs:2574`）不豁免 `"notation"` 类。
- **`8/15` 来自 `3e`（`math-boundary`）：** `7 × R4`（`41|o|d`、`48|j|h`、`53|ab|f`、`62|aa|d`、`62|aa|f`、`62|y|e`、`70|m|d`）与 `1 × R22` 标题裸 `\subset`（`95|y|e`）均由 `boundary-apply`（`math.rs:1680`）在无 `zt-check` 阻塞闸门的情况下写入。
- **`6/15` 来自 `3f`（`math-proof`）：** 主卡 `82|n`（`R3` 分号）与 `5 × R13` 证明分卡（`53|ab|a|2`、`62|y|a|6`、`82|ao|a|7`、`82|w|a|2`、`82|w|a|4`）在 `math/proof/applied.json` 中均为 `"verdict": "fix"`，是 **`3c` 关账之后** 由 `proof-apply`（`math.rs:474,2152`）拼接/改写引入的。

经保链微调后，上述 15 张卡 `zt-check --cards` 均降为 `0`，`6a step6-plan` 转为 `branch=no_fix`，`6c-1 finalize -Step final` 通过（`status=done, complete=True, residual=0`）。

### 1.2 `math-audit.json` 中 20 处 `M21` 阻断的精确明细

`math-audit.json` 报告 `faults=174, blocking=20`，全部 `20` 项均为 `M21`（`math.rs:293-390`）：

| 类别 | 数量 | 涉事对象（`rudin1976principles`） | 根因说明 |
|---|---:|---|---|
| 无编号 `after-*` | 10 | `ch2:exercise:after-2.19-1`..`10` | 卡片全部存在（`14\|a\|19`..`28`，对应 `s14.md:76-108`）。`title_label`（`math.rs:318-323`）只接受数字和 `.`，不可能匹配 `after-2.19-*`。且实测 `after-2.19-5`（`s14.md:96`）与 `after-2.19-7`（`s14.md:100`）前 12 字**完全相同**（均为 `设X是每个无限子集都有极`），若只按 `opening()` 或候选顺序极易错配。 |
| `4a` 改写内插链接 | 6 | `40\|a\|10`、`47\|a\|10`、`47\|a\|14`、`47\|a\|15`、`47\|a\|16`、`47\|a\|19` | 这 6 张卡在 `cards-book/before` 中原本全部正常，是 **Step `4a`（`cards-book`，见 `cards-book/out/fix-08.json`）** 在引文中插写 `[[45]] 的` / `（另见 [[...]]）` 所致。仅用正则删 `[[...]]` 与 `（另见 ...）` 对存量仅能恢复 `1/6`（其余仍残余 `的`、`中的`、`（）`、`（泰勒定理）`）。 |
| 提示跨度多切 `。` | 1 | `33\|a\|21`（`ch3:exercise:3.22`） | `math/index.json` 在 `s33.md:222` 记为 `col: 103`，从 `"。提示：找一列收缩的邻域"` 开始。共享函数 `opening()` 未在 `提示` 前剥离 `。`。 |
| 本地排印版印误 | 2 | `8\|a\|9`（`1.9`）、`69\|a\|16`（`8.17`） | 本地 PDF（`E:/Principles of Mathematical Analysis Third Edition.pdf` 第 33、198 页）及 `s08.md:61`、`s69.md:206` 原文件自身即印作 `w + c + di` 与 `[\pi, \pi)`。卡片纠错后将 `（原书印作...）` 放在后面，导致前 12 字不匹配。 |
| 空格切分撞号 | 1 | `ch8:exercise:8.10`（`69\|a\|9`、`69\|a\|9\|a`） | `69\|a\|9\|a`（`习题 8.10 文献附注：...`）因 `title_label` 允许按空格切分撞上 `8.10`。全书 11 个习题子树共 `292` 张卡中，没有任何合法习题使用空格而非 `：`/`:` 作分隔符（且 `14\|a\|19..28` 挂在 `14\|a` 下，并非首层子卡）。 |

### 1.3 `6d verify` 断链口径与历史数据

- `audit.json` 明确记录 `books[0]["broken_links"] == 0`、`workspace["broken_links"] == 1`。
- 跑批前备份 `D:\zt\backups\zt-before-math-swarm-2026-12-02-210356.sqlite3` 中已包含历史断链 `mascolell1995microeconomic/3|d|h|a|b -> thompson1914calculus/36|f`。
- `cmd_verify`（`zt_digest_swarm_core.py:5457`）误取全库字段且读根 `audit.json` 而非生效终审报告 `finalize/final-audit/audit.json`。

---

## 2. 方案设计（`F1`–`F4`）

### `F1`：补齐 `0d-3`、`3e`、`3f`（`+ 3g`）的风格检查一致性

1. **改写 `math::notation_table`（`math.rs:725`）：** 将 `"本书的单元用左列的符号表示中列的对象。"` 改为 `"本书单元以左列符号表示中列对象。"`（语义等价，无 `R7` 故障，包含空符号表分支；`zt-check` 的 `R7` 规则保持不破例）。在 `0d-3`（`notation-apply`）按渲染后完整卡面校验。
2. **让 `3e`、`3f`（与开放中的 `3g`）直接复用 `zt-check` 完整数字 `R` 规则：**
   - 参照 `model/compiler.rs:1399,5105` 转发 agent 工作区阻塞级数字 `R` 规则（不另行手工维护规则白名单），在 `3e`（`boundary` 候选写出/自检）和 `3f`（`proof-check` 及 `proof-apply` 对**拼接后**主卡与修复分卡的写入前校验，含 `3g` `explain-drain`）执行一致检查，使故障留在生产阶段内解决。
   - **边界说明（`D18`）：** `F1` 覆盖 `0d-3`、`3e`、`3f`（`3g`）；`5-pre` 理论卡在 `D18` 下仍明确留待后续，Step 6 仍维持 `R299` 单次有界收尾与原有 `WRITABLE` 范围。

### `F2`：修复 `M21`（`exercise_faults` 与引文保护）

1. **`F2a` — 以“来源行号 + `opening()`”实现 `after-*` 严格双向一一匹配：**
   - 保留 `习题「…」：…` 可读标题，不强塞 `after-2.19-1` 到标题，也不新增数据库表或 receipt 字段。
   - 有印刷编号的习题仍先由 `title_label` 匹配；同章剩余 `after-*` 习题与同章尚未认领的非编号习题卡，通过来源行号定位（`accepted-*.json` / `来源：` 记录的 `sNN.md:L1-L2`）配对消除歧义（确保 `after-2.19-5` `s14.md:96` 与 `after-2.19-7` `s14.md:100` 绝不互换），并要求再通过匹配卡的 `opening()` 内容核验；双向非一一匹配（`0` 或 `>1` 张，或多余孤立认领）即报 `M21`。
2. **`F2b` — 在 `4a` 与写手侧保护引文不被插写链接：**
   - 修改 `4a`（`dsh-card-instructions.zh.md` / `math` 卡片周期指令）与 `math.rs:1314` 提示，禁止往 `**题目**`、`**提示**`、`**答案**` 的原文引文中间插入 `[[地址]]` 或 `（另见 [[...]]）`，统一放到引文之后的 `另见` 或依赖段落。
   - `exercise_faults` 保持只做 `term_link::unlinked` 与清晰的整段 `（另见 [[...]]）` 剥离，不引入脆弱的中文虚词（`的`/`中的`/`上`）删除正则。
3. **`F2c` — `opening()` 提示前导标点剥离与跨度起点校验：**
   - 仅在进入 `提示`/`Hint` 前缀剥离前清除紧邻的前导标点 `['。', '.', '；', ';', '，', ',']`，避免影响普通题目或答案开头匹配；同时在 `math/source` 跨度校验（`source.rs:439`）检查切分起点不越界带入前句句号。
4. **`F2d` — 去掉 `title_label` 空格切分（排除 `69|a|9|a`）并明确印误处理：**
   - `title_label`（`math.rs:320`）从 `t.find(['：', ':', ' '])` 收窄为 `t.find(['：', ':'])`，全书 292 张习题子树卡零误杀且兼容 `14|a|19..28` 多层嵌套。
   - 对 `s08.md:61`（`w + c + di`）与 `s69.md:206`（`[\pi, \pi)`）等本地排印印误：在当前版本保留印文句式于 `**题目**` 内并后附校注 `（注：原书此处印作 ...，依题意应为 ...）`；若确需修订源版，按 `workflow-principles.md` 与 `D4`/`D9` 带备份修改上游源文、更新 SHA-256 并经 `dry-run prepare` 重配，绝不暗改已定稿切片。

### `F3`：`6d verify` 精确按目标书读取生效终审报告

- 调整 `zt_digest_swarm_core.py:5417`（`_read_verify_metrics(key, out_dir)`）：
  1. 优先从 `finalize/final-report.json` 读取当前生效终审报告路径（`finalize/final-audit/audit.json`），仅当无终审报告时回退根 `audit.json`。
  2. 按精确 `key` 匹配 `audit["books"]` 中唯一一条记录（缺失或重名直接报错，绝不盲取 `books[0]`）。
  3. 从 `book["broken_links"]` 读取单书断链作为通过判据，取消把旧版全库字段当单书结果的回退逻辑；`workspace_broken_links` 仅在顶层摘要展示一次，不导致他书断链连坐。

### `F4`：实时库 `rudin1976principles` 恢复收尾路径

1. **账本起点核实：** `finalize -Step final` 已通过（`status=done`、`audit/book@3` 对应 `graph_revision=183408`、`residual=0`）；`math-check/book@1` 当前为 `done`（`blocking=20`，记录指向 `audit/book@3`、前驱依赖边为 `audit/book@2`）；`cleanup/book@1` 为 `ready`，尚未生成 `run-report.json`。
2. **执行顺序：** 先合入 `F1`–`F3` 并用单测 + **复本库回归**验证从上述断点起跑 `math-check -Recheck`（`math-steps.ps1:320`）→ `blocking=0` → `cleanup-run`；随后对实时库 `D:\zt` 做 `VACUUM INTO` 完整备份；按流程受控修正受影响的 9 张习题卡（`69|a|9|a` 标题，6 张 `4a` 改写卡把链接移出引文，2 张印误卡按引文+校注规范），最后运行 **`6c step6-finish`**、**`6d verify`** 与 **`6.5 tail-lists`**。`mascolell1995microeconomic` 保持不动，仅在诊断摘要中列示其全库断链数 `1`。

---

## 3. 非目标

- 不修改 `zt-check` 的 `R7` 规则也不豁免 `notation` 类。
- 不在 `finalize` 内加开新模型/分卡修复循环（保持 `R299` 与 `WRITABLE`）。
- 不为 `after-*` 新建 SQLite 表或 receipt 字段，也不对已结算历史运行重开 `0d-3` `notation` 结算校验。

---

## 4. 验收标准

1. **Rust 单测（`tools/zt-digest`）：** `notation_table`（含空表）通过 `zt-check` 无 `R7`；`3e`/`3f` 写手/拼接路径在 `stage advisory` 下即可拦截 `R3`/`R4`/`R13`/`R22`；`exercise_faults` 正确消歧 `after-2.19-5` 与 `2.19-7`（反例互换必报 `M21`）、兼容外部链接与 `3.22` 前导 `。` 提示、排除 `69|a|9|a` 同时不遗漏 `14|a|19..28`。
2. **Python 单测（`test_zt_math_swarm.py`）：** `cmd_verify` 按精确 `key` 读取生效终审 `audit.json`，`book["broken_links"] == 0` 且 `workspace["broken_links"] > 0` 时通过，`book["broken_links"] > 0` 时失败（同时覆盖 math/econ 共享路径）。
3. **`rudin1976principles` 实盘复验：** `6c step6-finish`、`6d verify`、`6.5 tail-lists` 全部退出码 `0`。

---

## 5. Astra 审计与反驳记录（会话 `01a242b8-395c-7f91-920e-e2c4fc598d5e`）

| 议题 | Astra 审计意见 | 结论 | 理由与依据 |
|---|---|---|---|
| **3c 与 3e/3f 故障归属（`F1`）** | `model/compiler.rs` 已转发全部数字 `R` 规则；14 处故障由 `3e`/`3f` 引入，6 处题干链接移位由 **Step `4a`** 引入。 | **采纳** | 已从 `compiler.rs:1399,5105`、`boundary/state.json`、`proof/applied.json` 与 `cards-book/out/fix-08.json` 逐条证实，避免了冗余规则清单。 |
| **`after-2.19-5` 与 `2.19-7` 撞头（`F2a`）** | 两题前 12 字同为 `设X是每个无限子集都有极`，须靠来源定位消歧并双向一一验证。 | **采纳** | 已在 `s14.md:96,100` 证实，已改成唯一来源定位 + `opening()` 严格双向匹配。 |
| **嵌套习题与印误归因（`F2d`/`F4`）** | 仅直接子卡规则会误杀 `14\|a\|19..28`；PDF 原文第 33/198 页自身即印作 `w+c+di`/`[\pi,\pi)`。 | **采纳** | 已核验全书 292 张卡，改用 `：`/`:` 分隔符收窄 `title_label` 并更正印误归因。 |
| **账本真实状态与 `verify` 终审源（`F3`/`F4`）** | `math-check/book@1` 已 `done`；`verify` 应读 `audit/book@3` 对应文件与精确 `key`。 | **采纳** | 已在 `math/completion-check.json` 证实。 |
| **在 `F2` 中直接实现全套 P1a `M2.6` 逐字段回读（含 `<6` 字符、全部分问、第二章缺漏 `hint` 对象）** | Astra 建议顺带把 `M21` 扩写为覆盖所有分问、短字段、`s14.md` 提示漏检的完整结构化回读器。 | **驳回（过度设计）** | `math-digest-p1a-design.md:100` 明确将完整字段回读绑定在“写手结构化 receipt 字段”之上；在无 receipt 字段的自由 Markdown 正文里硬塞启发式解析器属于过度设计，且把 `0d-1`（`math-index`）的提示索引遗漏混入 `6c-2`（`math-check`）会导致不可恢复的尾部失败。 |
| **在 `ledger::notation_finish`（`ledger.rs:3105`）增加旧模板哈希兼容重放** | Astra 要求在修改 `math.rs:725` 前先定义旧 `notation` receipt 哈希迁移逻辑。 | **驳回（过度防御）** | `notation_finish` 只在 `0d-3` 结算 `notation/book@1` 时执行一次（且 `5d` `term-link` 之后本来就会改写 `1|ah` 正文，`6c`/`6d`/`6.5` 永不重跑它）。按 `workflow-principles.md`“单一结构、不留 fallback”原则，老运行保持已结算单元，新运行渲染新模板即可，无需冗余兼容分支。 |
| **多信号回退链与中文虚词删除正则（`F2a`/`F2b`）** | 删除 `[[...]]` 仍差 `的/中的`（`5/6` 失败）；回退链增加不可控性。 | **驳回并简化** | 既不写脆弱的 `的/中的/上` 正则，也不做多级猜测回退链：`4a` 从源头禁止把链接插进原文引文即可。 |
| **上线前强制“失败态双次重放 + 无关证明篡改负样本”** | Astra 要求在收尾 Rudin 前建一套在复本库连续跑通两次且包含无关证明篡改的回归体系。 | **驳回（过度防御）** | 针对 `F1`–`F3` 的 Rust/Python 单测加上**一次**覆盖真实断点（`math-check -Recheck` → `cleanup`）的复本库回归已足以验证逻辑；额外强制双次重放与不相干负样本只会拖慢交付。 |
