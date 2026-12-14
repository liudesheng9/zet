# ZET 自动化消化流水线：加速提案与详细设计

Owner: Xingtong Chen

**状态：** 提案与详细设计（只读代码审计已完成；可直接进入实施）  
**实测基线：** `stein2011functional`（Stein & Shakarchi，《*Functional Analysis: Introduction to Further Topics in Analysis*》，`wid=35363`，`fid=4617`；本次消化新增 **5,062** 张卡片，实盘档案库 `D:\zt` 共含 **118,681** 张卡片；`zt 0.79.0`、`zt-digest 0.67.3`，源码基线 HEAD `969f753bfb73c7a89c4d80ac3140e92f1bdc79a1`）  
**审计溯源：** 实测耗时统计、微基准测试、`D:\zt\zt.log` 服务端遥测与批判性架构评审由 Antigravity 完成；独立深层代码库、账本 SQLite、缺陷与算法复杂度审计由 **GPT-6.3-Astra**（Codex，`high` 推理强度，会话 `01a271a5-09cd-7442-abe4-a6d5a0199784`）完成，随后由 Antigravity 对全部源码引用进行逐行复核，并明确驳回 Astra 方案中的过度设计、过度定义与过度防御项。

---

## 1. 执行摘要

在 `stein2011functional` 长达 20.8 小时（`74,810.7 s`）的 `/zt-math-digest-swarm` 全流程中，**确定性、非 LLM 的自动化流水线**共执行 **110 个后台任务，累计耗时 26,761 s（446.0 分钟 / 7.43 小时）**——约占端到端总墙钟时间的 **36%**。

我们的独立性能剖析与 GPT-6.3-Astra 的深层代码取证得出高度一致的根本结论：**Rust 本身并不慢；真正的瓶颈在于编排层反复跨越子进程边界、以逐条无批处理 RPC 和过度防御的重复校验，反复要求 Rust 从头重建完全相同的全库/全树数据结构。** 以下五大结构性病灶占据了 80% 以上的自动化耗时：

1. **每次冷启动支付 `zt status` 重税（11.3–19.0 s）× PowerShell `foreach` 循环放大：** 每个冷启动的 `zt-digest` 进程都会执行 `zt status`（`zt.rs:176` → `zt-check/src/mcp.rs:166–206`），触发 `coord::check()`（`src/coord.rs:994–1089`），对全部 118,681 张卡片执行全库 `PRAGMA foreign_key_check` 并重建档案库中每一棵树的坐标形态。`math-steps.ps1` 在循环中逐单元拉起了 395 + 201 = **596** 个独立的 `zt-digest ledger done` 子进程，仅为 **121 秒**的真实账本提交工作付出了约 **78 分钟**的冷启动与重复解析代价。
2. **`zt` 内部反复重建全库快照与全树坐标形态：** `figures -Apply` 发出 14 次全库 `search_cards`（`figures.rs:819–826`），每次都执行 `Snapshot::read(&root)`（`src/mcp.rs:628`）加载全部 118,681 张卡片（累计 **166 万次卡片行加载与全量 Markdown 解析**，单 MCP 进程吃满 100% CPU 达 **622+ s**）。`models:fill` 每处理一个模型就调用 `get_tree`（$O(UB_0 + pU^2)$），且在 **2,157 次分卡写入的每一次之后**都调用 `list_coordinates(card_id)`（`compiler.rs:2885` → `src/connection.rs:3965`），把不断膨胀的 5,062 卡全书坐标树重建了 2,157 次！
3. **单条非批处理写入与全量 `state.json` 高频落盘：** `models:fill` 执行 2,157 次单卡写入（触发 6,471 次全量 `state.json` 序列化落盘，以及多次 `apply_batch(preview: true)` 引发的 118k 行全表延迟外键扫描 `src/coord.rs:634–650`），而没有利用 `apply_batch` 已支持的 `@@client_ref` 把同一模型的全部分卡打包为一次事务提交。
4. **重复的 `get_model`/`get_card` 图展开与背靠背双倍全量检查：** `math-check` 顺序发起 408 次 `get_model` + 408 次 `get_card`（每次经由 `src/read.rs:459–552` 的两跳引用者与理论扫描拉取 205–1,942 张卡片重建局部 `Snapshot`），随后 `ledger.rs:3809` 在完全相同的 SQLite 版本号上把这 817 次 RPC 检查**原封不动重跑第二遍**（单轮浪费 6.2 分钟 × 2 遍 × 2 轮）。
5. **`prepare-link` 堆内存 12 重冗余导致 OOM：** `card/relatedness.rs` 实际上已经实现了稀疏倒排索引，但在构造期间同时驻留多达 12 份全库 118,681 卡的冗余表示（仅 `postings` 即可达 952 万个独立堆分配 `String`），在 `task-8243` 上触发 25.7 MB Rust 分配失败崩溃。

此外，本次审计发现了 **1 个 P0 级数据完整性缺陷**（`ledger.rs:3619, 3777` 将路径硬编码为 `math/completion-boundary.json` 和 `math/completion-proof.json`，导致 596 条数学完成记录中有 **594 条**的磁盘证据文件被后续单元覆盖）、**7 个 P1 级正确性/恢复/并发缺陷**以及 **10 个 P2 级可靠性隐患**。

### 为何本定稿方案可将自动化耗时压至 ~65–105 分钟（对比 Astra 保守预估的 179–270 分钟）

GPT-6.3-Astra 的代码取证与缺陷定位极为扎实，但在架构选型上出现了 **7 处明显的过度设计、过度定义或过度防御**（坚持保留 `math-check` 背靠背双跑、新增专用 MCP 工具 `resolve_cards`、在回滚型 `preview` 上保留全库 `PRAGMA foreign_key_check`、为 140 ms 收益设计账本 Schema v3 迁移、引入跨三 crate 的 13 字段遥测协议与 14 场景故障注入框架等）。在第 5 节逐条驳回这些过度设计，并充分释放 `apply_batch(@@client_ref)` 与单事务树级 `get_tree_models` 威力后：

| 指标 | 实测基线（`stein2011functional`） | Astra 保守预估 | **本定稿设计目标** |
|---|---:|---:|---:|
| 自动化命令累计耗时 | **446.0 分钟（7.43 h）** | 179–270 分钟（中位 220 分钟） | **65–105 分钟（中位 ~82 分钟）** |
| 自动化部分加速比 | 1.0× | 1.65×–2.49× | **4.2×–6.9×（中位 ~5.4×）** |
| 节省自动化时间 | 0 | 176–267 分钟（2.9–4.5 h） | **341–381 分钟（5.7–6.4 h）** |
| 预计全流程总墙钟时间（LLM 不变） | 20.8 h | 16.4–17.9 h | **14.4–15.1 h** |
| `prepare-link` 峰值内存（119k 卡） | OOM 崩溃 | 下降 ≥60% | **下降 ≥75%（<250 MiB，零 OOM）** |

---

## 2. 实测性能基线（`stein2011functional`）

### 2.1 高耗时自动化步骤排行榜（按实测墙钟耗时排序）

数据来源：`D:\zt-digest\stein2011functional\run-report.json`、完整会话日志 `transcript.jsonl`、后台任务日志 `task-*.log` 以及账本 SQLite 事件时间戳（`D:\zt-digest\stein2011functional\ledger.sqlite3`，21.38 MB，1,594 个单元，17,519 条事件）：

| 排名 | 自动化阶段 / 过程 | 实测耗时 | 占自动化总时长 (446.0m) | 占全流程总时长 (20.8h) | 实测工作量与扩展特征 | 代表任务 ID |
|---:|---|---:|---:|---:|---|---|
| 1 | `math-boundary-settle` + `math-boundary-apply`（Step 3e） | **83.9 分钟**（5,035 s） | 18.8% | 6.7% | `boundary-settle` 395 单元 = **63.4 m**（墙钟 `9.6 s/单元` vs 续约后真实耗时中位数 `76 ms`）；`boundary-apply` 1,164 卡 = **10.8 m**；修复结算（18 卡 / 9 单元）= **9.7 m** | `task-7902` (3,805 s), `task-7806` (647 s), `task-7961` (583 s) |
| 2 | `models:fill`（Step 3c，5 批 = 400 单元） | **75.9 分钟**（4,558 s） | 17.0% | 6.1% | 2,157 次分卡写入（2,135 `create_successor` + 22 `insert_card`）；**显著超线性增长**：B1[88u] 11.9m → B2[96u] 13.1m → B3[96u] 19.4m → B4[64u] 13.2m → **B5[56u] 18.4m** | 5 个 `models:fill` 批次任务 |
| 3 | `models:start` + `models:brief`（Step 3c，5 批） | **52.4 分钟**（3,144 s） | 11.7% | 4.2% | 20 次申领进程、592 次 claim、192 次 reclaim；**显著超线性增长**：4.2m → 10.0m → 13.1m → 11.5m → **13.6m** | 5 个 `models:start/brief` 任务 |
| 4 | `step6-finish`（`finalize-final` + `math-check` + `cleanup` + `verify`） | **40.2 分钟**（2,413 s） | 9.0% | 3.2% | 共跑 2 轮：第 1 轮因 152 条 M21 阻塞失败（19.0m / 1,139s）；第 2 轮通过（21.2m / 1,274s）。每轮 `math-check` 双跑 ~6.2m × 2 + 终审全局审计 4.75m（285s） | `task-9460` (1,139 s), `task-9525` (1,274 s) |
| 5 | `math-proof-apply` + `math-proof-repair`（Step 3f） | **38.4 分钟**（2,305 s） | 8.6% | 3.1% | `proof-apply`（31 处修订 + 201 单元结算）= **31.2 m**（结算循环 23.8m vs 真实工作 86s）；`proof-repair` 在 **`repair=0`** 时仍消耗 **7.2 m**（432 s） | `task-8046` (1,873 s), `task-8041` (432 s) |
| 6 | `models:review-audit` + `models:split`（Step 3c） | **~27.5 分钟**（25–30m） | 6.2% | 2.2% | 即使仅有 **3–10 条裁决**也耗时 3.3–4.2m（如 `task-6416` 仅 3 条裁决耗时 3m56s），而相邻清单时间戳实际仅隔 5–9s | `task-6416` (236 s) 等各波次任务 |
| 7 | `models:close` + `models:finish-batch`（Step 3c，5 批） | **25.7 分钟**（1,540 s） | 5.8% | 2.1% | 每批 4.3–5.7m；`refresh_shared()` + `snapshot_structures()` + `model_evidence()` 反复重读同一批模型 | 5 个 `models:close/finish` 任务 |
| 8 | `step5c-finish`（`figures -Apply`）+ `step5d-bridge-start` | **17.7 分钟**（1,061 s） | 4.0% | 1.4% | 仅修改 33 张卡 / 挂接 58 处插图；单个 `zt mcp --scope literature` 在 14 次全库 `search_cards` 上吃满 **622+ s 的 100% CPU** | `task-9400` (1,061 s) |
| 9 | `step4b`（`prepare-link` ×2 + `link/cited/term-cards:finish`） | **10.8 分钟**（650 s） | 2.4% | 0.9% | `task-8243` 在 2m12s 时触发 **Rust OOM 崩溃**（`memory allocation of 25690128 bytes failed`） | `task-8243`, `8257`, `8268`, `8412`, `9246` |
| 10 | `step5d-bridge-apply` + `step5d-term-link` + `step6-plan` | **10.3 分钟**（619 s） | 2.3% | 0.8% | 仅调度审计即耗时 318 s（5.3m）；反复导出全库标题与树 | `task-9454` (619 s) |
| 11 | `step4a-apply` + `step4a-finish`（`cards-book`） | **7.9 分钟**（471 s） | 1.8% | 0.6% | 前后重复审计 + 逐张读卡 | `task-8203` (348 s), `task-8237` (123 s) |
| 12 | `tail-lists`（Step 6.5） | **7.5 分钟**（453 s） | 1.7% | 0.6% | 仅移动 2 棵子树（`1|c`→`49`、`1|b`→`50`）+ 强制执行移后全量 `math-check` | `task-9538` (453 s) |
| 13 | `digest:finish`（Step 2，48 组） | **5.4 分钟**（326 s） | 1.2% | 0.4% | 逐组校验、覆盖率检查、预览、带键写入与回读 | `task-1065` (326 s) |
| 14 | `step5a-start`（`organize` 勘测） | **4.6 分钟**（277 s） | 1.0% | 0.4% | 触发启用模型检查的全量审计 + 主题卡片两两查重 | `task-9285` (277 s) |
| — | 其余自动化命令（准备、索引、小额重试、术语/引文启动等） | **37.8 分钟**（2,268 s） | 8.5% | 3.0% | 分散在其余 50+ 个任务中的冷启动与账本簿记开销 | 其余杂项任务 |
| **合计** | **全部自动化流水线命令（110 个任务）** | **446.0 分钟（26,761 s）** | **100.0%** | **35.8%** | **全库 118,681 卡；本书 5,062 卡；400 单元；8 理论；2,157 分卡** | — |

### 2.2 实机微基准与服务端遥测（`D:\zt`，118,681 张卡片）

在同一台宿主机器上对 `D:\zt\zt.sqlite3`（revision `266839`，118,681 卡，0 把活动树锁）的直接实测：

| 操作 | 实测墙钟耗时 | 服务端内部耗时（`D:\zt\zt.log`） | 拆解与工程含义 |
|---|---:|---:|---|
| `zt status`（常规命令，0 树锁） | **11.3 s – 19.0 s** | N/A（CLI） | 几乎瞬间打印 `locks: 0 ... integrity ok`，随后在 `coordinate_status_line()`（`coord::check()`）内卡顿 **11–18 s**！ |
| 冷启动 `zt-digest call` `get_cards(1 卡，full)` | **22,551 ms** | **638 ms**（`ctx=215`） | **~21.9 s（97.2%）** 纯粹消耗在冷启动（`zt status` + 拉起 `zt mcp` + 初始化）！ |
| 冷启动 `zt-digest call` `get_model(1 模型头)` | **8,651 ms** | **471 ms**（`ctx=215`） | **~8.2 s（94.6%）** 为冷启动开销。 |
| `zt-digest ledger status -Layer math-check` | **2,399 ms** | N/A（账本） | 并不调用 `zt`；耗时全在 `verify_schema_version()` + 全流程 `status_coverage_faults()` + `emission_faults()`。 |
| `D:\zt\zt.log` 大上下文 `get_card`（$\ge 200$ 卡） | — | **388.5 s**（401 次） | 均耗时 969 ms，峰值 **4,311 ms**，最大展开 `context_cards=1,942`（尚未计入 `<200` 卡的数千次调用）。 |
| `D:\zt\zt.log` 大上下文 `get_model`（$\ge 200$ 卡） | — | **353.4 s**（294 次） | 均耗时 1,202 ms，峰值 **4,407 ms**，最大展开 `context_cards=1,150`。 |
| `D:\zt\zt.log` 慢写锁 `apply_batch` | — | **179.4 s**（22 次记录） | 均持锁 8,156 ms，峰值 **15,398 ms**；总排队等待仅 11.7 s。 |

### 2.3 Astra 对账本事件时间戳的精确还原（结算开销铁证）

GPT-6.3-Astra 在内存中对 `D:\zt-digest\stein2011functional\ledger.sqlite3` 副本（`PRAGMA quick_check = ok`）进行了只读 SQL 统计，精确测出每个单元从最后一次心跳续约到 `completed` 提交之间的真实耗时：

| 结算过程 | 总墙钟区间 | 续约后真实处理总和 | 单单元真实耗时中位数 | 纯开销放大倍数 |
|---|---:|---:|---:|---:|
| 首轮边界结算（395 单元：386 成功，9 故障） | **3,231.7 s（53.9 分钟）** | **~35 s** | **76 ms** | **约 92× 放大！** |
| 边界修复结算（9 单元完成） | **60.9 s** | ~0.6 s | 71 ms | **约 95× 放大**（外加前置证据准备 ~522 s） |
| 证明结算（201 单元完成） | **1,426.8 s（23.8 分钟）** | **~86 s** | **424 ms** | **约 16.6× 放大！** |
| 第 1 轮 `math-check` 申领 → 完成（账本复检） | **372.7 s（6.2 分钟）** | — | — | 与前置 `math-steps.ps1` 检查完全重复 |
| 第 2 轮 `math-check` 申领 → 完成（账本复检） | **370.1 s（6.2 分钟）** | — | — | 与前置 `math-steps.ps1` 检查完全重复 |

---

## 3. 深层根因解剖（源码逐行复核）

符号约定：$N = 118{,}681$（全库卡片数）、$B = 5{,}062$（本书卡片数）、$E$（全库链接数）、$U = 400$（数学单元数；含 8 个理论头共 408 个头）、$P = 2{,}157$（模型分卡数）、$C = 1{,}201$（边界候选数）、$V = 1{,}079$（证明裁决数）、$T$（全库文本总字节数）。

### 3.1 `zt status` 启动重税（`11.3–19.0 s` × 数百次冷启动）

- **调用链：** `tools/zt-digest/src/zt.rs:152–185`（线程局部池未命中时 `start_with()`）→ `zt_check::mcp::ensure_service()`（`tools/zt-check/src/mcp.rs:350–371`）→ `observe_service()`（`166–206`）拉起 `zt status` → `src/main.rs:1791–1842`（`cmd_status()`）。
- **`cmd_status()` 实际执行的工作：**
  1. `running_service(&root)`（`src/main.rs:749–755`）：读取守护进程运行记录与 PID 存活检查（毫秒级）。
  2. `archive_facts(&root)`（`1452–1469`）：查 2 条 `metadata`（毫秒级）。
  3. `card_counts(&root)`（`src/archive.rs:946–970`）：执行 3 条独立的 `SELECT COUNT(*)`（全表、`is_topic=1`、`is_lit=1`）。
  4. `read_lock_status(&root)`（`src/main.rs:1883–1887` → `src/tree_lock.rs:3500–3548`）：无活动锁时提前返回；但一旦存在 ≥1 把活动树锁，`stored_cards()` 会加载全库卡片（$O(T + N \log N)$）。
  5. **`coordinate_status_line(&root)`（`src/main.rs:1858–1880` → `src/coord.rs:994–1089`，`coord::check()`）：** **在每一次普通 `zt status` 上无条件运行！** 它执行两遍 `cards ↔ card_identity` 全表 LEFT JOIN、三表归档坐标联表、**全库 118,681 行的 `PRAGMA foreign_key_check`**，构建全库归档坐标映射，枚举档案库里的**每一棵树**并调用 `load_tree_shape()` 校验每张卡的派生路径！
- **实机验证：** 直接运行 `zt status`（0 锁）瞬间输出 `locks: 0 ... integrity ok`，随后卡住 **~18 秒**才打印 `coordinates: ok`（总耗时 19 s）。
- **重要纠偏（Astra 复核确认）：** 普通 `zt status` 并**不会**执行全库链接索引对账（那是 `zt status --check-links`，`src/main.rs:109`）。真正元凶是 `coord::check()`（及有锁时的 `tree_lock::check()`）。

### 3.2 `figures -Apply`（单 MCP 进程吃满 `622+ s` 100% CPU）

- **精确根因（`tools/zt-digest/src/figures.rs:812–859`）：**
  1. 对每个不同的印刷图号（Stein 全书 26 张图共有 7 个印刷图号），`figures.rs:819–822` 生成 **2 次全库 `search_cards`**（`"图 {label}"`、`"图{label}"`，共 **14 次全库搜索**）。
  2. 在 `src/mcp.rs:626–640`，**每一次 `search_cards` 都会执行 `let snapshot = Snapshot::read(&root)?;`**（`src/ops.rs:2093–2117`）：加载全部 **118,681** 张卡片、全量解析 Markdown 与链接、加载全部锁/别名/归档/样式、构建全库图结构再做词法匹配！
  3. **总无效计算量：** $14 \times 118{,}681 = \mathbf{1{,}661{,}534}$ **次卡片加载与全量文本解析**，仅仅为了在一本 5,062 卡的书里找 33 张卡！
  4. **过晚过滤 + 截断正确性隐患（`figures.rs:840–858`）：** 每次全库搜索仅取前 `limit: 200` 条命中。对 `图 1`、`图 2` 这类高频图号，其他书籍的命中会直接挤掉 Stein 本书的卡片！而且 `figures.rs:845` 先对所有候选逐张发起**完整版 `get_card`**，直到第 854 行才丢弃非本书卡片。
  5. **伪批处理写入（`figures.rs:697–704, 888–897`）：** `write_batch()` 底层走的是 `calls::run()`（`calls.rs:336–368`），实际上仍然是**逐条发送独立 `edit_card` 事务**而非 `apply_batch`。
  6. **尾部多余重读（`figures.rs:907–913`）：** 改完卡后立刻又用 `get_tree` + 26 批 `get_cards(view: "text")` 读了一遍本书全部 5,062 张卡——而这恰恰是开头就该直接做、用以替代 14 次全库 `search_cards` 的唯一读取！
- **复杂度跃迁：** 现状 $O(Q(T + N\log N + E) + H \cdot R_{\text{full}} + W)$ → 新方案 $O(T_{\text{book}} + W_{\text{batch}})$（从 10.4 分钟降至 **<15 秒**）。

### 3.3 `math-boundary-settle`（63.4 m）与 `math-proof-apply`（31.2 m）

四层嵌套放大：

1. **PowerShell 逐单元拉进程（`scripts/book-digest/math-steps.ps1:117–160`）：** `Settle()` 按 16 个一页申领（`ledger next -Take 16`），然后对每一个单元独立拉起一次 `zt-digest ledger done`——边界 395 次 + 证明 201 次 + 修复 9 次 = **605 次冷启动**。
2. **重复 `Prepared::open()` 全套文件哈希校验（`ledger.rs:520–706`）：** 每次冷启动 `ledger done` 都重新解析清单、经 `check_file()`（`435–443`）重新计算最多 8 类 staging 工件的 SHA-256、拉起 `zt`（支付 `zt status` 重税）、核验档案身份并读取文献根与分组锚点。
3. **逐单元全量重解析证据 JSON 与 $O(U \cdot C)$ 线性过滤（`ledger.rs:3392–3619, 3626–3777`）：** 395 次 `boundary_finish()` 每次都把整个 `settled.json` 重新解析一遍、线性扫描全部 1,201 条候选、重建改名映射、重读存活卡片并开新写事务；201 次 `proof_finish()` 每次单独调用 `get_model` 并重解析 `applied.json`。
4. **编译器端二次方查找 + 1,201 次独立完整 `get_card`（`math.rs:2259–2268`）：** `step_boundary_settle()` 发出 1,201 条独立的完整 `get_card` RPC，再用嵌套循环 `cards.iter().find(...)` 线性扫描（$O(C^2) \approx 144$ 万次比较；`2221–2248` 还有额外的嵌套审查/配对扫描）。

### 3.4 `models:fill`（75.9 m，第 1→5 批明显超线性退化）

已在 `tools/zt-digest/src/model/compiler.rs` 与 `src/connection.rs` 中逐行证实：

1. **每次分卡落位重建整棵 5,062 卡坐标树（`compiler.rs:2879–2889` → `src/connection.rs:3945–3968`）：** 在 **2,157 次分卡写入的每一次之后**，`finish_part_op()`（`2778`）都会调用 `receipt_card_address(model, card_id)` → MCP `list_coordinates(card_id)`。而在 `zt` 内部，`list_coordinates()` 调用 `shape_of(conn, &host.0)`（`src/connection.rs:3965`）→ `coord::load_tree_shape()`，把**整棵正在膨胀的 Stein 坐标树重建了 2,157 遍**！随着本书从 ~2,500 卡增长到 5,062 卡，纯 $O(P \cdot B)$ 开销（累计加载构建 >800 万行坐标节点）完美解释了为何第 1 批（88 单元）用 11.9m 而第 5 批（仅 56 单元）反飙升至 **18.4m**！
2. **每模型无条件全树读取（`compiler.rs:4643` → `2666–2668`）：** `build_model()` 对每个模型（哪怕是毫无历史写入的新模型）都调用 `self.tree_addresses(model)` → `get_tree`，累计复杂度 $\sum_{i=1}^U B_i = O(UB_0 + pU^2)$。
3. **单卡单事务 + 每张分卡全量重写 3 次 `state.json`（`compiler.rs:2753–2818`）：** 2,157 张分卡各触发第 `2760`、`2816`、`2785` 行三次全量 `save_state()`（累计 **6,471 次全量 JSON 序列化与原子覆写磁盘**）。
4. **首次多子项写入无条件跑 `preview_part_replay()`（`compiler.rs:2796–2800` → `src/coord.rs:630–650`）：** 只要 `requests.len() > 1`（带锚点保护的写入），即使是从未崩溃过的全新操作，也会先跑一次 `apply_batch(preview: true)`——而每次 `preview: true` 都会触发 `verify_deferred_fks_in_preview()`（`src/coord.rs:634–650`），对 `COORDINATE_TABLES` 与 `card_style::TABLES` 全部 118,681 行执行 `pragma_foreign_key_check(?1)`！
5. **模型头重复构建（`compiler.rs:4357, 4569, 4814, 6074`）：** 每个模型在预检、构建、回读与状态汇报中重复执行 3–4 次完整 `get_model`/`get_card`。

### 3.5 `models:start/brief`（52.4 m）、`models:close`（25.7 m）、`review-audit/split`（27.5 m）

- **`models:start`（`model-steps.ps1:227–241`，`model/list.rs:80–107`）：** 协调器 `_claim_model_batches()`（`zt_digest_swarm_core.py:3365–3434`）共调用 `model-steps.ps1 start` **20 次**；每次都先跑 `list-models -All`（`list_trees` + `get_tree` + 对全书每一个模型头顺序跑 `get_model`，多达 408 次 RPC），仅仅为了从账本申领 16–24 个待办单元！
- **`models:brief`（`compiler.rs:4014`，`model/context.rs:423–439`）：** 尽管已有 `BriefBatchCache`，新鲜 brief 仍对每个头重复触发 `get_model` + 完整 `get_card`。
- **`models:close`（`compiler.rs:6139–6635`，`ledger.rs:16342–16500`）：** 连续运行 `refresh_shared()`、`snapshot_structures()`、逐模型 `get_model`、报告生成与 `model_evidence()`，对同一批模型反复全量重读 4–5 遍。
- **`review-audit` 与 `split`（`compiler.rs:5517–6007`）：** Astra 对比留存时间戳证实，真实解析/拆分仅耗时 **5–9 秒**；外部命令耗掉 3.3–4.2 分钟全因冷启动 `zt status`、`Prepared::open()` 以及 `step_split()` 第 5999 行在零拆分的纯修订轮次也无条件调用 `refresh_shared()` 重读整批模型头。

### 3.6 `step6-finish` 与 `math-check`（2 轮共 `40.2 m`）

1. **单头两跳引用图爆炸（`src/read.rs:459–552`）：** `math.rs:3297–3436` 顺序发出 **408 次 `get_model` + 408 次 `get_card` = 816 次完整读取**。每次 `context_with_cards()` 展开两跳入链引用者（`515–532`）并查询全上下文所有单元的所属理论（`533–541`），单次拉入 **205–1,942 张卡片**重跑 `Snapshot::from_cards_aliased()`（`D:\zt\zt.log` 实录单次 350–4,407 ms；一本 5,062 卡的书累计重复解析约 **28.5 万张次卡片**！）。
2. **背靠背双倍重跑（`math-steps.ps1:320–331` + `ledger.rs:3809`）：** `math-steps.ps1` 先跑完一遍 `check_value()`（~6.2 分钟），紧接着 `ledger done` 里的 `math_check_finish()` 在完全相同的 SQLite 版本号上再把 `check_value()` 原样重跑第二遍（又 ~6.2 分钟）！
3. **全局终审审计（`finalize.rs:1595–1648`，`audit.rs:313–414`）：** `audit::run_rereading()` 读取双工作区全部 118,681 张图卡片（终审耗时 285 s = 4.75 分钟；调度审计耗时 318 s = 5.3 分钟）。
4. **习题二次方匹配（`math.rs:363–444`）：** `exercise_faults()` 对每道印刷习题线性扫描全章卡片（$O(e \cdot b)$），且在 `3368–3423` 反复遍历树与分组投影。

### 3.7 `math-proof-repair`（`repair=0` 仍耗 7.2 m）与 `math-boundary-apply`（10.8 m）

- **`math-proof-repair`（`math-steps.ps1:299–307`）：** 先无条件跑一遍完整的 `Math 'proof-apply'` 再跑 `Math 'proof-repair'`。哪怕 `repair=0`，`step_proof_apply()`（`math.rs:2431–2614`）已对全部 1,079 条裁决地址（含 `ok` 裁决）逐张发了 **1,079 次完整 `get_card`**——然后正式结算前又把 `proof-apply` 完整重跑了一遍！
- **`math-boundary-apply`（`math.rs:2048–2144`）：** 逐条调用无批处理的 `self.write_one("create_successor", ...)`（`2096`）共 1,164 次，随后对 726 条补充候选未去重地逐张调用 `get_card` 读取单元头与新分卡（最多 **1,452 次完整 `get_card`**，`2118–2120`）。

### 3.8 `prepare-link` 内存 12 重复制与 Rust OOM（`card/relatedness.rs:60–196`）

- **重要纠偏（经 Astra 与源码确认）：** `card/relatedness.rs` **已经实现了稀疏倒排索引（`postings`）与局部 top-k 筛选（`score_scored()`，`164–196`）**，并不存在 $O(N^2)$ 稠密相似度矩阵。
- **真正 OOM 原因：** `prepare.rs:1218–1350` 与 `relatedness.rs:60–157` 在构造期对 118,681 张卡片同时驻留 **12 份冗余堆数据结构**：树标题 JSON、地址数组、完整卡片 JSON、缺口事实、候选元数据、拼接正文、`tokenized`、克隆的 `raw`（`110–123`）、`vectors`、`lookup`（嵌套 HashMap）、`postings: HashMap<String, Vec<String>>` 以及 `termsets`。在 $N=118{,}681, K=80$ 规模下，仅 `postings` 即可达 **952 万个独立堆分配 `String`**，极易触发内存耗尽崩溃（`task-8243`）。

### 3.9 `ledger status`（2.4 s）与 `zt` 内核其余热点

- **`ledger status -Layer math-check`（`ledger.rs:7487–7795`）：** 不走 `zt`，但每次必跑完整 `verify_schema_version()`（`976–1113`，含 `PRAGMA foreign_key_check` 与触发器 SQL 校验）、反序列化全部行 JSON，且即便指定 `-Layer` 仍无条件执行全流程 `status_coverage_faults()`（`7691–7717`）与 `emission_faults()`（`10748+`）。
- **`zt` 内核 `Scope::children()`（`src/read.rs:279–302`）：** 使用范围前缀查询 `location>=?1 AND location<?2` 拉出**全部后代子孙**再在 Rust 中过滤直接侧链子卡，深树下趋于二次方——尽管 `coordinates_by_parent` 索引（`src/coord.rs:367–388`）早已存在。
- **`zt` 内核反向链接维护（`src/link_index.rs:399–420, 504–568`）：** 索引就绪时已是增量更新（不重扫全库），但零散单条写入每张卡开一次事务、重复刷新相同目标的反向链接，未在 `apply_batch` 中合并目标集合。
- **`tail-lists`（7.5 m，`task-9538`）：** `src/tree_ops.rs` 中的结构移动本身已限于受影响树，7.5 分钟的大头实际是移后强制重跑的 `math-check`（816 次全量读）。

---

## 4. 已证实缺陷与逻辑不一致清单

以下全部缺陷均已对照 `E:\zet` 精确源码行号及 `D:\zt-digest\stein2011functional` 留存产物逐一核实。

### 4.1 P0 — 严重完整性缺陷

| 编号 | 源码位置 | 实证故障模式与证据 | 最小修复方案 |
|---|---|---|---|
| **BUG-01 (P0)** | `tools/zt-digest/src/ledger.rs:3619`（`boundary_finish`）、`3777`（`proof_finish`）、`2922–2971`（`math_record`） | **完成证据文件相互覆盖：** 所有边界单元共用硬编码路径 `"math/completion-boundary.json"`，所有证明单元共用 `"math/completion-proof.json"`。在 `stein2011functional` 中，**395 条边界记录有 394 条、201 条证明记录有 200 条（合计 594 条）**所指磁盘文件的当前 SHA-256 与账本记录不符！（`audit/book@3` 与 `audit/book@4` 同样覆盖了 `finalize/final-audit/audit.json`。）Astra 已在内存中证实：全部 596 份原始文档均可由 `result_json` 与改名日志按原字段序 100% 还原并精确命中原 SHA-256（未丢失卡片正文）。 | 改为按单元+内容哈希命名的不可变路径：`math/completions/<layer>/<unit_hash>-t<token>-<sha_prefix>.json`（终审审计同理）。提供只读优先的 `ledger recover-math-evidence` 恢复工具，逐条重建、核验原 SHA-256、落盘不可变文件并追加溯源事件。 |

### 4.2 P1 — 高优先级正确性、崩溃恢复与并发缺陷

| 编号 | 源码位置 | 实证故障模式与证据 | 最小修复方案 |
|---|---|---|---|
| **BUG-02 (P1)** | `scripts/book-digest/math-steps.ps1:122` vs `157` | **分页阈值不匹配导致提前退出：** 第 122 行按 `-Take 16` 拉页，第 157 行却用 `if (-not $fresh -and $page.Count -lt 64) { break }` 判断结束。因 `16 < 64` 恒成立，只要遇上一整页 16 个已见过的可重试单元，循环就会提前终止，遗漏排在后面的未见就绪单元。 | 短期将两处统一为 `$pageSize = 16`；根本修复是用原生 Rust `math-settle` 取代循环并在内存维护 `seen_units` 排除集。 |
| **BUG-03 (P1)** | `tools/zt-digest/src/math.rs:2070–2144`（`step_boundary_apply`） | **边界建卡缺乏幂等恢复：** 经由无 `op_key` 的 `calls::run()` 逐条创建最多 1,164 张卡，直到批次结束才写 `state.json`。中途崩溃会遗留孤立卡片，重试时重复建卡或覆盖原候选列表。 | 写入前先冻结确定性 `op_key` 计划，改用带键 `apply_batch` 分块提交并按块持久化回执，重试先对账已提交回执。 |
| **BUG-04 (P1)** | `tools/zt-digest/src/math.rs:2273–2276`（`step_boundary_settle`） | **重试直接删除改名日志：** 启动结算时直接 `remove_file(&moves_log)` 清空 `settle-moves.jsonl`。若前一次尝试已删除部分侧链卡（导致后续兄弟重编号）后崩溃，重试会永久销毁还原候选地址所需的改名史。 | 禁止删除 `settle-moves.jsonl`；改为追加写（append-only）带尝试标记的日志，恢复时按时间顺序复合改名映射。 |
| **BUG-05 (P1)** | `tools/zt-digest/src/math.rs:2577`（`step_proof_apply`） | **无保护读-改-写（TOCTOU 静默覆盖）：** 第 `2501–2513` 行读卡并算指纹，第 `2577` 行发送 `edit_card` 时却**未传 `base` 或 `base_fingerprint`**。期间任何并发修改都会被静默覆盖。（同步审计 `compiler.rs:5498–5508`、`6268–6286`。） | 改用带 `base_fingerprint` 的 `apply_batch` 写入（或单卡编辑必传原 `text` 为 `base`）。 |
| **BUG-06 (P1)** | `tools/zt-digest/src/lockcheck.rs:105–123`（`lock_of` / `preflight`） | **树锁预检故障放行（Fail-Open）：** 任何 MCP 错误或畸形响应均返回 `Ok(None)`（视为未加锁），导致写流程在已锁或异常档案库上继续准备和暂存。而严格的故障关闭实现 `preflight_strict()` 已在 `129–203` 行写好！ | 所有具备写能力的流程统一改调 `lockcheck::preflight_strict()`：通信/解析错误立即报错中止，已锁树返回标准 `card_locked` 停机对象。 |
| **BUG-07 (P1)** | `tools/zt-digest/src/math.rs:3297–3559`（`check_value`） | **`math-check` 跨 817 次读缺乏统一版本栅栏：** `get_tree`、`get_model`、`get_card` 分散执行，仅习题切片（`3402–3415`）校验了 revision，主循环未校验所有读处于同一 `(archive_id, archive_revision)`，且报告 JSON（`3551–3559`）未记录版本号。 | 全过程绑定单一 `(archive_id, archive_revision)`（由单事务 `get_tree_models` + 带版本校验的 `cards_with_identity` 天然保证），漂移即重试并将两者写入报告。 |
| **BUG-08 (P1)** | `tools/zt-digest/src/math.rs:363–369, 409–410, 411–444` | **M21 标题语法与索引失配 + `chapters.dedup()` 仅去连续重：** `title_label()` 拒收带章号限定的 `习题 1（2）：...`、`第 10 节问题 1*：...`（引发 Stein 152 条误报与 80 次手工改标题）；第 `410` 行 `chapters.dedup()` 仅去除相邻重复章节。 | 将 `chapters.dedup()` 改为保序唯一集合；引入共享规范化解析函数接受章号限定标题，并复用已有 `span_overlaps_card()`（`math.rs:391–402`）按源码行范围消歧；同步对齐写手提示词与 `math/source.rs`。 |

### 4.3 P2 — 中优先级可靠性与逻辑隐患

| 编号 | 源码位置 | 隐患描述 | 最小修复 |
|---|---|---|---|
| **BUG-09** | `tools/zt-digest/src/figures.rs:819–855` | 全库 `search_cards` 的 `limit: 200` 会让其他书的 `图 1`/`图 2` 挤掉本书真实命中。 | 改为本书局部扫描后自动根除（§6.6）。 |
| **BUG-10** | `tools/zt-digest/src/model.rs:51–67` | 非对象 MCP 回复被静默丢弃，导致返回 `Vec` 与输入位置错位。 | 强制要求 1:1 对应返回，异常即报错。 |
| **BUG-11** | `tools/zt-digest/src/math.rs:2262–2267` | 线性 `.find()` 未命中时静默写入 `Value::Null` 指纹而非报错。 | 改用地址 `HashMap`，缺失或重复立即失败。 |
| **BUG-12** | `tools/zt-digest/src/zt.rs:29–65` | 客户端池键未含 `archive_id`，且在 `Drop` 时根据可变环境变量重算键值。 | 创建时固化不可变三元组 `(scope_mode, edit_patience, archive_id)`。 |
| **BUG-13** | `scripts/book-digest/math-steps.ps1:325–328` | 未检查 `$LASTEXITCODE` 与返回结构即解引用 `math-check` 状态 JSON。 | 显式校验退出码与 JSON 字段后再分支。 |
| **BUG-14** | `tools/zt-digest/src/ledger.rs:856–865` | 超大 WAL 的 checkpoint 错误被静默吞掉。 | 保持非阻塞语义，记录告警与帧统计。 |
| **BUG-15** | `tools/zt-digest/src/model/compiler.rs:5999, 6268–6287` | 仅含修订、0 次拆分的 `step_split()` 仍无条件执行整批 `refresh_shared()`。 | 仅在确实发生拆分/结构变更时刷新受影响依赖。 |
| **BUG-16** | `src/archive.rs:951–963` | `card_counts()` 中失败的 `COUNT(*)` 经 `.unwrap_or(0)` 伪装为 `0`。 | 向上传播 `Result`，出错时打印 `unavailable`。 |
| **BUG-17** | `tools/zt-digest/src/math.rs:3548`, `ledger.rs:3818` | 注释与诊断仍写 `M1–M18`，而 `M19`、`M21` 已是正式阻塞规则。 | 同步更新为 `M0–M21`。 |

---

## 5. 对 GPT-6.3-Astra 方案中过度设计、过度定义与过度防御的批判与驳回

GPT-6.3-Astra 在取证阶段（账本事件时间还原、P0 证据覆盖证实、118,681 卡分母纠偏、`figures.rs` 全库搜索根因、`list_coordinates` 建树发现、`relatedness.rs` 稀疏索引纠偏）表现**极为出色，全部结论均已获源码证实**。

但在设计阶段（Astra 报告 §4–§11），Astra 出现了 **7 处典型的过度设计、过度定义或过度防御**——不仅引入多余接口与维护负担，还将本可省下的 **~140 分钟**白白留在了桌面。下面逐项给出明确驳回与更简洁高效的替代方案：

| 序号 | Astra 原方案（出处） | 问题定性 | 为何应当驳回（源码级证据） | 第 6 节采用的定稿替代 |
|---|---|---|---|---|
| **R1** | **保留 `math-check` 背靠背双倍全量执行**（§3.11、§7.5：`math-steps.ps1` 跑完 408 头全检后，`ledger.rs:3809` 立刻在同一 revision 上原样再跑第二遍） | **过度防御** | `math_check_finish()` 重跑的初衷是防止外部人或 LLM **手工篡改 JSON 文件**。当一个可信 Rust 子命令（`math-check-settle`）进程内读一次快照、算一次 M0–M21、写不可变证据并直接写账本时，**根本不存在不受信任的文件边界**！在同一 SQLite 版本号上把同一个纯确定性 Rust 函数连跑两遍不会增加任何安全性，纯白烧 **2 倍算力（6.2 分钟/轮）**！ | 仅当 `ledger done` 接收外部 `-Outputs` 文件时保留重算防线；新增原生 `zt-digest math-check-settle` 实现单次读、单次算、写不可变证据并直接提交账本。 |
| **R2** | **新增专用 MCP 工具 `resolve_cards`**（§7.2.2）以替代 `compiler.rs:2885` 的 `list_coordinates` | **过度设计** | 核查 `compiler.rs:2772–2786`：在全部 2,157 次正常建卡中，`apply_batch` **已经直接返回了提交事务内的 `receipt["address"]` 与 `receipt["moved"]`**！每次写完再多发一次 `resolve_cards` RPC 纯属多余。而且每新增一个 MCP 工具，都会永久增加所有 Agent 会话的系统提示词工具定义 Token 负担！ | 正常 `apply_batch` 提交直接采用 `receipt["address"]`（**零额外 RPC**！）；仅在极罕见的崩溃重放路径上复用已缓存的 `export_titles(tree)` 或扩展已有 `get_cards(view: "text")` 支持 `card_ids`。**驳回新增 `resolve_cards` 工具。** |
| **R3** | **版本化 `zt status --ready --json` 协议 + 旧版降级双解析器 + 7 字段客户端池键**（§7.1、§7.6） | **过度定义** | `zt` 与 `zt-digest` 同属 `E:\zet` 单体仓库、同步构建发布，搞一套 `schema_version: 1` 的 JSON 就绪协议加旧版本兼容双解析纯属样板膨胀。对短生命周期 CLI 进程里的单槽线程局部池搞 7 字段复合键同样杀鸡用牛刀。 | 新增 15 行代码的 `zt status --quick`，输出与现有完全相同的 `key: value` 行（`state`/`pid`/`archive_root`/`revision`），仅跳过 `coord::check()`/`tree_lock::check()`/`card_counts()`——`zt-check/src/mcp.rs` 解析器一行不改！池键收敛为清晰三元组 `(scope_mode, edit_patience, archive_id)`。同时把 `coord::check()` 从普通 `zt status` 拆到 `--check-coords`（与 `--check-links`/`--check-locks` 对齐）。 |
| **R4** | **在每次回滚型 `apply_batch(preview: true)` 上保留全库 118,681 行 `PRAGMA foreign_key_check`**（§4.2），且保留 `preview_part_replay()` 常规调用 | **过度防御** | `src/coord.rs:634–650` 在每次注定回滚的 `preview: true` 上对全库坐标表和样式表逐表扫 `pragma_foreign_key_check(?1)`！且 `compiler.rs:2796` 在从未崩溃过的全新多子项写入前也无条件先调 `preview_part_replay()`！ | （1）`compiler.rs:2796` 仅在**真正的崩溃恢复路径**（本次启动前 `state.json` 已存在该 `op`）才调 `preview_part_replay()`，全新写入直接走自带 `op_key` 幂等的 `apply_batch`；（2）`src/coord.rs:634–650` 对非结构性 `preview: true` 跳过全表扫描（或仅核验受影响行；真正 `COMMIT` 仍 100% 强制 SQLite 外键）。 |
| **R5** | **账本 Schema v3 迁移 + 推测性的第 3 个索引（`units_layer_state_order`）+ 旧版读取器兼容测试套件**（§5.3） | **过度设计** | Astra 自己的 SQLite 实测已证明：那两条缺索引查询在全部 48 个消化组上合计仅耗时 **35–40 ms + 90–106 ms ≈ 140 ms**！为了从 26,761 秒里抠出 **0.14 秒（0.0005%）**，去做全套 Schema v2→v3 迁移、改 `verify_schema_version()` 白名单并维护历史兼容夹具，投入产出比极低。 | **暂不引入 Schema v3 迁移。** 在 `ledger status` 中增加 `-CountsOnly`（零表结构变更即可从 2.4 s 压至 <30 ms），并在 `emission_faults()` 中把 48 次单查改为 1 次 `SELECT id, created_by FROM units` 内存哈希表——零 DDL 改动拿走同等收益。 |
| **R6** | **跨三 crate 的 13 字段 JSON 遥测协议 + 14 场景故障注入框架 + 贯通 5 子系统的 4 字段 `ExerciseKey` 结构体**（§6、§11.1、§11.4） | **过度定义** | （a）在大瓶颈未修之前先跨 3 个 crate 铺设 13 计数+11 计时结构化协议属过早基建膨胀；（b）14 个故障场景含大量对 SQLite/MCP 已有测试的排列组合重复；（c）`math.rs:370–402` **已实现 `card_source_spans()` 与 `span_overlaps_card()`**，没必要把带字节行号的 4 字段 `ExerciseKey` 塞进 5 个子系统。 | （a）用轻量 `ZT_TIMING=1` stderr 阶段计时行 + 现有 `zt.log`；（b）聚焦 **5 个真实改动边界**的精准崩溃/并发测试（§9.2）；（c）用单个 25 行 `canonical_exercise_label()` + 已有 `span_overlaps_card()` 解决全部 80 条 Stein M21 失配。 |
| **R7** | **仅做 16–32 头分块的 `get_models` + 新建 `ModelWave` 缓存层，导致 `models:fill` 仍留 31–49m、`math-check` 仍留 ~180s**（§7.2.3、§7.4、§9） | **算法挖掘不充分** | 16–32 头分块仍需把一本 5,062 卡书的重叠上下文重建 13–26 遍；且 Astra 在 `models:fill` 中仍沿用碎片化写入思路。实际上 `src/batch.rs` **已支持 64 项 `apply_batch` 与 `@@client_ref`**（`src/mcp.rs:1295`），而 `src/read.rs` 完全可以在 **1 个只读事务内**加载全书 5,062 卡 + 1 跳外部边界、建 1 次 `ModelIndex`、2 秒算完 408 个模型报告！ | （1）实现**树级 `get_tree_models(tree)`**（1 次读事务、1 份 `Snapshot`、1 份 `ModelIndex`，372 s → **~3–10 s**！）；（2）在 `models:fill` 中将单模型全部分卡（平均 5.4 张）打包为 **1 次 `apply_batch(@@client_ref)`**，把 2,157 次事务 + 6,471 次落盘压到 ~400 批 + ~400–800 次落盘！无需额外常驻 `ModelWave` 缓存子系统。 |

---

## 6. 详细加速设计（可直接落地实现）

整体架构严格留在现有三个 Rust 可执行文件（`zt`、`zt-check`、`zt-digest`）与协调器内部。**不引入新守护进程、不引入新 IPC 协议、不引入新数据库、不弱化任何一条确定性质量门禁或树锁不变量。**

```text
Swarm 协调器（zt_digest_swarm_core.py）
   │  （复用现有 ZtBatchSession 长连接管道）
   ▼
zt-digest（Rust）
   ├── [D1] 内容寻址不可变完成证据（修复 P0 BUG-01）
   ├── [D2] 亚百毫秒就绪探测（`zt status --quick`）+ 三元组客户端池键
   ├── [D3] 原生 `math-settle`（boundary/proof，扩展 DoneBatchFamily）+ 合并证明应用/修复
   ├── [D4] 单遍版本栅栏 `math-check-settle` + 极简 M21 规范化解析器
   ├── [D5] 账本驱动 `model-start` + 单模型 `apply_batch(@@client_ref)` + 直取 `receipt["address"]`
   ├── [D6] 本书局部 `figures` 扫描引擎 + 批处理 `apply_batch` 写卡
   ├── [D7] 两遍 CSR 紧凑倒排索引 `CompactRelatedness`（u32 整数 ID，内存降 >75%）
   └── [D8] `ledger status -CountsOnly` + 内存版 `emission_faults` 映射（零表结构迁移）
   │
   ▼  现有 MCP stdio 管道（`zt-check/src/mcp.rs`）
zt mcp（Rust）
   ├── `zt status --quick`（跳过 coord/lock 全扫）与 `zt status --check-coords`
   ├── `export_titles(tree, workspace)` 树级 SQL 过滤
   ├── `get_tree_models(tree)`（1 读事务、1 Snapshot、1 ModelIndex → ~2s 算完 408 模型）
   ├── `preview: true` 保存点局部外键校验（`src/coord.rs:634`）
   └── 基于 `coordinates_by_parent` 索引的 `Scope::children()`（`src/read.rs:279`）
   │
   ▼
D:\zt\zt.sqlite3（WAL、现有树锁触发器、现有 `apply_batch` `applied_ops` 回执表）
```

---

### 6.1 设计 1（P0）：不可变完成证据与可验证恢复工具

**涉及文件：** `tools/zt-digest/src/ledger.rs`（`2922–2971`, `3619`, `3777`, `9895–9899`）、`tools/zt-digest/src/finalize.rs`

1. **路径规则：** 将硬编码路径 `"math/completion-boundary.json"`（`3619`）与 `"math/completion-proof.json"`（`3777`）替换为无碰撞的单元+内容不可变路径：
   ```rust
   fn completion_artifact_relpath(layer: &str, unit: &str, token: i64, payload_sha256: &str) -> String {
       let unit_hash = &crate::canon::sha256_hex(unit.as_bytes())[..12];
       let content_prefix = &payload_sha256[..12];
       format!("math/completions/{layer}/{unit_hash}-t{token}-{content_prefix}.json")
   }
   ```
   终审审计同步采用 `finalize/audits/rev-{revision}-{content_prefix}.json`（`finalize/final-audit/audit.json` 仅作人工查阅的最新副本，不再充当账本哈希锚定路径）。
2. **只写一次原子发布：** `publish()` 在同目录写临时文件、算 SHA-256，仅当目标不存在时原子 `rename`（若已存在且内容相同则幂等复用；若存在且内容不同则 `bail!` 拒覆写）。
3. **历史证据恢复命令（`zt-digest ledger recover-math-evidence -Out <staging>`）：**
   - 先只读打开 `ledger.sqlite3`，检出所有磁盘文件 SHA-256 失配的已完成 boundary/proof 单元；
   - 按原字段顺序从 `units.result_json` 与留存改名日志重建每份文档，断言重建 SHA-256 **与账本原哈希逐字节相等**，落盘至 `math/completions/<layer>/...`，并追加 `evidence_relocated` 溯源事件，不改写原完成哈希。

---

### 6.2 设计 2（P0）：亚百毫秒就绪探测（`zt status --quick`）与客户端池加固

**涉及文件：** `src/main.rs`（`108–111`, `1791–1888`）、`tools/zt-check/src/mcp.rs`（`166–206`）、`tools/zt-digest/src/zt.rs`（`24–85`, `152–185`）

1. **`src/main.rs` 拆分状态探测：**
   - 新增 `zt status --quick`：仅执行 `Config::load()`、`running_service(&root)`、`archive_facts(&root)`（读 2 条 `metadata`）及 `daemon.run` 记录读取，输出与现有完全一致的 `key: value` 行。**零** `coord::check()`、**零** `tree_lock::check()`、**零** `COUNT(*)` 全表扫描。目标耗时：**≤50 ms**（由 11.3–19.0 s 提速 **>200×**）。
   - 新增 `zt status --check-coords`（与 `--check-links`、`--check-locks` 并列）承载全库坐标完整性检查，使默认 `zt status` 也不必每次卡顿十余秒。
2. **客户端启动改造（`tools/zt-check/src/mcp.rs:166–206`）：**
   - `observe_service()` 改调 `zt status --quick`，既有逐行解析逻辑零改动。
   - 完整保留 `archive_root` 校验、守护进程拉起/等待策略以及 `zt mcp` 侧 `boxpin` 档案身份钉死。
3. **三元组池键（`tools/zt-digest/src/zt.rs:24–85`）：**
   ```rust
   #[derive(Clone, Debug, Eq, PartialEq)]
   struct PoolKey {
       scope_mode: String,
       edit_patience_ms: u64,
       archive_id: String,
   }
   ```
   创建客户端时固化 `PoolKey`（不再于 `Drop` 阶段重读环境变量），复用前校验 `archive_id` 一致（修复 **BUG-12**）。

---

### 6.3 设计 3（P0）：原生 Rust 数学批量结算与证明合并流水线

**涉及文件：** `tools/zt-digest/src/ledger/batch.rs`（`844–885`）、`tools/zt-digest/src/ledger.rs`（`3392–3777`）、`tools/zt-digest/src/math.rs`（`2048–2614`）、`scripts/book-digest/math-steps.ps1`（`117–160`, `291–307`）

#### A. 原生 `zt-digest math-settle`（彻底取代 `math-steps.ps1:Settle`）

```text
zt-digest math-settle -Out <staging> -Layer <boundary|proof> -Evidence <relpath> [-Chunk 32] [-Lease 1800] [-Owner math-steps]
```

直接在已有 `DoneBatchFamily`（`ledger/batch.rs:844–885`，现已支撑术语与引文批结算）下扩展 `Boundary` 与 `Proof` 族：

1. **一次性初始化（每次排水仅 $O(1)$，不再 $O(U)$）：**
   - 调用一次 `Prepared::open()`（清单元数据 + 8 类工件哈希 + 单条复用 `Zt` 连接）。
   - 解析并校验一次 `settled.json` / `applied.json` 及其 SHA-256。
   - 构建 $O(1)$ 内存索引：
     - **Boundary：** `candidates_by_unit`、`reviews_by_addr`、`deletions_by_addr`、`partners_by_addr`，外加严格保序的 `RenameChain`（确保多步侧链删除重编号语义与现有一致）。
     - **Proof：** `verdicts_by_unit`、`verdicts_by_addr`、`accepted_fps`。
2. **带 `seen_units: HashSet<String>` 的分页排水循环（根治 BUG-02）：**
   - 每轮在单事务内申领最多 `Chunk`（32）个未在 `seen_units` 中的就绪单元；获取单元锁并维持块级心跳续约。
   - **批量档案核验（消灭逐单元 RPC 风暴）：**
     - 合并 32 个单元所需的全部存活卡片地址 → **1 次批量 `cards_with_identity(view: "text")`**（200 卡/块，带版本栅栏）。
     - 需要模型报告的单元 → 通过 `get_tree_models` 一次性获取（设计 4）。
   - 在内存中逐单元独立跑完 100% 既有确定性规则（指纹、保留链接、证明步骤序、边界配对）。
   - 在开启账本写事务**之前**先发布各通过单元的不可变完成证据文件（设计 1）。
   - 开启 **1 个 `BEGIN IMMEDIATE` 账本事务**，逐个复核准备哈希、`claim_token`、租约与依赖，原子提交本块全部 `done`/`fault` 状态与 `outputs`/`events`。
   - 严禁在持有账本写锁期间发起 MCP I/O；不宣称跨库原子性（依靠不可变证据 + 令牌校验保证精确崩溃幂等）。
3. **复杂度与耗时：** $O(U \cdot (T_{\text{status}} + T_{\text{prep}} + C)) \longrightarrow O(C + U + R + D + \lceil B_{\text{needed}}/200 \rceil)$。
   - 395 边界单元：**63.4 分钟 → ~25–45 秒**；201 证明单元：**23.8 分钟 → ~30–60 秒**！

#### B. `math.rs` 编译器端同步优化（`boundary-apply` / `boundary-settle` / `proof-apply` / `proof-repair`）

1. **`step_boundary_apply()`（`math.rs:2048–2144`）：** 先冻结确定性 `op_key` 计划（修复 **BUG-03**）；用 64 项 `apply_batch`（支持 `@@client_ref` 让假设作用卡引用同批反例卡）取代 1,164 次单条 `write_one()`；对单元头地址去重，用批量 `get_cards(view: "text")` 取代 1,452 次独立完整 `get_card`。
2. **`step_boundary_settle()`（`math.rs:2198–2330`）：** 用 6 次批量 `get_cards(view: "text")` 取代 1,201 次完整 `get_card`；用 `HashMap<&str, &Value>` 取代 $O(C^2)$ 线性 `.find()`（缺失即报错，修复 **BUG-11**）；禁止删除 `settle-moves.jsonl`（修复 **BUG-04**），改为追加写；将同单元/同树逆序删除打包为确认式 `apply_batch`，使反向链接只刷新一次。
3. **合并 `proof-apply` 与 `proof-repair`（`math.rs:2431–2614`, `math-steps.ps1:299–307`）：** 用 6 次批量 `cards_with_identity(view: "text")` 取代 1,079 次完整 `get_card`；用带 `base_fingerprint` 的 1–2 次 `apply_batch` 写入全部修订（修复 **BUG-05** TOCTOU）；单遍同时产出 `applied.json`（含 `archive_id`、`archive_revision`）与 `repair` 计数，若 `repair == 0` 直接进入 `math-settle -Layer proof` 复用已校验的 `applied.json`，彻底消灭白跑 7.2 分钟的冗余 `proof-repair`！

---

### 6.4 设计 4（P0/P1）：树级 `get_tree_models`、单遍 `math-check-settle` 与极简 M21 修复

**涉及文件：** `src/read.rs`（`455–610`）、`src/mcp.rs`、`tools/zt-digest/src/math.rs`（`327–450`, `3297–3559`）、`tools/zt-digest/src/ledger.rs`（`3783–3839`）

#### A. 新增树级批量模型读接口：`get_tree_models`（`src/read.rs`）

408 次 `get_model` 耗时 372 秒的本质在于每次独立展开 205–1,942 张重叠卡片（累计解析 ~28.5 万张次卡片）。

**`get_tree_models(tree, heads?, include_bodies?, expected_archive_revision?)` 算法：**
1. 开启 **1 个** SQLite 只读事务，读取 `(archive_id, archive_revision)`；若传入 `expected_archive_revision` 且不匹配，返回标准 `revision_drift`。
2. **1 条 SQL** 一次性加载 `tree` 内全部存活卡片（Stein 为 5,062 行，约 40 ms）。
3. 通过**集合式 SQL JOIN** 一次性拉取本树卡片在 `links` 表上的精确 1 跳 + 2 跳外部边界卡片（仅加载树外依赖/引用者并全局去重，通常仅数百张，而非 408 × 1,000）。
4. 构建 **1 份 `Snapshot::from_cards_aliased()`** 与 **1 份 `ModelIndex`**（直接复用 `src/ops.rs:2748–2817` 与 `src/model.rs:1332` `structure_in_indexed()`）。
5. 共享该 `ModelIndex` 计算全部请求模型头（或全树全部单元+理论头）的 `snapshot.model(&head)` 报告，直接从 `snapshot.parsed` 附带 `head.body`（及可选的 `parts[].body`），**同步消灭第二遍 408 次 `get_card` 循环**！
6. 输出受 64 MiB 上限保护（Stein 408 个头含正文约 8–15 MB，单次直出绰绰有余；如超限支持按 `heads` 切片）。

**严格等价验证：** 在复制的 Stein 夹具上，将 `get_tree_models("stein2011functional")` 与 408 次独立 `get_model()` 输出逐字段对拍，确保共享 `Snapshot` 中的树内其余卡片绝不改变归属、导入、越界引用检测、`load`/`used_by` 或理论边界。

**复杂度跃迁：** ~285,000 张次卡片解析 → ~5,500 张卡片解析（**CPU 降低 ~50×**；372 s → **~3–10 s**！）。

#### B. 单遍版本栅栏 `math-check-settle`（对应驳回 R1）

1. 将 `math.rs:3297` `check_value()` 拆分为 `load_math_snapshot(zt, key)`（1 次 `get_tree_models(tree, include_bodies: true)` + 非模型卡片的批量 `get_cards(view: "text")`，全程断言同一 `(archive_id, archive_revision)`，修复 **BUG-07**）与纯计算函数 `evaluate_math(&snapshot, &source_index)`（习题按章+标签建 `HashMap` 索引，消灭 $O(e \cdot b)$ 扫描）。
2. 新增 `zt-digest math-check-settle -Out <staging>`：加载一次、计算一次、报告记录 `archive_id` 与 `archive_revision`、发布不可变证据（设计 1），并在 `blocking == 0` 时进程内直接提交 `math-check/book@1`（外部 `ledger done -Outputs <file>` 仍保留原重算防线）。
3. **效果：** `math-check` 从 **~12.4 分钟/轮**降至 **~15–30 秒**！同时顺带把 `tail-lists`（Step 6.5）从 7.5 分钟压至 **<45 秒**。

#### C. 极简 M21 习题标签规范化（对应驳回 R6，修复 BUG-08）

- 用保序唯一集合替换 `chapters.dedup()`（`math.rs:410`）。
- 抽出单一 25 行共享函数 `canonical_exercise_label(chapter, title)` 供 `math/source.rs` 与 `math.rs:363` 共用：剥离可选的 `第 <sec> 节` 前缀、`习题`/`问题` 前缀以及括号章号限定（如 `（2）`），规范化末尾 `*` 与 `.`；当裸编号（如 `问题 1`）与带节编号（如 `9.1`）存在差异时，直接调用**现成已实现的 `span_overlaps_card()`（`math.rs:391–402`）**按源码行号范围精确消歧，仍严格拦截真正漏题、重复建卡与无法消歧的编号冲突。

---

### 6.5 设计 5（P0/P1）：零浪费模型脚手架（`models:start/brief/fill/close/split`）

**涉及文件：** `tools/zt-digest/src/model/compiler.rs`、`tools/zt-digest/src/model/context.rs`、`scripts/book-digest/model-steps.ps1`、`C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py`

1. **账本驱动的原生 `zt-digest model-start`（`models:start/brief`：52.4 m → ~4–8 m）：**
   - 彻底停止在每波申领时调用 `list-models -All`（`model-steps.ps1:227–241`）！
   - `zt-digest model-start -Out <staging> -Owner swarm-models -Take 96 -Lease 7200` 直接从 `ledger.sqlite3` 申领最多 `Take` 个就绪单元并接管已持租约，从冻结的 `inputs_json` 读取模型头地址，再用 1 次 `get_tree_models` 拉取本批申领头及其直接依赖，单遍生成所有 brief（消除 `compiler.rs:4014` 与 `context.rs:423–439` 的重复 `get_model`/`get_card`）。`list-models -All` 仅留作人工盘点。
2. **单模型 `apply_batch(@@client_ref)` + 直取 `receipt["address"]`（`models:fill`：75.9 m → ~6–12 m）：**
   - **跳过无条件 `tree_addresses()`（`compiler.rs:4643`）：** 对无历史放置 ID / 移动 / 合并的新模型直接跳过 `get_tree`（消灭 400 次膨胀全树读取，$O(UB_0 + pU^2) \to O(1)$）。
   - **每模型合并为 1 次 `apply_batch`：** Stein 平均每模型仅 5.4 张分卡，远低于 `apply_batch` 64 项上限。为每张分卡分配确定性 `op_key` 与 `client_ref`（`"p0"`, `"p1"`, ...），让后置分卡通过 `@@p0` 在同一事务中直接引用前置新建分卡！意图仅在批次前写 1 次 `state.json`，回执在批次后写 1 次 `state.json`——**6,471 次全量落盘骤降至 ~800 次**。
   - **彻底消灭 2,157 次 `list_coordinates()`（对应驳回 R2）：** 正常 `apply_batch` 提交后直接读取返回项的 `receipt["address"]`（及 `receipt["moved"]`），**零次 `list_coordinates`，零次 `coord::load_tree_shape()` 全树重建**！仅在崩溃重放路径才用缓存的 `export_titles(tree)` 批量解析旧 `card_id`。
   - **崩溃专用 `preview_part_replay()`（对应驳回 R4）：** `compiler.rs:2796` 仅当 `op` 在本次启动前已存在于 `state.json` 时才调用预览重放；首次写入直走 `apply_batch`。
3. **精简 `models:close`、`review-audit` 与 `split`（53.2 m → ~6–10 m）：**
   - `step_close()` 与 `finish-batch` 每批调用 1 次 `get_tree_models(tree, heads: batch_heads)`，将只读快照一路贯通结构快照、门禁检查、报告生成与 `model_evidence()`（5 遍读合并为 1 遍）。
   - `step_split()`（`compiler.rs:5999`）在 `splits_applied == 0` 时完全跳过 `refresh_shared()`（修复 **BUG-15**）；发生拆分时仅刷新实际引用被拆卡的模型头。
   - `review-audit` 与 `split` 经协调器现有长连接 `ZtBatchSession` 调度，彻底消除每波次冷启动开销。

---

### 6.6 设计 6（P1）：本书局部 `figures` 扫描引擎与树级 `export_titles`

**涉及文件：** `src/read.rs`（`1087–1148`）、`tools/zt-digest/src/figures.rs`（`808–925`）

1. **扩展 `export_titles`（`src/read.rs:1087`）：** 增加可选 `"tree": "<key>"` 参数，在 SQL 层直接按树过滤，避免全库扫描。
2. **重写 `figures.rs:811–916` 发现与应用流程：**
   - 第 1 步：调用 `lockcheck::preflight_strict()`（修复 **BUG-06**）。
   - 第 2 步：调用 1 次 `export_titles(tree: key, workspace: "agent")` 获取本书全部 5,062 张卡地址（过滤根卡与节锚点）。
   - 第 3 步：用 `cards_with_identity(view: "text")`（26 块 × 200 卡）**一次性**读出本书全部正文。
   - 第 4 步：将所有印刷图号（`图 {label}`、`图{label}`）编译为单个 `RegexSet`/多模式匹配器，在内存中 **<50 ms** 扫完 5,062 张卡并合并读者标注的 `related` 关联。
   - 第 5 步：将所有需挂图卡片（Stein 为 33 卡 + 1 根卡 = 34 项）打包为带 `base_fingerprint` 的 **1 次 `apply_batch`** 原子写入（1 次事务、1 次反向链接刷新）。
   - 第 6 步：直接在内存更新那 33 条正文后计算 `figure_presence()`，彻底省掉尾部的第二次 5,062 卡重读！
3. **效果：** 消灭 **14 次全库 `Snapshot::read()`（166 万次卡片加载）**、根治 **BUG-09**（跨书 200 条截断），**`figures -Apply` 从 622+ s 降至 ~5–12 s（~60× 提速）！**

---

### 6.7 设计 7（P1）：两遍 CSR 紧凑倒排索引 `CompactRelatedness`（根治 OOM）

**涉及文件：** `tools/zt-digest/src/card/relatedness.rs`、`tools/zt-digest/src/prepare.rs`（`1218–1350`）

保留现有 `Relatedness` 供需要 `termsets`/重叠回退的调用方使用，为只调 `find()` 的 `prepare-link` 新增零冗余紧凑引擎 `CompactRelatedness`：

```rust
#[derive(Clone, Copy)]
struct CompactPosting {
    doc: u32,      // 4 字节（支持 42.9 亿张卡）
    weight: f64,   // 8 字节（保留 f64 确保与旧版分数/排序逐位一致；结构体 16 字节对齐）
}

pub struct CompactRelatedness {
    addresses: Vec<String>,           // doc_id -> 地址（每文档仅 1 次分配）
    doc_offsets: Vec<u32>,            // CSR 文档向量偏移（长度 N+1）
    doc_terms: Vec<u32>,              // 扁平化每文档 top-K 词项 ID
    doc_weights: Vec<f64>,            // 扁平化 L2 归一化 TF-IDF 权重
    post_offsets: Vec<u32>,           // CSR 倒排表偏移（长度 V+1）
    postings: Vec<CompactPosting>,    // 扁平连续倒排数组（零 String 堆分配！）
}
```

**两遍有界内存构建算法：**
- **第 1 遍（流式统计 DF 与词表）：** 按 200 卡/块从 `zt` 流式读取 `get_cards(view: "text")`，立即提取缺口分类所需最小字段，分词并累计 `df[term_id]`，**随即释放原始 JSON 与正文**，绝不让 12 份全库大对象同时驻留内存。
- **第 2 遍（CSR 扁平化落位）：** 完全沿用既有分词器、标题加权、DF 公式、L2 归一化、top-`K`（`keep=80`）截断与确定性平手排序，通过两遍计数排序直接写入预分配的扁平 `post_offsets` + `postings` 数组（构建完成后即可丢弃 `term_ids: HashMap<String, u32>`）。
- **查询（`find(doc_id, top_5)`）：** 使用可复用的 `scores: Vec<f64>` + 稀疏清零索引表 `touched: Vec<u32>`（零每查询 HashMap 分配），配合 `select_nth_unstable_by` 完成极速精确 top-5 选取。
- **内存账（$N = 118{,}681, K = 80$，典型 ~500 万倒排项）：** 旧版 ~1.5–2.8+ GiB → `CompactRelatedness` 约 **150–220 MiB**（**峰值内存降低 80–90%**，25 万卡规模下亦零 OOM，且连续内存布局使查询打分快 5×–10×）。

---

### 6.8 设计 8（P2）：零迁移账本优化、局部预览外键与索引化 `Scope::children()`

1. **轻量 `ledger status -CountsOnly`（`ledger.rs:7720–7795`，对应驳回 R5）：** 仅执行单条 `SELECT layer, state, COUNT(*) FROM units WHERE (?1='' OR layer=?1) GROUP BY layer, state` + `invocation_counts`，跳过行 JSON 反序列化与全流程 `status_coverage_faults()` / `emission_faults()`，输出显式标注 `"projection": "counts_only"`。**耗时：2,399 ms → <25 ms（~100× 提速），零表结构迁移。** 同时在完整 `emission_faults()`（`ledger.rs:10836`）中用 1 次 `SELECT id, created_by FROM units` 建内存哈希表取代 48 次全表扫描。
2. **局部 `verify_deferred_fks_in_preview`（`src/coord.rs:630–650`，对应驳回 R4）：** 非结构性 `apply_batch(preview: true)`（纯建卡/改卡）不可能破坏未触及的 118,681 行档案坐标，预览阶段仅校验受影响行（真正 `COMMIT` 仍执行完整 SQLite 延迟外键校验）。
3. **索引化 `Scope::children()`（`src/read.rs:279–302`）：** 当 `coord::installed(conn)` 为真时，直接查已有索引 `coordinates_by_parent`（`src/coord.rs:367–388`）获取直接侧链子卡，取代拉出全部子孙再在 Rust 丢弃的前缀范围扫描。
4. **其余阶段针对性收口：**
   - `bridge-start`（`bridge.rs:485–579`）：用 `export_titles` + `get_tree_models` 取代逐树 `get_tree` + 逐头 `get_model`。
   - `step6-plan` 与 `organize-survey`：同一 `archive_revision` 下安全复用已校验审计输入；`organize/common.rs:87–104` 仅取本书 `get_tree_models` 而非全库模型上下文。
   - `cards-book`、`digest:finish`、`link:finish`：改用批量 `cards_with_identity(view: "text")` 与共享 `Prepared::open()`。

---

## 7. 语言与脚本下沉决策矩阵

**原则：** 只将**跨进程/跨 IPC 循环放大**或**反复全扫档案库/账本**的热路径下沉至 Rust（`zt-digest`）；不重写每阶段只执行一次的薄 PowerShell 封装层（避免无谓回归风险）。

| 脚本 / 模块 | 优先级 | 决策 | 具体动作 |
|---|---|---|---|
| `scripts/book-digest/math-steps.ps1` | **P0** | **热循环下沉 Rust** | 用 `zt-digest math-settle` 替换 `Settle()`（`117–160`）；合并 `proof-apply` + `proof-repair`（`299–307`）；`math-check`（`320–331`）改走 `zt-digest math-check-settle`。 |
| `scripts/book-digest/model-steps.ps1` | **P0** | **`start` 申领下沉 Rust** | 用原生 `zt-digest model-start` 替换 `list-models -All` + `ledger next` 循环（`227–241`）；保留现有原生批命令调用。 |
| `zt_digest_swarm_core.py`（共享协调器） | **P1** | **保留 Python；薄路由更新** | 将 `review-audit`、`split`、`math-settle`、`model-start` 及 `-CountsOnly` 状态查询统一走现有长连接 `ZtBatchSession`（`262–425`）。 |
| `scripts/book-digest/layer-steps.ps1` | P2 | **保持薄封装不动** | 已调用原生 `finish-batch`（`770–777`）与 `-All` 申领（`488`）。 |
| `scripts/book-digest/term-steps.ps1` | P2 | **保持薄封装不动** | 已调用 `ledger done -UnitsFile`（`169, 282, 361`）。 |
| `scripts/book-digest/cited-steps.ps1` | P2 | **保持薄封装不动** | 已调用原生批量完成（`216, 255, 297`）。 |

---

## 8. 量化加速预算总表

将 `stein2011functional` 实测基线（446.0 分钟）与 Astra 保守预估、本定稿设计（纳入驳回 R1–R7 后）逐阶段对比：

| 自动化阶段 | 实测基线（分钟） | Astra 预估（分钟） | **本定稿目标（分钟）** | 核心加速手段 |
|---|---:|---:|---:|---|
| 1. `math-boundary-settle` + `boundary-apply` | 83.9 | 17–29 | **3–6** | 原生 `math-settle`（消除 404 次冷启动与 $O(U \cdot C)$ 重解析）+ `apply_batch` + 批量 `get_cards(text)` + HashMap |
| 2. `models:fill`（5 批，2,157 分卡） | 75.9 | 31–49 | **6–12** | 消除 2,157 次 `list_coordinates` 全树重建（直取 `receipt["address"]`）+ 单模型 `apply_batch(@@client_ref)` + 跳过 `get_tree` + 崩溃专用预览 |
| 3. `models:start` + `models:brief`（5 批） | 52.4 | 13–25 | **4–8** | 账本驱动原生 `model-start`（消除 20× `list-models -All`）+ `get_tree_models` + brief 去重读 |
| 4. `step6-finish`（终审 + `math-check` ×2 轮） | 40.2 | 14–24 | **8–13** | 单遍 `math-check-settle`（R1）+ `get_tree_models`（12.4 m → ~20 s！）+ M21 修复（避免第 2 轮全量返工）；全局终审审计保留 ~4–5 m |
| 5. `math-proof-apply` + `math-proof-repair` | 38.4 | 8–16 | **2–4** | 原生 `math-settle -Layer proof` + 单遍合并 apply/repair + 批量 `get_cards(text)` + `apply_batch` 批量修订 |
| 6. `models:review-audit` + `models:split` | 27.5 | 20–26 | **3–6** | 长连接 `ZtBatchSession` + `zt status --quick` + 0 拆分轮次跳过 `refresh_shared()`（BUG-15） |
| 7. `models:close` + `models:finish-batch` | 25.7 | 12–19 | **4–7** | 每批 1 次 `get_tree_models` 贯通 close、snapshot、report 与 `model_evidence()` |
| 8. `figures -Apply` + `bridge-start` | 17.7 | 4–9 | **2–4** | 本书局部 `figures`（622 s → <12 s，0 次全库搜索）+ `apply_batch` + `bridge-start` 改用 `get_tree_models` |
| 9. `step4b`（`prepare-link` + 收尾） | 10.8 | 5–8 | **3–5** | `CompactRelatedness`（零 OOM，不再触发 `task-8243` 重试，CSR 连续内存极速打分）+ `zt status --quick` |
| 10. `bridge-apply` + `term-link` + `step6-plan` | 10.3 | 5–8 | **4–6** | 树级 `export_titles(tree)` + 批处理写入 + 同版本复用审计输入 |
| 11. `cards-book`（`step4a`） | 7.9 | 4–6 | **3–4** | 批量 `cards_with_identity(text)` + 带键 `apply_batch` |
| 12. `tail-lists`（Step 6.5） | 7.5 | 4–6 | **1–2** | 移后强制 `math-check` 经 `get_tree_models` 由 ~6.2 m 降至 ~20 s |
| 13. `digest:finish`（Step 2，48 组） | 5.4 | 2–4 | **2–3** | 共享 `Prepared::open()` + `zt status --quick` + 局部预览外键校验 |
| 14. `step5a-start`（`organize` 勘测） | 4.6 | 3–4 | **2–3** | 改用本书 `get_tree_models` 而非全库模型上下文 |
| 15. 其余杂项自动化命令（50+ 任务） | 37.8 | 37.8 | **18–22** | `zt status --quick`（每次省 ~15 s × 50+ 冷启动 ≈ 省 12–15 m）+ `ledger status -CountsOnly` |
| **自动化总耗时** | **446.0 分钟（7.43 h）** | **179–270 分钟** | **65–105 分钟（中位 ~82 分钟）** | **自动化部分提速 4.2×–6.9×（净省 5.7–6.4 小时！）** |

*说明：* 在 `stein2011functional` 实际执行中，所有头部自动化阶段（`models:start/fill/close`、`boundary-settle`、`proof-apply`、`figures`、`step6-finish`）均位于同步栅栏关键路径上，因此上述 5.7–6.4 小时节省几乎 1:1 转化为端到端总墙钟时间缩减（20.8 h → **~14.4–15.1 h**）。

---

## 9. 分阶段实施路线图与验收测试套件

### 9.1 三个聚焦发布版本

#### Release 1 — P0 证据完整性修复、轻量就绪与原生数学结算（最高 ROI：净省 ~145–160 分钟）
1. **BUG-01（P0）：** 内容寻址不可变完成证据路径（设计 1）+ `ledger recover-math-evidence` 历史恢复与哈希校验命令。
2. **设计 2：** `zt status --quick` + `zt status --check-coords`，`zt-check/src/mcp.rs:observe_service()` 切换 `--quick`，三元组客户端池键（**BUG-12**）。
3. **设计 3：** 原生 `zt-digest math-settle`（`boundary` / `proof`）、合并单遍 `proof-apply/repair`、`math.rs` 批量读 + HashMap + 批处理 `boundary-apply`（修复 **BUG-02/03/04/05/11**）。
4. **BUG-06 & 设计 8a：** 全部写流程改调 `lockcheck::preflight_strict()`；新增 `ledger status -CountsOnly` 与内存版 `emission_faults` 映射（零表结构迁移）。

#### Release 2 — 树级模型投影、零浪费模型脚手架与本书局部 `figures`（净省 ~155–185 分钟）
1. **设计 4：** `src/read.rs` 实现 `get_tree_models(tree)` + 单遍版本栅栏 `math-check-settle`（**BUG-07**）+ 极简 M21 规范化解析器与去重修复（**BUG-08/17**）。
2. **设计 5：** 账本驱动 `model-start`；单模型 `apply_batch(@@client_ref)` + 直取 `receipt["address"]`（0 次 `list_coordinates`）、条件 `tree_addresses()`、崩溃专用 `preview_part_replay()`、局部 `verify_deferred_fks_in_preview`（`src/coord.rs:634`）、条件 `refresh_shared()`（**BUG-15**）。
3. **设计 6：** 树级 `export_titles(tree)` + 本书局部 `figures` 扫描与批写引擎（**BUG-09**）。

#### Release 3 — 紧凑防 OOM `CompactRelatedness` 与剩余收口（净省 ~20–35 分钟 + 根治 OOM）
1. **设计 7：** 为 `prepare-link` 落地两遍 CSR `CompactRelatedness`（12 万–25 万+ 卡规模零 OOM）。
2. **设计 8c & P2 清零：** `Scope::children()` 走 `coordinates_by_parent` 索引；`bridge-start` / `organize-survey` / `cards-book` 批量读升级；清理其余 P2 缺陷（**BUG-10/13/14/16**）。

### 9.2 基准验收与聚焦 5 边界崩溃/并发测试套件

全部验证严格在**复制出的 119k 卡档案库副本与 staging 副本**上运行（绝不触碰线上 `D:\zt`），配合轻量 `ZT_TIMING=1` 阶段计时。

#### 性能验收门槛（119k 卡 Stein 副本夹具）

| 基准项 | 实测基线 | 验收目标 |
|---|---:|---:|
| `zt status --quick`（p95） | 11,300–19,000 ms | **≤150 ms** |
| 冷启动单卡 `get_cards(view: "text")`（p95） | 22,551 ms | **≤600 ms** |
| `ledger status -Layer math-check -CountsOnly`（p95） | 2,399 ms | **≤50 ms** |
| 395 单元 `math-settle -Layer boundary` | 3,805 s（63.4 m） | **≤60 s** |
| 201 单元 `math-settle -Layer proof` | 1,427 s（23.8 m） | **≤90 s** |
| `figures -Apply`（Stein，33 卡 / 58 处挂图） | 622+ s CPU | **≤20 s**（0 次全库搜索） |
| `get_tree_models("stein2011functional")`（408 头） | ~372 s（816 RPC） | **≤15 s**（1 次读事务） |
| 完整 `math-check-settle`（408 头 + 259 习题） | ~740 s（2 遍全跑） | **≤45 s**（单遍） |
| `models:fill`（400 单元 / 2,157 分卡） | 4,558 s（75.9 m） | **≤720 s（12 m）**（正常路径 0 次 `list_coordinates`） |
| `prepare-link`（119k 卡） | OOM 崩溃 | **零 OOM；峰值内存 ≤300 MiB（降幅 ≥75%）** |

#### 正确性等价门槛
- 在 Stein 副本上与基线逐字段严格等价：`get_tree_models` vs 408 次独立 `get_model`；`CompactRelatedness::find()` top-5 候选与得分 vs 旧版 `Relatedness::find()`；M0–M20 故障集合完全一致（400 单元、8 理论；M21 针对 80 条 Stein 标题的差异单独人工复核）；`zt status --check-locks`、`--check-links`、`--check-coords` 全部 `ok`；100% 账本完成证据路径在磁盘上存在且 SHA-256 严格一致。

#### 聚焦 5 边界崩溃与并发测试（对应驳回 R6）
1. **不可变证据崩溃：** 写完 `math/completions/...json` 但在 `ledger.sqlite3` `COMMIT` 前崩溃 → 重试幂等完成、SHA-256 匹配且绝不覆盖其他单元文件。
2. **模型 `apply_batch` 崩溃 + `op_key` 重放：** `zt.sqlite3` 提交 6 张分卡的 `apply_batch` 但在 `state.json` 落盘回执前崩溃 → 恢复走 `preview_part_replay`/`op_key` 重放，精确找回 6 个 `card_id` 与 `address`，**零重复建卡**。
3. **边界删卡中途重试：** 删除 22 张侧链卡中的第 5 张后崩溃 → 重试保留追加写 `settle-moves.jsonl`，按时序复合改名链并正确定位全部存活候选卡。
4. **证明修订 TOCTOU 拦截：** 在 `proof-apply` 读与写之间并发修改某证明分卡 → `apply_batch` 因 `base_fingerprint` 失配拒绝写入，绝不静默覆盖。
5. **严格锁预检 + 版本漂移：** 写阶段前加锁（或注入 MCP 通信错误）→ `preflight_strict()` 故障关闭（返回 `card_locked` 或基础设施报错，零暂存修改）；`math-check-settle` 期间并发改写无关卡片 → `expected_archive_revision` 失配自动干净重跑只读加载。
