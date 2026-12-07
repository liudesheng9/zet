# 提案：加速文献消化与数学消化工作流中的确定性阶段（`zt-digest` / `zt-check` / `zt`）

Owner: Xingtong Chen

| 字段 | 内容 |
|---|---|
| **状态** | 提案 —— 已完成 Astra 审查（`gpt-6.2-astra` high，会话 `01a24e5c-133b-7d32-a02a-867ff6b01e61`）与逐条裁决（采纳 `A1`–`A18`，反驳过度设计/过度防御项 `R1`–`R6`）；待负责人审阅（尚未改动生产代码） |
| **日期** | 2026-12-06 |
| **代码与实跑基线** | `E:\zet`（`ae6c0f23`）+ `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py`；实测对象为 `D:\zt-digest\stein2005real` 与实库 `D:\zt\zt.sqlite3`（`869.7 MB`、`77,322` 张卡、`657,847` 条链接、`91` 棵树、含模型的 `71` 棵树共 `47,262` 张卡） |
| **关联文档** | [`docs/agents/workflow-principles.md`](agents/workflow-principles.md)、[`docs/math-digest-swarm-proposal.zh.md`](math-digest-swarm-proposal.zh.md)、[`docs/math-digest-swarm-large-book-proposal.zh.md`](math-digest-swarm-large-book-proposal.zh.md)、[`docs/digest-cost-experience.md`](digest-cost-experience.md) |
| **英文版** | [`docs/digest-deterministic-acceleration-proposal.md`](digest-deterministic-acceleration-proposal.md)（共用决策编号 `D1`–`D5`、审计裁决编号 `A1`–`A18`/`R1`–`R6` 与章节编号 `§0`–`§6`） |

---

## 0. 执行摘要

**问题：** 在 `stein2005real`（`480` 个数学单元 / `109` 个消化组）的 `/zt-math-digest-swarm` 实跑中，纯确定性（非 LLM）自动步骤在已完成阶段及第 1–3 波（完成 `208/480` 个模型）已累计耗时 **`~12,612s`（约 3 小时 30 分钟）**，若不优化，剩余 `272` 个模型仅 `models` 阶段还需约 **`2 小时 55 分钟`**：

- **`models-start`（`step_brief` / `context::build`）：** 第 1–3 波（`208` 个模型）共 **`8,136s`（约 2 小时 16 分钟）**，每份 `context.md` 生成中位数耗时 **`37.1s`**。
- **`models-fill`（`model-steps.ps1` `fill`）：** 第 1–3 波（`75` 批）共 **`1,987s`（约 33 分钟）**，平均 **`~26.5s/批`**。
- **`digest:finish`（`group_finish_batch`）：** `109` 组共 **`954.2s`（约 15.9 分钟）**，平均 **`~8.75s/组`**。
- **`digest:start`（`group_start_batch`）：** `109` 组共 **`761.2s`（约 12.7 分钟）**，平均 **`~6.98s/组`**。
- **`cards:start`（`finish-batch -Layer cards -All`）：** `109` 个单元共 **`622.0s`（约 10.4 分钟）**，平均 **`~5.71s/单元`**。
- **`math-index-join` + `math-skeleton-apply`：** 共 **`152.0s`**（其中 `math-skeleton` 建卡循环约 **`118s`**，创建 `480` 个单元卡）。

**根因：** 这些耗时几乎都不是单步算法本身的复杂度，而是批处理驱动在 **`109` 组或 `80` 个模型的循环内部**，对每个单元/每组重复执行 **`O(全库)` 的 JSON-RPC 读取（通过 `export_titles` 拉取全库 `77,322` 张卡，或通过 `70 × get_tree` 拉取 `45,432` 张卡）**、重复对 >`5 万` 条标题做分词、重复读取解析 `3.71 MB` 的 `math/index.json` 与 `491 KB` 的 `math/units.json`，以及每批串行拉起 `4–5` 个外部子进程。

### 核心决策汇总（`D1`–`D5`）

| 编号 | 目标阶段 | 实测耗时（`stein2005real`） | 裁决后方案（含 Astra 漏洞修正 `A1`–`A18`） | 预期加速效果 |
|---|---|---|---|---|
| **`D1`** | `models-start`（`context::build`） | `8,136s`（`208` 模型，单卡中位 `37.1s`） | 在首次真正写 `brief` 时惰性初始化批次 `BriefBatchCache`（`math/index.json`、`math/units.json`、`manifest.json`、小节原文）；用 **`1 × list_trees({})` + `1 × export_titles({})`** 替代每模型 `70 × get_tree`（保持 Topic+Lit 且 `models > 0` 的根排序、`address_order`、`~…` 分桶规则及单独 `get_tree(key)` 获取 `level`）；批前后用 `archive_view` 做修订号护栏 | `~45 分钟/波` → **`< 1–2 分钟/波`** |
| **`D2`** | `cards:start`（`drain_layer` / `finish_batch` 与 `zt-check`） | `622.0s`（`109` 单元，`5.71s/单元`） | 将命令级 `ArchiveCheckCache`（`export_titles`、`TitleContext`、`literature`、`anchors`、`declared_register_parts` 及按表缓存的 `get_terms`）从 `finish_batch_cli` 传入 **`drain_layer` 与 `finish_batch` 两条路径**；以已校验 `CardRead` + `Served.revision` 的 `(archive_identity, archive_revision)` 为键；每组重新组装 `owners`/`models`/`lists` 与双重边界校验 | `109 × 7.7 万` 读取 → **`1 ×`**（约 6–10×） |
| **`D3`** | `digest:start` 与 `digest:finish` | `761.2s` + `954.2s`（`109` 组） | `digest:start`：在 `TreeCache` 缓存**原始** `get_register` 响应与预分词目录 `TokenizedCatalog`（按 `archive_revision`），每组用各自 `exclude` 轻量计算精确一致的 TF-IDF 权重并按各自文本匹配 `register`。<br>`digest:finish`：用 `GroupFinishCache` 缓存 `math/index.json`、`math/units.json` 与小节文本并按组构建全新 `draft_faults` 叠加层；否决不安全的修订差值拼接，改为在 `zt.sqlite3` 为标题与复述字段建索引消除 `read::titles` 全库正文重解析 | 消除 `109×` 标题分词、`109×` `get_register`、`109× 3.71 MB` 文件解析（约 5–8×） |
| **`D4`** | `models-fill` | `1,987s`（3 波共 `75` 批） | 让 `compiler.rs -BatchesFile` 支持 `"fill"`：在 `model_deps_batch` 后**重新加载 `state.json`**（防止覆盖 `header.refs` / `producer`）、要求显式 `ok == true && !waiting`、仅对通过 `plan-status` 无冲突检查的集合执行 `step_apply`；保留单波失败隔离产物及 `zt-model-lib.js` 的 PowerShell 入口 | 消除 3 波约 300 次子进程启动（`~11 分钟/波` → `< 1–2 分钟/波`） |
| **`D5`** | `math-skeleton-apply`（`step_skeleton`） | `~118s`（`480` 单元、`109` 组） | 严格按清单组→索引单元顺序扁平化 `create_successor`，改用 [`calls::invoke_identified`](file:///E:/zet/tools/zt-digest/src/calls.rs#L355) 按 **`<= 64` 条 / `<= 1 MiB`** 分块提交并读取 `results[i].result.address`；`op_key` 绑定**稳定投影哈希 + 单元序号**避免重试冲突，最后独立建理论卡并幂等对账 `owned-gNN.txt` / `src-gNN.txt` | `~497` 次独立写锁与事务 → `< 15` 批（约 8×） |

---

## 1. `stein2005real` 实测时间账单

所有数据均取自 [ledger.sqlite3](file:///D:/zt-digest/stein2005real/ledger.sqlite3)、协调器后台任务日志（`transcript.jsonl`）、`D:\zt\zt.log` 及 `models/**/context.md` 文件修改时间：

| 自动阶段 | 规模 | 实测耗时 | 单位耗时 | 证据来源 |
|---|---|---|---|---|
| `models-start`（W1/W2/W3） | `80 + 64 + 64 = 208` 模型（`75` 批） | `2,948s` + `2,664s` + `2,524s` = **`8,136s`** | 每份 `context.md` 中位 **`37.1s`**（`28.5s–44.4s`） | `task-1578`、`3240`、`5198`；`205` 个 `context.md` 相邻时间差 |
| `models-fill`（W1/W2/W3） | `208` 模型（`75` 批） | `684s` + `627s` + `676s` = **`1,987s`** | `~26.5s/批`（`~9.6s/模型`） | `task-2122`、`3758`、`5709`；`drive/plan-status.*.json` 间隔（`16s–93s`） |
| `digest:finish`（`group_finish_batch`） | `109` 组 | **`954.2s`**（`06:46:49Z`–`07:02:43Z`） | `~8.75s/组` | `ledger.sqlite3`（`digest` `completed`）+ `task-1541` |
| `digest:start`（`group_start_batch`） | `109` 组 | **`761.2s`**（`06:14:26Z`–`06:27:08Z`） | `~6.98s/组` | `ledger.sqlite3`（`digest` `group_started`）+ `task-915` |
| `cards:start`（`finish-batch -Layer cards -All`） | `109` 单元 | **`622.0s`**（`07:02:49Z`–`07:13:11Z`） | `~5.71s/单元` | `ledger.sqlite3`（`cards` `claimed`→`completed`）+ `task-1541` |
| `math-index-join` + `math-skeleton-apply` | `480` 单元（`109` 组） | **`152.0s`**（其中 `step_skeleton` 约 `118s`） | `~1.1s/组` | `task-707`；`math/index.json`（`00:01:27`）→ `math/units.json`（`00:03:25`） |
| 对照快阶段（`prepare`、`math-notation`、`derive`、`split`、`close`、`explain`、`finish`） | 单波 / 单书 | **`15s–46s`** | `< 1s/模型` | `task-213`、`744`、`750`、`4258`、`4686`、`5150`、`5174`、`5193`、`6113` |

`D:\zt\zt.log`（最近 25,000 行）显示：`get_card` 仅 `>=200` 上下文卡的读请求就累计 **`521.7s`**（`3,224` 次）、`get_model` **`711.2s`**（`2,988` 次）、大批量 `get_cards` **`332.0s`**（`95` 次，单次最高 `30.2s`）；而每次触发 `read::tree` 与 `read::titles` 的海量开销尚未计入 `log_large_context`。

---

## 2. 详细技术方案（`D1`–`D5`）

### 2.1 `D1`：`models-start`（`step_brief` 与 `context::build`）

**现状与瓶颈：**
1. [`context::build`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L136-L466) 在 [`step_brief`](file:///E:/zet/tools/zt-digest/src/model/compiler.rs#L3192-L3339) 中对每个新模型串行执行：
   - [`owned_passages`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L74-L134) 每模型重读并解析 `math\units.json`（`491 KB`）与 `math\index.json`（`3.71 MB`）并重读小节。
   - [L150](file:///E:/zet/tools/zt-digest/src/model/context.rs#L150) 每模型调用 `get_tree { "tree": key }`（提取带 `level` 的 `"本书的其他模型"`）。
   - [L410-L429](file:///E:/zet/tools/zt-digest/src/model/context.rs#L410-L429) 每模型调用 `list_trees` + **`70` 棵其他含模型树（`45,432` 张卡）的 `get_tree`**，触发 [`read::tree`](file:///E:/zet/src/read.rs#L783-L815) 全量解析卡正文与链接并逐卡查询 `attach_term_facts`，而 [`block_catalogue`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L472-L513) 仅用 `address`、`type`、`facet`、`title`。
2. [`run_batches`](file:///E:/zet/tools/zt-digest/src/model/compiler.rs#L933-L1115) 对同一 `key` 在每批前重复 `lockcheck::preflight`。

**裁决后方案（`A1`–`A3`、`R1`–`R2`）：**
1. 在 `model/compiler.rs` 新增批次内内存 `BriefBatchCache` 传入 `context::build_with_cache`：
   - **暂存目录磁盘文件惰性一次加载：** 仅在真正遇到第一个需新写 `brief` 的模型时加载 `manifest.json`、预建 `units_by_address` / `objects_by_id` / `examples_by_unit` 索引并缓存小节原文（保持原换行以便非数学形式模型 `inventory::extract_file` 哈希完全一致），跳过/断点恢复批绝不提前读文件。
   - **用 `1 × list_trees({})` + `1 × export_titles({})` 保持 `block_catalogue` 严格等价：** 全量 `export_titles({})` 会混入 Connection 树（`~n`，`A1`）。因此在同一 `archive_revision` 下保留一次 `list_trees({})` 作为 Topic+Lit 且 `models > 0` 树的根清单及 `address_order` 顺序基准，再将单次 `export_titles({})` 按 `tree` 分组、按 `address_order`（`model.rs:404`）排序、剔除 `key`，保留原有按模型地址分桶与 `40` 行截断规则（`A2`）；保留本树 `get_tree(key)` 缓存提供 `level`。
   - **批级修订号护栏（不改 `get_card`/`get_model` 接口，`A3`、`R1`）：** 在每个批次 `stale_claim` 检查之后，用 `archive_view` 校对一次修订号（同时复用已明确确认未锁定的 `lockcheck::preflight`），批结束若发现 `archive_revision` / `archive_identity` 变化则失效缓存并重跑该批。读失败时绝不把空目录当作成功结果写入缓存（`A2`、`R2`）。

---

### 2.2 `D2`：`cards:start`（`drain_layer` / `finish_batch` 与 `zt-check`）

**现状与发现（`A4`–`A6`）：**
- `layer-steps.ps1:309` 执行 `finish-batch -Layer cards -All`，实际进入 [`drain_layer`](file:///E:/zet/tools/zt-digest/src/ledger/finish_batch.rs#L699) 而非第 426 行 `finish_batch`（`A4`）。二者均经 `settle_one → finish_one → cards_finish` 检查，因对 `D:\zt` 全程只读，目前 `109` 次调用 [`check_cards`](file:///E:/zet/tools/zt-check/src/check.rs#L1115-L1204) 反复下载 `77,322` 条标题与 `get_register`。

**裁决后方案（`A4`–`A6`、`R3`）：**
1. 在 `tools/zt-check/src/check.rs` 定义 `ArchiveCheckCache`，由 `finish_batch_cli` 贯穿 **`drain_layer` 与 `finish_batch`** 两条路径传入 `cards_finish`。
2. 缓存键采用 `(archive_identity, archive_revision)`（`archive_identity` 来自 `CardRead` / `cards([], "text")`；`Served` 只含 `revision`，`A5`），仅在完整性、`count`、`revision`、`identity` 全通过后写入缓存。
3. 仅共享全库只读基准数据（`TitleContext` 底表、`literature`、`anchors`、`declared_register_parts` 及按术语表地址缓存的 `get_terms`）；每组仍在本地重构 `active_lists`、缺失头卡、`TermContext` 目标、`owners`/`models`（保持 `filed == true` 归属规则）与诊断/消费者检查（`A6`）。外层与提交前双重的 `archive_revision` / `archive_identity` 护栏全部保留。

---

### 2.3 `D3`：`digest:start`（`earlier::build`）与 `digest:finish`（`group_finish_batch`）

**现状与发现（`A7`–`A10`）：**
1. **`digest:start`（`761.2s`）：** `read_register` 内部已按当前组 `query.text()` 过滤词条，若直接缓存 `Register` 会串组泄漏（`A7`）；此外 `Relatedness::new` 先按 `exclude` 剔除文档再算 `count`、`df` 与通用词淘汰（`A8`）。（同时修正初稿英文 `D3` 中 `!exclude.contains(id)` 的反向谓词笔误：`exclude(id)` 返回 `true` 才跳过。）
2. **`digest:finish`（`954.2s`）：** `group_finish` 提交写操作会使 `archive_revision` 自增，但重放组不增修订号而并发外部写恰好 `+1`，因此单靠修订差值无法区分本组写入还是外部串写，属不安全假设（`A9`）。

**裁决后方案（`A7`–`A10`、`R4`）：**
1. **`digest:start`：** 在 `TreeCache` 缓存**原始 `get_register` JSON** 与**预分词标题语料（`TokenizedCatalog`）**（按 `archive_revision` 失效）；每组仅对预分词序列与 `exclude` 执行纯内存整数计数构建 `Relatedness::from_pretokenized`，消除 5 万余张卡字符串分词开销的同时实现 `IDF`、通用词剔除、余弦并列与 `overlap` 顺序的**零误差逐比特等价**（`A8`）。
2. **`digest:finish`：**
   - 引入 `GroupFinishCache` 一次性加载 `math/units.json`、`math/index.json`（`coverage::read_owners`）及小节原文，每组仅选取本组清单顺序的小节文本与当前日志构建独立 `Input` 叠加层供 `draft_faults` 校验（`A10`）。
   - **否决修订差值增量拼接（`A9`），同时反驳跨进程/跨树更改日志协议（`R4`）：** 直击 [`read.rs:824-852`](file:///E:/zet/src/read.rs#L824-L852) 的根因——`read::titles`（`export_titles`）每次扫描全部 `77,322` 行完整正文 `text` 并现场做 Markdown 解析。只要在 `zt.sqlite3` `cards` 表预存索引化 `card_title` 与 `is_restatement` 列，就能把 `export_titles` 从“全库正文重解析”降为纯轻量索引扫描，同时惠及 `D1`/`D2`/`D3`，无需容易竞态出错的客户端多树缓存拼接。

---

### 2.4 `D4`：`models-fill`（`compiler.rs -BatchesFile` + Python 调度）

**现状与发现（`A11`–`A14`）：**
- [`compiler.rs:765-769`](file:///E:/zet/tools/zt-digest/src/model/compiler.rs#L765-L769) 缺失 `"fill"` 支持，导致 `cmd_models_fill` 每波启动约 `300` 个 PowerShell/子进程。
- 合入 `-BatchesFile` 时必须避免四个隐藏 Bug：`model_deps_batch` 会把 `producer` 与 `header.refs` 回写 `state.json`，若复用内存中旧 `Compiler` 会直接覆写丢失（`A11`）；`model_deps_batch` 失败时可能只返回 `{unit, error}` 而无 `ok` 字段（`A12`）；`cross_plan_ownership_faults` 仅写日志不阻断无过滤的 `step_apply`（`A13`）；仓储自用工作流 `zt-model-lib.js:197` 仍直接调用 `model-steps.ps1 -Step fill`（`A14`）。

**裁决后方案（`A11`–`A14`、`R5`）：**
1. 在 `compiler.rs` 的 `run_batches` 纳入 `"fill"`（含锁预检与过期认领预检）：批前仅做一次 `renew_batch`（`7,200s` 租约，不做冗余逐批续租，`R5`）；每批按序执行 `step_plan_status`（输出 `plan-status.<batch>.json` 与无所有权冲突的允许集合 `A13`）→ `model_deps_batch`（要求显式 `ok == true && !waiting` 才放行，否则 `defer`，`A12`）→ **从磁盘重新加载 `Compiler` 以保留 `model_deps` 写回的 `refs`（`A11`）** → 对放行子集执行 `step_defer` 与 `step_apply`（写出 `jobs.<batch>.json`，失败批不阻塞保留已完成批的元数据 `A14`）。
2. `cmd_models_fill` 统一切换为 `_zt_model_batches(args, "fill", ...)`（采用调用隔离路径防止共享临时文件踩踏），按 [`workflow-principles.md`](file:///E:/zet/docs/agents/workflow-principles.md#L35-L42) 删除 Python 逐批 PowerShell 循环；`model-steps.ps1 -Step fill` 仅保留给 `zt-model-lib.js` 直接调用。

---

### 2.5 `D5`：`math-skeleton-apply`（`step_skeleton`）

**现状与发现（`A15`–`A18`）：**
- [`step_skeleton`](file:///E:/zet/tools/zt-digest/src/math.rs#L1475-L1534) 按组逐卡串行发送 `~497` 次 `create_successor`（~`118s`）。真实 `apply_batch` 上限为 **`1..=64` 项及 `<= 1 MiB` 原文**（`1024` 仅限预览），回执地址字段为 **`results[i].result.address`**（`A15`）。按位置编号的 `op_key` 在部分失败重试列表缩短后会冲突（`A18`），而 `recover_allocation` 目前不会补写 `owned-gNN.txt` / `src-gNN.txt`（`A17`）。

**裁决后方案（`A15`–`A18`、`R6`）：**
1. 严格按既定“清单组序 → 组内单元索引序”扁平化待建 `create_successor` 列表（保留章节入口锚点唯一性检查与回退锚点规则 `A16`），以 `projection_hash + phase + 单元在 index["units"] 中的稳定序号` 生成跨重试不变的 `op_key`（`A18`）。
2. 通过 `calls::invoke_identified` 按 **`<= 64` 项 / `<= 1 MiB`** 分块提交并校验 `results[i].result.address`（`A15`），随后单独提交各章理论卡（`A16`）。
3. `src` 已可由 `index["units"]` 原文区间精确重算，无需另建辅助元数据文件（`R6`）；提交与 `recover_allocation` 阶段均以 `util::write_atomic` 幂等去重对账 `owned-gNN.txt` 与 `src-gNN.txt`（保留既有非本单元行，`A17`）。

---

## 3. 非目标与反过度设计约束

1. **不在 `zt.edit.lock` 上做多线程并发写：** 避免进一步放大 `D:\zt\zt.log` 已记录的 `1,470` 次写锁 `os error 33` 轮询等待。
2. **不绕过 `zt mcp` 直连 `zt.sqlite3`：** 保持锁、别名、坐标系与投影的单一权威读路径。
3. **不保留新旧双轨开关：** 改定即删旧路（[`workflow-principles.md`](file:///E:/zet/docs/agents/workflow-principles.md#L35)）。

---

## 4. 验证计划（含断点恢复与故障注入测试）

1. 运行 `cargo test -p zt`、`cargo test -p zt-check`、`cargo test -p zt-digest` 及 Python 测试（`test_zt_math_swarm.py`、`test_zt_econ_swarm.py`）。
2. 核心等价性与恢复回归用例：
   - **`D1`：** `BriefBatchCache` 与单模型 `model-context` 覆盖 Topic+Lit+`~…` 坐标树、混合跳过/续跑、非数学形式模型下逐字节一致；批中修订号推进时准确重跑刷新。
   - **`D2`：** `finish-batch -Layer cards -All`（`drain_layer`）与逐单元执行故障行一致，并发写入时触发 `read_view_changed`。
   - **`D3`：** `earlier::build` 在动态 `unfinished` 下 `overlap` 与并列顺序一致；**重放组 + 无关树外部写入**绝不采纳过时他树标题。
   - **`D4`：** 混合批（`1` 个正常计划 + `1` 个所有权冲突 + `1` 个 `model_deps` 释放/报错认领 + `header.refs` 回写）能保留 `refs`、拦截冲突模型并保全同批其余成果。
   - **`D5`：** 模拟丢失分块回执且在写两个日志之间崩溃后重试，恢复精确地址、`op_key` 不冲突且双日志幂等无重漏。
3. 在隔离副本盒（`D:\zt-test` + `stein2005real` 副本）对比改造前后真实耗时。

---

## 5. 风险清单

| 风险 | 对策 |
|---|---|
| `~…` 坐标树在 `export_titles` 与 `get_tree` 归属差异 | 保留 `list_trees({})` 作为树根与顺序权威并在等价测试中校验（`A1`） |
| `step_apply` 覆写 `model_deps` 写回的 `refs` | `model_deps_batch` 后强制从磁盘重载 `Compiler`（`A11`） |
| `step_skeleton` 部分块失败后短列表重试 `op_key` 冲突 | 以 `projection_hash` + 稳定单元序号构造 `op_key`（`A18`） |
| `zt.sqlite3` 新增预解析 `card_title`/`is_restatement` 列的迁移兼容性（`D3`） | 在打开库自动迁移回填，并与原 `export_titles` 做逐行等价测试 |

---

## 6. Astra 审查摘要与裁决

**审查基线：** Codex `gpt-6.2-astra`（`high` 推理强度，会话 `01a24e5c-133b-7d32-a02a-867ff6b01e61`）对初版提案、`E:\zet`（`ae6c0f23`）及 `zt_digest_swarm_core.py` 进行只读源码审查。

### 6.1 采纳清单（`A1`–`A18`）

- **`A1`–`A3`（`D1`）：** 保留 `list_trees({})` 过滤 Connection 树并维护精确 `address_order`；保护 `~…` 分桶与 `40` 行截断且绝不缓存失败空目录；采用批级 `archive_view` 校对与惰性原始小节文本缓存。
- **`A4`–`A6`（`D2`）：** `cards -All` 实际走 `drain_layer`（`finish_batch.rs:699`）；`Served` 无 `identity` 须从 `CardRead` 读取；只缓存全库只读基准事实，每组本地重建 `active_lists` 与 `owners`/`models`（保持 `filed == true` 约束）。
- **`A7`–`A10`（`D3`）：** 只缓存原始 `get_register` 响应不缓存跨组 `Register`；修正反向排除谓词笔误并用预分词语料保持严格 `IDF` / `overlap` 等价；放弃不安全的修订差值增量刷新（`A9`）；`GroupFinishCache` 按组重新切片与叠加 `draft_faults`。
- **`A11`–`A14`（`D4`）：** `model_deps_batch` 后重载 `state.json`；显式校验 `ok == true && !waiting`；将 `cross_plan_ownership_faults` 过滤接入 `step_apply`；防并发文件踩踏并保留 `zt-model-lib.js` 的 PowerShell 入口。
- **`A15`–`A18`（`D5`）：** 严格遵循 `apply_batch` `64` 项 / `1 MiB` 上限与 `results[i].result.address`；保持扁平化顺位、独立理论卡阶段、稳定单元 `op_key` 及双日志幂等对账恢复。

### 6.2 反驳过度设计与过度防御建议（`R1`–`R6`）

| 编号 | Astra 原建议 | 反驳依据（为何属于过度设计 / 过度防御） |
|---|---|---|
| **`R1`** | 在 `D1` 中对**每一个单独模型（`480×`）**前后追加 `archive_view` 读请求并修改 `get_card`/`get_model` 返回结构加入 `archive_revision`，同时提前做各节 `tables`/`inventory` 惰性缓存架构 | `step_brief` 运行在模型写作并发派出之前（除外部写入外全库静止）。按批首尾校验一次 `archive_view` 即可保证零混合视图，省去 `480` 次额外 RPC 及跨工具接口改动；且数学单元（`stein2005real` 全 480 个单元）根本不走 `tables`/`inventory` 提取（`compiler.rs:3271`），只需简单缓存小节原文即可。 |
| **`R2`** | 刻意要求缓存设计去还原 `context.rs:410` 在他树读取失败时通过 `.ok().unwrap_or_default()` 静默丢弃他书目录的行为 | 旧代码 `.ok()` 静默吞错属于历史防御性兜底，并非应当固化的特性；仅对成功读取建缓存并在异常时直接重试或显式报错，比专门为“复现静默吞错”写条件分支更简洁可靠。 |
| **`R3`** | 担忧 `zt-check` 的 `I6`（`core.rs:1934`）在每份报告内仍重复构建 bigram 索引，暗示需要继续把 `I6` 索引状态化缓存 | `cards:start` 耗时 `622s`（`5.71s/单元`）的绝对主因是 `109×` `export_titles` 跨进程解析与传输 `77,322` 张卡；内存中为单组构造本地标题 bigram 只需数毫秒，为此去把 `core.rs` 改造成带可变缓存状态的设计纯粹是过早优化。 |
| **`R4`** | 为解决 `D3` 提交自增修订号问题，建议构建“服务端连续修订范围变更证明（覆盖全部并发写者）+ 跨树派生 Register/Term/Model 事实失效协议” | 在 109 组批处理外围实现一套微型分布式 MVCC 变更流同步协议属于重度过度设计。直接在根因 [`read.rs:824-852`](file:///E:/zet/src/read.rs#L824-L852) 为 SQLite `cards` 增加预解析标题/复述列即可彻底加速 `export_titles`，一并解决 `D1`/`D2`/`D3` 且零客户端拼接竞态风险。 |
| **`R5`** | 认为 `D4` 批前一次 `renew_batch` 不够权威，建议在批中持续防御性续租与反复查账本确认租约 | `models` 认领默认带有 **`7,200s`（2 小时）超长租约**（`model-steps.ps1:232`），而合并进同一 Rust 进程的 `fill` 仅需不到 `60s`。直接严格校验 `model_deps_batch` 返回的每单元状态（是否释放/等待/报错）即可消除状态漂移，再保留逐批 `hold`/查库纯属无效轮询开销。 |
| **`R6`** | 建议为 `D5` 的 `step_skeleton` 持久化一份独立的源元数据与冻结操作映射文件用于崩溃对账 | `step_skeleton` 仅在阶段 `0d-2` 从不可变的 `math/index.json`（`projection_hash` + 有序 `units`）执行一次。每个单元的 `src` 与稳定序号本就确定地写在 `index.json` 中——直接用 `projection_hash + 单元序号` 生成 `op_key` 并原子覆写日志即可闭环，无需再造一套额外状态文件。 |
