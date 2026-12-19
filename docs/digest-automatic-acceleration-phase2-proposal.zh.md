# ZET 自动消化流水线——第二阶段（后 D8）加速提案与详细设计

Owner: Xingtong Chen

**状态：** 提案与详细设计（已完成只读取证审计与过度设计驳斥审查，待实现）  
**实测基线：** 10 篇经典经济学论文 `/zt-econ-digest-swarm` 批量消化（`spence1973job`、`autor2003skill`、`acemoglu2005institutions`、`acemoglu2011skills`、`katz1992changes`、`acemoglu2002reversal`、`card1999causal`、`bloom2007measuring`、`cunha2007technology`、`acemoglu2018race`；新增 **4,745** 张卡片、**49** 个模型、**771** 个术语、当前日志已验证 **439** 条桥接），写入实时档案 `D:\zt`（总计 **154,450** 张卡片、`zt.sqlite3` 体积 **1,496.47 MiB**，修订号 `347361`；`zt 0.81.0`、`zt-digest 0.68.3`、`zt-check 0.25.2`，HEAD `4fdaf34c`，已包含第一阶段 D1–D8 提交 `18549341`）。  
**审计来源：** Antigravity 负责实时批处理耗时统计、SQLite 剖面分析、六大瓶颈框架构建及 8 项过度设计逐条驳斥（`R1–R8`）；**GPT-6.3-Astra**（Codex，`high` 推理强度，标准档，`ASTRA_SESSION=01a28f32-e3dc-7160-8807-0f0c3b604de5`）负责独立深度源码审计、SQLite `EXPLAIN QUERY PLAN` / `dbstat` 验证、Staging 账本重建、缺陷清单及 R1–R8 二轮收敛审查。所有引用的文件路径、行号与查询计划均在 HEAD `4fdaf34c` 上只读核验，未修改任何档案或工作区代码。

---

## 一、执行摘要

第一阶段（提交 `18549341`，D1–D8；见 [digest-automatic-acceleration-proposal.zh.md](file:///E:/zet/docs/digest-automatic-acceleration-proposal.zh.md)）解决了单书数学消化的多处核心瓶颈（`zt status --quick`、本书范围 `figures -Apply`、原生 `math-settle`、按模型批写的 `models:fill`、`get_tree_models` 以及 D7 `CompactRelatedness`）。

但当档案规模增长至 **154,450 张卡片 / 1.5 GB** 且任务升级为 **10 本书并行批量消化**时，非 LLM 的「自动确定性流水线」暴露出第二批严重的性能与内存病灶：
- 步骤 0–7b 的 46 个自动后台任务累计耗时 **308.7 分钟（5.15 小时）**，加上从 Step 7c `post-dialogue:start` 产物时间戳重建的 **~61.9 分钟**，纯本地自动处理合计消耗 **~370.6 分钟（6.18 小时）**。
- `zt-digest skeleton -Step plan` 在并发执行时单进程内存峰值飙升至 **~5.5 GB**，导致线上 Rust OOM 崩溃（`memory allocation of 4194304 bytes failed`，`task-4562`）。
- 审计共暴露 **4 个 P0 级完整性/并发/崩溃缺陷**（含 Bridge TOCTOU 静默覆盖写入竞态、4 本书续跑后历史 Bridge 凭证 SHA-256 失配、Skeleton 与 Node 写入缺少 `base` 保护，以及 5.5 GB Audit OOM）及 **18 个 P1/P2 缺陷**。

### 核心结构性诊断

我们的实测与 GPT-6.3-Astra 的独立取证共同指向同一根本病灶：**在 154k 卡片（含 54,730 张 `~` 原文连接子树卡与 69,935 条持久化句柄）和多书批处理场景下，大量只需要局部数据的操作仍在反复触发全档案 SQLite 扫描、全档案 JSON 传输与逐书重复建索引。**

以下七大根因贡献了 ~371 分钟中超过 85% 的时间：

1. **每次读取隐藏的两处全量身份表扫描（单次读取白耗约 1.5 秒）：**
   - `coord::aliases(conn)`（[src/coord.rs:1293–1307](file:///E:/zet/src/coord.rs#L1293-L1307)）在**每一次** `Scope::new()`（`get_card`、`get_model`、`get_tree_models`、`get_tree`、`hub_read`）中无条件扫描全部约 154,450 条存活 `card_identity` × 69,935 条 `card_handles` × `cards`，**每次耗时 `815–989 ms` 却返回 `0` 行**！
   - `incoming_many()` 中的 `MATCHED_LINK_TARGETS`（[src/read.rs:608–626, 1747–1769](file:///E:/zet/src/read.rs#L608-L626)）被 SQLite 查询优化器重排为第二次全扫描 `card_identity_live_address`——仅将一处 `JOIN` 改为 `CROSS JOIN`，单模型头实测即从 **`618.14 ms` 降至 `0.33 ms`（提速 1,870 倍）**！
2. **全档案 `audit::run()` + 5.5 GB 内存 OOM + Skeleton 20 次重复审计（~82 分钟）：** 哪怕只审计单本书（如仅 108 张卡的 `spence1973job`），[audit.rs:475–518](file:///E:/zet/tools/zt-digest/src/audit.rs#L475-L518) 仍通过 MCP JSON 拉取**全部 154,450 张卡的完整正文**（349.90 MiB UTF-8，且 JSON 同时含 `text` 与 `body`），在内存中把 154,442 个 `serde_json::Value` 整份克隆一次（峰值 ~5.5 GB → OOM），并每次向磁盘写出 **44 MB** 的 `audit-sources.json`（含全库 154,450 行）；同时协调器在三处（`zt_digest_swarm_core.py:5665, 5947, 5982`）反复传入已过期的 `-Audit organize/audit/audit.json`，导致 10 本书的 Skeleton 强行执行了 **20 次全档案审计**！
3. **Bridge 二次复杂度算法 + 4,782 次单卡读取 + 整书 `partial` 级联重跑（82.3 分钟）：** 14 轮 Bridge 规划共读取 1,526 棵树（1,396,080 条摘要）、重建 14 次相关性索引、执行 $O(SN)$ 与 $O(UN+\sum H_t^2)$ 嵌套线性查找、发送 **4,782** 次完整 `get_card` RPC；并且因为跨书先后写入仅使 **19 条提案（11 张目标卡）** 指纹变动，却迫使 4 本书全部推倒重跑 `bridge-r1`！
4. **Step 2/3/4 隐藏的 N+1、二次复杂度与未缓存循环（96.4 分钟）：**
   - `digest:finish`（21.5 分钟）：165 组顺序提交产生 165 个不同修订号，令 `ArchiveCheckCache` 连续失效 165 次、每次全库 `export_titles({})`（154k 行）——**但文献笔记本身根本不启用 I6 规则**（[policy.rs:308–320](file:///E:/zet/tools/zt-check/src/policy.rs#L308-L320)）！
   - `events:start` + `findings:start`（21.3 分钟）：[event/layer.rs:484–488](file:///E:/zet/tools/zt-digest/src/event/layer.rs#L484-L488) 名为 `get_cards()` 的辅助函数实际逐张发出 **1,861 次完整 `get_card` RPC**（824 + 1,037），最后却只取 `type` 和 `title`！
   - `models:brief`（~12 分钟）：[model/context.rs:902–931](file:///E:/zet/tools/zt-digest/src/model/context.rs#L902-L931) 的 `block_catalogue()` 对外部 1,786 个模型头逐个扫描全部 154,450 行（$O(HN)$）。
   - `findings:finish`（9.6 分钟）：165 组实际只跨越 10 个修订号，却调用未缓存的 `check.run(zt)`。
   - `prepare-link`（`step4b-start`）：10 本书生成的 `cards-all.md`（各 10.1 MB）**SHA-256 完全一致**，却重复拉取全文献正文并重建索引 10 次。
5. **两处全库扫描的 Term SQL 缺陷（[src/term.rs:451–459, 712–732](file:///E:/zet/src/term.rs#L451-L459)）：** `COALESCE(location, citation_key) = ?3` 破坏索引（**`455.67 ms` → `3.92 ms`**）；全局对 528,102 条术语链接分组后再在 Rust 中过滤本书（**`1,881 ms` → `9.47 ms`**）。
6. **Step 7c `dialogue.mjs` 11 轮全库重扫爆炸（~61.9 分钟）：** 每个实证模型头都从头重读全部 106 棵文献树与 ~135 个实证模型（约 1,166 次读树 + 1,474 次单模型读取），耗时 62 分钟仅产出 **26 个候选配对**；Step 7a 对 39 个模型头各自发起 5 次 `zt-check`（共 195 次）。
7. **驳斥 Astra 初版中的 8 项过度设计后（`R1–R8`，见第五节）：** 我们砍掉了新建 `handle_aliases` 表+触发器套件、8 维跨版本增量缓存协议、自研列存 CSR/Aho-Corasick Bridge 引擎、8 状态通用重放变基引擎、双表 `applied_ops_v2` 去重存储、游标流式 MCP 协议、Windows 内存准入调度器、JSONL 独立日志守护框架及 Rust `DialogueCorpus` 重写，**在保留 100% 提速与安全不变量的前提下大幅压缩工程复杂度**。

### 预期收益（工程目标，待副本档案基准验证）

| 指标 | 实测基线（10 篇经济学，154k 卡） | **第二阶段精简方案目标（154k 卡）** | **50 万卡规模目标** |
|---|---:|---:|---:|
| 步骤 0–7b 自动总耗时（原 46 任务口径） | **308.7 分钟（5.15 小时）** | **45–75 分钟（提速 4.1×–6.9×）** | ≤120–150 分钟 |
| Step 7c `post-dialogue:start`（11 轮实证调查） | **~61.9 分钟** | **1–3 分钟（提速 20×–60×）** | ≤5–15 分钟 |
| **步骤 0–7c 自动总耗时合计** | **~370.6 分钟（6.18 小时）** | **~46–78 分钟（提速 4.8×–8.0×）** | **≤130–165 分钟** |
| Bridge 阶段合计（规划 + 应用 + 续跑） | **82.3 分钟** | **6–14 分钟** | ≤25 分钟 |
| `events:start` + `findings:start` + `models:brief` | **33.9 分钟** | **1.5–4 分钟** | ≤8 分钟 |
| `verify-skeleton` + `step5b-finish` | **24.3 分钟** | **0.5–2 分钟** | ≤4 分钟 |
| Step 6（`step6-plan` + `step6-finish` + `verify`） | **28.7 分钟** | **4–8 分钟** | ≤15 分钟 |
| 单进程内存峰值（Skeleton / Audit） | **~5.5 GB（OOM 崩溃）** | **≤128 MiB（Skeleton）/ ≤512 MiB（Audit）** | ≤256 MiB / ≤768 MiB |
| `coord::aliases()`（0 别名） / `incoming_many()`（单头） | **~950 ms / 618 ms** | **<0.1 ms / <1 ms** | <0.1 ms / <2 ms |

---

## 二、实测性能基线与耗时归因

### 2.1 实时档案存储结构（`D:\zt\zt.sqlite3` = 1,496.47 MiB，修订号 `347361`）

通过只读 SQLite `dbstat` 与 `length(CAST(col AS BLOB))` 实测（修正了 `LENGTH(text)` 按 Unicode 字符数而非 UTF-8 字节数计量的偏差）：

| 数据表 / 卡片群体 | 行数 | 物理体积（`dbstat`）/ UTF-8 载荷 | 架构说明 |
|---|---:|---:|---|
| `cards`（全部） | **154,450** | **467.57 MiB**（UTF-8 正文 `349.90 MiB`） | 106 文献树 + 3 主题树 + 24 连接树（共 133 棵） |
| —— 文献卡与树根（非 `~`） | **99,713** | ~302.9 MiB UTF-8 正文 | 消化/桥接/链接主语料 |
| —— 连接/原文子树卡（`~`） | **54,730** | `46.98 MiB` UTF-8 正文 | 占总行数 35.4%；存在 23 条入向 + 56 条出向跨界链接 |
| `applied_ops` + 主键索引 | **343,298** | **622.70 MiB**（`result_json` 占 `484.14 MiB`） | 占库 41.6%（`warnings` 102.8M、`moved` 97.8M、`plan` 97.4M、`check` 46.1M） |
| `links` + 主键 + `links_by_target` | **852,761** | **161.78 MiB** | `links` 68.18M + `links_by_target` 58.72M + PK 34.88M |
| `card_identity` | **173,083** | ~28.3 MiB 载荷 | 154,450 存活 + 18,633 退役；被两处热查询全扫描 |
| `card_handles` | **69,935** | ~6.7 MiB 载荷 | 54,730 存活 + 15,205 退役；**实际提升别名为 `0` 条** |
| `coordinates` / `retired_coordinates` | **188,873 / 22,626** | ~27.9 MiB 载荷 | 多坐标编目树 |

### 2.2 自动后台任务耗时排行（10 篇经济学批次）

| 排名 | 自动阶段 / 任务组 | 任务 ID | 实测墙钟耗时 | 占 308.7m 比例 | 已核验核心诱因 |
|---:|---|---|---:|---:|---|
| 1 | `step5c-finish`（~10s）+ `step5d-bridge-start` | `task-4742` | **37m18s** (2,238s) | 12.1% | 10×109 次 `get_tree`（别名扫描）、10×重建相关性、$O(SN)$/$O(UN+\sum H^2)$、3,310 次单卡读取 |
| 2 | `events:start` + `findings:start` + `models:start/brief` | `task-846` | **33m53s** (2,033s) | 11.0% | 824+1,037 = **1,861** 次单卡 `get_card`（660s+618s）+ $O(HN)$ `block_catalogue`（~716s） |
| 3 | `verify-skeleton` + `step5b-finish` | `task-4647` | **24m15s** (1,455s) | 7.9% | 传入过期 `-Audit organize/audit/audit.json` 触发 **20 次** 全档案 154k 审计 |
| 4 | `digest:finish` + `cards start` + `model-map:packet` | `task-769` | **24m03s** (1,443s) | 7.8% | 165 组顺序提交 → **165 个不同修订号** → 165 次全库 `export_titles({})`（1,292s） |
| 5 | `step5a-start`（10 书 `organize` 调查） | `task-4475` | **21m18s** (1,278s) | 6.9% | 10 次全档案 154k `audit::run()`（1,060s）+ 10×44 MB `audit-sources.json` |
| 6 | `step5d-bridge-apply`（10 书，4 书 `partial`） | `task-4891` | **19m09s** (1,149s) | 6.2% | 3 轮逐卡 `get_card`（上下文、写前重读、写后校验）+ 顺序单卡写入 |
| 7 | `step6-finish`（`finalize-final` + `verify` + `tail-lists`） | `task-5134` | **16m49s** (1,009s) | 5.4% | 与 `step6-plan` 同修订号 `347319` 下重复执行 10 次全档案终审（668s） |
| 8 | `step6-plan`（10 书，**0** 修复任务） | `task-5122` | **11m52s** (712s) | 3.8% | 10 次全档案调度审计（673s） |
| 9 | `step4a-finish` + `step4b-start`（`prepare-link` ×10） | `task-3596` | **10m21s** (621s) | 3.4% | 10 份字节完全相同的 `cards-all.md`（10.1 MB）+ 10 次全文献正文抓取与建索引（~405s） |
| 10 | `digest:start`（10 书，165 组） | `task-487` | **9m43s** (583s) | 3.1% | 每组在 `earlier.rs:364` 重建 `Relatedness` + 克隆文献目录（536s） |
| 11 | `findings:finish`（10 书，520 条发现） | `task-1187` | **9m33s** (573s) | 3.1% | 165 组仅跨 10 个修订号，却调用未缓存的 `check.run(zt)`（409s） |
| 12 | `step4a-apply`（10 书，70 任务，470 张修改卡） | `task-3490` | **8m50s** (530s) | 2.9% | 逐卡串行写入与反向链接刷新 + 写后作用域审计 |
| 13 | `step5a-notes-finish`（3 书，**exit=1 OOM**） | `task-4562` | **7m50s** (470s) | 2.5% | 并发 `skeleton` 审计单进程峰值 **~5.5 GB** → Rust OOM `4194304 bytes failed` |
| 14 | `post-triage`（Step 7a，10 书，39 模型头） | `task-5148` | **7m43s** (463s) | 2.5% | `model-survey.mjs` 逐模型读取 + **195 次**独立 `zt-check` 调用（每头 5 次） |
| 15 | 4 本书串行 Bridge 续跑 + `term-link` | `task-4904..5114` | **25m51s** (1,551s) | 8.4% | 仅为 **19 条**失效提案触发 4 轮整书 `bridge-r1` 重规划（额外 1,472 次 `get_card`） |
| 16 | 其余自动命令（Step 0/1/3c/4b/7b 等 26 个任务） | 其余任务 | **40m14s** (2,414s) | 13.0% | `models:close/explain/review-audit`、`step4b-finish`、`post-import:start`（2m41s）等 |
| **Σ₁** | **步骤 0–7b 实测合计（46 个任务）** | — | **308m42s** (18,521s) | **100.0%** | — |
| **+7c** | **Step 7c `post-dialogue:start`（11 轮实证调查）** | `task-5195+` | **~61m51s** | — | Astra 由 `pairs.json` 时间戳重建（15:54:34→16:51:22 UTC）；仅产 **26 个配对**却耗 583 次大上下文 `get_model`（1,062s） |

### 2.3 服务端 `D:\zt\zt.log` 遥测摘要（18 小时窗口）

- `read get_card`（仅记录 `context_cards >= 200`）：`n = 1,342`，累计 **`1,700.2 s`（28.3 分钟）**，中位数 **`1,046 ms`**，P95 `2,451 ms`，最大 `4,248 ms`。
- `read get_model`（仅记录 `>= 200`）：`n = 619`，累计 **`1,173.2 s`（19.6 分钟）**，中位数 **`1,691 ms`**，P95 `2,549 ms`，最大 `9,587 ms`。
- `read get_tree_models`：`n = 200`，累计 **`372.9 s`（6.2 分钟）**，中位数 **`1,596 ms`**，P95 `4,044 ms`，最大 `14,325 ms`。
- 18 小时内记录 **11 次 `daemon abnormal exit` 与重启**（集中于 UTC `06:11:33–06:22:54`，早于 Step 2 首次领取；因缺少退出码与父进程信息，根因尚待埋点确认）以及一处**并发日志撕裂**（`elapsed_ms=21591797686192`）。

---

## 三、六大核心瓶颈源码级解剖

### 3.1 支柱一：`zt` 读取路径中的两处隐蔽全身份表扫描

1. **`coord::aliases(conn)`（[src/coord.rs:1293–1307](file:///E:/zet/src/coord.rs#L1293-L1307)）：**
   - 每次调用均走 `SCAN card_identity USING INDEX card_identity_live_address`（154,450 行）→ `SEARCH card_handles` → `SEARCH cards`，实测 **`815–989 ms`**，返回 **`0` 行**（54,730 条存活句柄全等于当前地址，0 条提升别名）。
   - `Scope::new(conn)`（[src/read.rs:296–305](file:///E:/zet/src/read.rs#L296-L305)）无条件调用此查询，导致每一次 `get_card`、`get_model`、`get_tree_models`、`get_tree`、`hub_read` 与 `Snapshot::read` 均背负约 0.9 秒固定税（仅 `get_cards(view: "text")` 在 `read.rs:1429–1446` 绕过它）。保守估算在步骤 0–7b 即可回收 **25–45 分钟**。
2. **Astra 新发现：`incoming_many()` 中 `MATCHED_LINK_TARGETS` 的连接重排（[src/read.rs:608–626, 1747–1769](file:///E:/zet/src/read.rs#L608-L626)）：**
   - SQLite 将 `target_rows r JOIN card_identity i` 重排为全扫描 `card_identity_live_address`。
   - 仅将 `JOIN` 改为 `CROSS JOIN` 固定驱动表顺序，只读探针实测：单模型头 `autor2003skill/3|b` 从 **`618.14 ms` 降至 `0.33 ms`（1,870 倍）**；890 个地址从 **`683.43 ms` 降至 `16.24 ms`（42 倍）**，结果集合完全一致。

### 3.2 支柱二：全档案 `audit::run()`（5.5 GB OOM）与 Skeleton 20 次重复审计

1. **单书 `audit::run(-CitationKey <book>)` 的内存与 I/O 灾难（[audit.rs:475–549](file:///E:/zet/tools/zt-digest/src/audit.rs#L475-L549)、[audit/measures.rs:271–296](file:///E:/zet/tools/zt-digest/src/audit/measures.rs#L271-L296)）：**
   - 先拉取全库 154,450 张卡完整正文（含 54,730 张 `~` 原文卡），再把 154,442 个 `serde_json::Value` 整份克隆进 `cards`（`audit.rs:517`），直到第 536 行才过滤出单本书，单进程峰值达 ~5.5 GB（导致并发 `skeleton` OOM）。
   - 同时为每本书向磁盘格式化写出 **44.07 MiB** 的全库 `audit-sources.json`（154,450 行），且混入了全局直接来源与单书模型派生来源（**缺陷 P2A-09**）。
2. **Skeleton 不必要的审计耦合（[skeleton.rs:89–167](file:///E:/zet/tools/zt-digest/src/skeleton.rs#L89-L167)、`zt_digest_swarm_core.py:5665, 5947, 5982`）：**
   - Skeleton 实际只需本书的分组锚点前 600 字符、模型头、事件卡、书根/结构卡以及 `skeleton.json` 中实际引用的约 20–60 个链接目标存在性；却绑定在全局精确修订号的 `audit.json` 上，加上协调器三处持续传入修订号 `346742` 的过期 `organize/audit/audit.json`，强行触发 **20 次全档案审计**（`24m15s`）。
   - Step 6 中 `step6-plan`（673s）与 `step6-finish`（668s）在**同一修订号 `347319`**、零修复的情况下又把全部 10 本书重审了一遍。

### 3.3 支柱三：Bridge 规划、应用、TOCTOU 竞态与历史凭证损坏（82.3 分钟）

1. **规划算法与 RPC 放大（[bridge.rs:523–795](file:///E:/zet/tools/zt-digest/src/bridge.rs#L523-L795)）：**
   - 默认 `list_trees` 已排除 Connection 树（每次实际读 109 棵树 / 99,720 条摘要），但 14 轮规划仍累计 1,526 次 `get_tree`、14 次 `Relatedness` 重建、4,782 次单卡 `get_card` 与约 1,016 MiB 的规划/提案落盘；内部存在 $O(SN)$ 重建 `allowed: HashSet`、`hits.contains(&at)`（$O(\sum H_t^2)$）及 `counts.iter_mut().find(...)` 等线性查找缺陷。
2. **跨书 `partial` 级联：** 4 本续跑书中全部 **19 条失效提案（涉及 11 张目标卡）** 的冻结指纹均严格等于先前已验证跨书 Bridge 写入前的指纹；仅 19 条冲突却令 4 本书整书重跑（耗 25m51s）。
3. **两项 P0 级缺陷：**
   - **P2A-01（TOCTOU 静默覆盖）：** [bridge/apply.rs:420–482](file:///E:/zet/tools/zt-digest/src/bridge/apply.rs#L420-L482) 基于旧上下文拼出 `intended_body`，却在 471 行重新读取最新原文作为编辑的 `base`，直接绕过乐观并发保护。
   - **P2A-02（历史凭证哈希损坏）：** 协调器将旧目录改名为 `bridge-r1` 并复写 `bridge/proposals.json`，导致 4 本书全部历史 `publication-completion-bridge-book-2.json` 校验失配，且 219 条先前已验证且仍存于 SQLite `links` 中的跨书对（全库实存 658 对 vs 当前日志 439 对）脱离了当前报告统计。

### 3.4 支柱四：Step 2 / 3 / 4 自动阶段瓶颈（96.4 分钟）

1. **`digest:start`（9m43s）：** `ledger.rs:10158` 命中缓存仍克隆目录，`earlier.rs:364–379` 对 165 个组逐组重建 `Relatedness`。
2. **`digest:finish`（24m03s，其中消化完成占 1,292s）：** 165 次顺序提交生成 165 个修订号，连续击穿 `ArchiveCheckCache`（`zt-check/src/check.rs:1117–1194`）并执行 165 次全库 `export_titles({})`；**关键发现：** [policy.rs:308–320](file:///E:/zet/tools/zt-check/src/policy.rs#L308-L320) 与 [core.rs:2329–2338, 2589–2601](file:///E:/zet/tools/zt-check/src/core.rs#L2329-L2338) **本来就对文献笔记禁用了 I6**！
3. **`events:start` + `findings:start` + `models:brief`（33m53s）：** [event/layer.rs:484–488](file:///E:/zet/tools/zt-digest/src/event/layer.rs#L484-L488) 的 `get_cards()` 实际发出 **1,861 次单卡 `get_card`** 只为取 `type` 与 `title`；[model/context.rs:902–931](file:///E:/zet/tools/zt-digest/src/model/context.rs#L902-L931) 的 `block_catalogue()` 在 1,786 个模型头与 154,450 行之间做 $O(HN)$ 嵌套过滤（每书耗时 64–77 秒）。
4. **`findings:finish`（9m33s）：** [ledger.rs:15648–15812](file:///E:/zet/tools/zt-digest/src/ledger.rs#L15648-L15812) 在仅跨 10 个修订号的 165 组上调用未缓存的 `check.run(zt)`。
5. **`step4a` + `step4b-start`（19m11s）：** `step4a` 串行逐卡写事务与反向链接；`step4b-start` 重复生成 10 份 SHA-256 完全一致的 `cards-all.md` 并 10 次全文献建索引（~405s）。

### 3.5 支柱五：Term SQL 缺陷、`applied_ops` 存储、Connection 树与守护进程

1. **两处 Term SQL 缺陷（[src/term.rs:451–459, 712–732](file:///E:/zet/src/term.rs#L451-L459)）：** 拆分 `COALESCE` 索引列（`455.67 ms → 3.92 ms`）；将本书范围过滤下推到 SQL（`1,881 ms / 528,102 行 → 9.47 ms / 3,897 行`）。另为空 Agent 注册表查询（~600 ms）补充部分索引。
2. **`applied_ops`（`dbstat` 实测 622.70 MiB，占库 41.6%）：** 确认其对 308.7 分钟自动耗时**零实测影响**；重放校验（`batch.rs:2762–2765`）明确断言返回结果含 `warnings` 等价，不可随意按时间删除或删减字段，故压缩整理**延后**至低优先级离线维护。
3. **守护进程异常退出（11 次）与日志撕裂：** 11 次退出均发生在 UTC `06:11:33–06:22:54`（早于 Step 2），Windows 系统崩溃/OOM 日志无对应记录，需在现有日志点补充 `parent_pid` 与 `ZT_MCP_OWNED_JOB` 诊断；`src/archive.rs:33–44` 需改为单缓冲加锁写入。

### 3.6 支柱六：Step 7 后处理脚本（`post-triage` 7m43s、`post-import` ~5m、`post-dialogue` ~61m51s）

- **Step 7a：** 调用 `model-survey.mjs` 逐模型读取后，对 39 个模型头各启动 5 次独立 `zt-check`（共 195 次）。
- **Step 7b：** `imports.mjs` 将 `check` 与 `plan` 分开运行，且第 309 行编辑缺少 `base`（**P2A-03**）。
- **Step 7c：** `dialogue.mjs:279–345` 为 11 个实证模型头逐头重读全部 106 棵文献树与 ~135 个实证模型（耗 **61m51s** 仅产 26 对），且写路径存在缺 `base`、`failedAt` 提取对象属性与字符串错误失配、以及未校验即落盘正判定等缺陷（**P2A-03, P2A-12, P2A-13**）。

---

## 四、已核验缺陷与逻辑不一致总表（P0 / P1 / P2）

| 编号 | 级别 | 代码位置 | 核验结论与证据 | 精简修复（见第六节） |
|---|---|---|---|---|
| **P2A-01** | **P0** | [bridge/apply.rs:420–482](file:///E:/zet/tools/zt-digest/src/bridge/apply.rs#L420-L482) | **TOCTOU 覆盖写入竞态：** 用旧上下文构造 `intended_body`，写前却重读最新原文作为 `base`。 | 将 `intended_body` 与 `base`/`base_fingerprint` 绑定于同一次读取并走带标识 `apply_batch`。 |
| **P2A-02** | **P0** | `zt_digest_swarm_core.py:6065–6078` | **4 本书历史凭证 SHA-256 失配：** 改名 `bridge/`→`bridge-r1/` 破坏旧发布凭证路径。 | 落盘不可变路径 `bridge/reports/<report_id>/proposals.json` + `current.json` 指针。 |
| **P2A-03** | **P0** | [skeleton.rs:602](file:///E:/zet/tools/zt-digest/src/skeleton.rs#L602), `imports.mjs:309`, `dialogue.mjs:386` | **无保护读改写：** 书根与 Node 编辑均未传原文 `base`。 | 所有编辑强制携带读到的 `base`（或 `base_fingerprint`），冲突即拒绝。 |
| **P2A-04** | **P0** | [audit.rs:475–549](file:///E:/zet/tools/zt-digest/src/audit.rs#L475-L549) | **5.5 GB 内存 OOM 崩溃（`task-4562`）：** 单书审计拉取并克隆全库 154k 完整正文。 | Skeleton 独立（`P2-D3`）+ 单书作用域审计（`P2-D4`）。 |
| **P2A-05** | **P1** | `bridge.rs:854`, `finalize.rs:1423` | **选中数与已验证写入数混淆**（442 vs 439 vs 658 实存）。 | 分别记录 `selected`、`verified_new`、`verified_prior`、`already_linked`、`unresolved`。 |
| **P2A-06** | **P1** | `bridge` 续跑流程 | **整书续跑丢失首轮 219 条已验证记录的汇总统计**（链接仍存于 SQLite）。 | 跨不可变报告代际结转已验证记录（`P2-D6`）。 |
| **P2A-07** | **P1** | `bridge.rs:523–760`, `apply.rs:104–150` | **缺少批次级修订号栅栏：** 多批读取未校验同一 `(archive_id, archive_revision)`。 | 对所有批读强制校验一致修订号，漂移则重试。 |
| **P2A-08** | **P1** | [bridge/apply.rs:126–149](file:///E:/zet/tools/zt-digest/src/bridge/apply.rs#L126-L149) | **RPC 失败被误判为端点缺失：** 降级循环吞掉读取错误。 | 显式上抛传输/RPC 错误，绝不转为 `missing`。 |
| **P2A-09** | **P1** | [audit/measures.rs:131–160, 271–296](file:///E:/zet/tools/zt-digest/src/audit/measures.rs#L271-L296) | **全局与局部来源证据混拼：** 输出 154,450 行全库列表但模型派生来源仅来自单书。 | 单书审计仅输出单书范围 `audit-sources.json` 并标注 `scope`。 |
| **P2A-10** | **P1** | [audit.rs:731–736, 1044](file:///E:/zet/tools/zt-digest/src/audit.rs#L731-L736) | **副文件先于最终一致性检查落盘。** | 一致性校验通过后临时文件原子重命名落盘。 |
| **P2A-11** | **P1** | [src/tree_lock.rs:1326](file:///E:/zet/src/tree_lock.rs#L1326) | **读侧 Lock 查询报错可能折叠为空锁事实**（写侧仍由 DB 触发器兜底）。 | 显式向上返回 `Result`，禁止吞错。 |
| **P2A-12** | **P1** | [dialogue.mjs:405–442](file:///E:/zet/skills/zt-evidence-dialogue/scripts/dialogue.mjs#L405-L442) | **正判定早于写后校验落盘**，且 `withCorrespondence` 跳过条件宽于检查器。 | 写后重读并核验 `**对应**` 节后再落盘正判定。 |
| **P2A-13** | **P1** | [zt.mjs:32–40](file:///E:/zet/skills/zt-evidence-dialogue/scripts/zt.mjs#L32-L40), `dialogue.mjs:386` | **`failedAt` 错误提取失效：** `writes()` 返回字符串数组而调用方取对象字段。 | 返回结构化 `{at, ok, error}` 并断言 1:1 响应基数。 |
| **P2A-14** | **P1** | [src/main.rs:1483, 1637](file:///E:/zet/src/main.rs#L1483) | **11 次守护进程异常退出缺少取证字段。** | 在现有日志/panic 钩子增加 `parent_pid`、`ZT_MCP_OWNED_JOB` 及退出码。 |
| **P2A-15** | **P1** | [src/archive.rs:33–44](file:///E:/zet/src/archive.rs#L33-L44) | **并发日志撕裂**（`elapsed_ms=21591797686192`）。 | 单行预格式化缓冲 + 轻量文件锁保护的 `write_all()`。 |
| **P2A-16** | **P1** | `src/mcp.rs:400–409, 483–490` | **50 万卡时全局 `export_titles` 逼近 256 MiB 上限风险。** | 由 `P2-D4`/`P2-D8` 消除日常全局拉取；保留上限并做 50 万卡实测。 |
| **P2A-17** | **P2** | `zt_digest_swarm_core.py:5665, 5947, 5982` | **三处持续指定过期组织审计。** | 全部删除（`P2-D3`）。 |
| **P2A-18** | **P2** | [layer-steps.ps1:48](file:///E:/zet/scripts/book-digest/layer-steps.ps1#L48) | **死配置 `$Page = 8` 从未引用。** | 删除。 |
| **P2A-19** | **P2** | [event/layer.rs:484–488](file:///E:/zet/tools/zt-digest/src/event/layer.rs#L484-L488) | **`get_cards()` 名实不符，逐张发 1,861 次 `get_card`。** | 改用批量 `get_tree` / `get_cards(view: "text")`（`P2-D5`）。 |
| **P2A-20** | **P2** | `src/coord.rs:1293`, `src/read.rs:608` | **两处全身份表扫描**（~950 ms + ~618 ms）。 | 部分索引 `live_handle_aliases` + `CROSS JOIN`（`P2-D1`）。 |
| **P2A-21** | **P2** | [src/term.rs:451–459, 712–732](file:///E:/zet/src/term.rs#L451-L459) | **两处全库扫描 Term SQL**（455 ms + 1,881 ms）。 | 拆分索引列 + SQL 源树范围下推（`P2-D2`）。 |
| **P2A-22** | **P2** | [bridge.rs:660–665](file:///E:/zet/tools/zt-digest/src/bridge.rs#L660-L665) | **显式 `-Books` 白名单漏洞：** 无归属卡（`book == None`）会绕过白名单。 | `!self.books.is_empty()` 时强制要求 `target_book` 命中白名单。 |

---

## 五、对 GPT-6.3-Astra 初版方案过度设计的逐条驳斥与收敛（`R1–R8`）

GPT-6.3-Astra 的首轮取证极其扎实，但在架构设计上明显存在**为尚未实证的未来规模提前堆砌重型基础设施**的倾向。我们发起第二轮针对性对抗审查（`R1–R8`），**Astra 全部接受砍重方案，同时精准反指出了我们 4 处精简捷径中的真实正确性边界**。最终收敛如下：

| 编号 | Astra 首轮重设计 | 问题归类 | 驳斥依据（及 Astra 合理保留的正确性约束） | **最终采纳的精简方案（第六节）** |
|---|---|---|---|---|
| **R1** | 新建 `handle_aliases`（`WITHOUT ROWID`）表 + 3 外键 + 独立触发器套件 + 周期性批量对账框架 | **过度设计** | `card_handles` 已 1:1 绑定且不可变（`coord.rs:306,425`），`card_identity` 本身已有地址/退役触发器（`399–415`），再建独立表与对账框架纯属重复维护。 | **在 `card_identity` 增加 1 列部分索引**：`is_handle_aliased INTEGER NOT NULL DEFAULT 0` + `WHERE status='live' AND is_handle_aliased=1`，随既有地址维护同事务更新，`coord::check()` 做核验（`P2-D1`）。 |
| **R2** | 3 模式 Audit 框架 + 9 字段 8 轨 `dependency_manifest` 跨版本增量推进引擎 + `SkeletonInputs` 缓存信封 | **过度定义 + 过度设计** | `finalize.rs:409–428` 完全不需要跨修订号增量推进。Skeleton 独立后 <0.5s、单书审计降至 ~3–5s，8 轨依赖引擎只会引入缓存一致性隐患。 | **Skeleton 彻底脱离 Audit** + **单书作用域 `audit`**（严格保持 `audit.rs:155–201` 语义）+ 简洁精确的 `(archive_id, archive_revision)` 栅栏（`P2-D3`、`P2-D4`）。 |
| **R3** | 自研列存 `BridgeCorpus`（稠密 ID、CSR/CSC 图、资格位图、时间戳计数器）+ Aho-Corasick 自动机 | **过度设计** | D7（`card/relatedness.rs:268–287, 395–410`）**已经实现了**压缩稀疏向量、倒排与可复用查询暂存区！普通 `HashSet`/`HashMap` + 预折叠文本已消除全部二次复杂度。*(Astra 合理提醒：TF-IDF 需保留全摘要语料统计以保持排序一致，且 `-Books` 是目标过滤器需另设多源书参数。)* | **每批次复用 1 份 D7 `CompactRelatedness`** + 预计算资格/邻接 `HashSet`/`HashMap` + 预折叠文本 + 批读端点（`P2-D6`）。仅当 50 万卡实测词扫描 >1s 时再考虑自动机。 |
| **R4** | 8 状态累计 Bridge 日志 + 通用增量操作重放变基引擎 | **过度设计** *(含 Astra 重要正确性纠偏)* | **Astra 正确驳斥了我们的捷径方案 A**（`without_bridge_lines` 会删掉全部 `跨书关联：` 段落，从而掩盖目标卡上已有桥接被删除或篡改的语义变化！）；但为 19 条失效提案建设 8 状态通用变基引擎同样过度。 | **不可变报告路径** + **P0 TOCTOU `base` 绑定** + **方案 B：仅失效提案局部续跑**（仅重规划/重评 ~19 条失效提案，并跨代际结转已验证结果；`P2-D6`）。 |
| **R5** | 6 结构跨修订号增量 `TitleContext` 差量引擎 | **过度设计** *(催生本轮最大简化！)* | **Astra 准确指出**通用 I6 不能直接剔除 `~` 卡、盲目 `rev+1` 追加在修改锚点时会脏读——**并据此发现更优的底层事实：文献笔记本来就禁用了 I6**（`policy.rs:308–320`、`core.rs:2329–2338, 2589–2601`）！ | **纯文献检查快速路径（`P2-D8`）：** 当被检卡片全部不触发 I6（覆盖全部 165 个 `digest:finish` 组！）时，**直接跳过 `export_titles({})` 与 `TitleContext` 构建**，零差量引擎复杂度！ |
| **R6** | `applied_ops_v2` + `receipt_payloads` 内容寻址去重存储 + 编解码器 + 校验和 + 渐进迁移 | **过度设计** | 确认带来 **0 分钟**自动耗时收益。*(Astra 合理指出 `batch.rs:2762–2765` 断言重放结果含 `warnings` 等价，不能静默删字段。)* | **彻底移出第二阶段。** 保持现有 `applied_ops` 契约不动，后续如有磁盘压力再作为独立离线维护任务处理。 |
| **R7** | 通用游标分页流式 MCP 协议 + Windows 提交内存准入调度器 + 7 字段 JSONL 独立日志线程 + 守护进程监护器 | **过度设计与过度定义** | 已有自适应分块读（`zt-check/src/mcp.rs:729–895`）+ 停止全库正文拉取即可把峰值从 5.5 GB 压至 <512 MiB。*(Astra 合理提醒 Windows `WriteFile` 不保证多扇区 `write_all` 原子性，且 `main.rs:1637` 已有 panic 钩子。)* | **四项框架全部砍掉。** `zt.log` 改为单行缓冲 + 轻量文件锁 `write_all`；在既有 `main.rs:1483,1637` 补充 `parent_pid` 与 `ZT_MCP_OWNED_JOB`（`P2-D10`）。 |
| **R8** | 新建 Rust `DialogueCorpus` 倒排子系统 | **过度设计** | 全库仅 ~135 个实证模型、~2,297 条 Finding（50 万卡也仅 ~450 / ~7,500），62 分钟纯粹源于 11 次重复全库 `get_tree` + 单发 `get_model`。 | **`dialogue.mjs` 多头批处理模式（`P2-D9`）：** 一次调用接收多头/整书，共享一次 `list_trees` + `get_tree_models` + 去重 `get_cards` 进普通 JS `Map`，同步修复 3 项写路径缺陷。 |

---

## 六、最终精简实施方案（`P2-D1` 至 `P2-D10`）

所有改动完全留在既有三套 Rust 二进制（`zt`、`zt-check`、`zt-digest`）、Python 协调器及 Step 7 Node 脚本内。**不新增守护进程、不换 IPC 传输、不削弱任何质量门禁与 Tree Lock 约束。**

### `P2-D1`（P0/P1）— `live_handle_aliases` 部分索引与 `MATCHED_LINK_TARGETS` `CROSS JOIN`
- **涉及文件：** [src/coord.rs](file:///E:/zet/src/coord.rs)（`399–428, 1293–1307`）、[src/read.rs](file:///E:/zet/src/read.rs)（`608–626, 1747–1769`）
- **改动要点：**
  1. 在 `card_identity` 增加 `is_handle_aliased INTEGER NOT NULL DEFAULT 0`，迁移回填一次并建立部分索引 `live_handle_aliases ON card_identity(card_id, last_address) WHERE status = 'live' AND is_handle_aliased = 1`。
  2. 随既有地址变更/句柄签发/退役在同一事务内维护该标记，并扩展 `coord::check()` 用原连接查询做一致性核对。
  3. 改写 `coord::aliases(conn)` 走 `live_handle_aliases`（$O(N) \to O(|\text{aliases}|)$，`950 ms → <0.1 ms`）。
  4. 将 `MATCHED_LINK_TARGETS` 中 `target_rows r JOIN card_identity i` 改为 `CROSS JOIN`（`618 ms → 0.33 ms`）。

### `P2-D2`（P1）— 两处 Term SQL 与注册表部分索引
- **涉及文件：** [src/term.rs](file:///E:/zet/src/term.rs)（`451–459, 712–732`）、`src/archive.rs`
- **改动要点：** 拆开 `OR COALESCE(location, citation_key) = ?3` 为独立索引列（`455.67 ms → 3.92 ms`）；将本地术语链接检查的源树前缀范围下推到 SQL（`1,881 ms → 9.47 ms`，保留 `681–711` 全局入向分析不动）；为 `cards(workspace, hub_level) WHERE card_type = 'hub'` 建立部分索引消除 ~600 ms 全表扫描。

### `P2-D3`（P0）— Skeleton 独立化（彻底解除 Audit 耦合）与协调器清理
- **涉及文件：** [tools/zt-digest/src/skeleton.rs](file:///E:/zet/tools/zt-digest/src/skeleton.rs)（`89–167, 543–604`）、`zt_digest_swarm_core.py`（`5665, 5947, 5982`）
- **改动要点：** 删除 `skeleton.rs` 对 `common::run_audit()` 的调用，改为同修订号栅栏下直接 `get_tree(key)` + 锚点 `get_cards` + 校验 `skeleton.json` 实际引用的约 20–60 个链接目标；修复 `skeleton.rs:602` 书根编辑缺失 `base`（**P2A-03**）；删除协调器三处过期 `-Audit` 传参。彻底消除 5.5 GB OOM，耗时从 **24m15s 降至 ~0.5–2 分钟**。

### `P2-D4`（P0）— 单书作用域 `audit::run(-CitationKey)` 与 Step 6 同版本复用
- **涉及文件：** [tools/zt-digest/src/audit.rs](file:///E:/zet/tools/zt-digest/src/audit.rs)（`450–585`）、[audit/measures.rs](file:///E:/zet/tools/zt-digest/src/audit/measures.rs)（`271–296`）、[finalize.rs](file:///E:/zet/tools/zt-digest/src/finalize.rs)（`1656–1693`）、[src/read.rs](file:///E:/zet/src/read.rs)
- **改动要点：** 单书模式停止拉取全库 154,450 张正文与 `graph_cards.clone()`，仅拉取本书（及引用的外部模型/枢纽）正文；通过轻量树关联边查询（`book_audit_edges(tree)`）在服务端精确复现 `audit.rs:155–201` 语义；单书模式下 `audit-sources.json` 仅输出单书范围（修复 **P2A-09**，44 MiB → <1 MiB）且在一致性校验后原子落盘（**P2A-10**）；`finalize.rs` 在 `(archive_id, archive_revision, scope, policy_hash, limits, coverage_inputs)` 完全一致时复用 `step6-plan` 不可变审计。峰值内存降至 **≤512 MiB**。

### `P2-D5`（P1）— 实证层批量元数据、`block_catalogue` $O(N)$ 化与 `findings:finish` 缓存复用
- **涉及文件：** [tools/zt-digest/src/event/layer.rs](file:///E:/zet/tools/zt-digest/src/event/layer.rs)（`484–488, 601–665, 866–909`）、[tools/zt-digest/src/model/context.rs](file:///E:/zet/tools/zt-digest/src/model/context.rs)（`902–931`）、[tools/zt-digest/src/ledger.rs](file:///E:/zet/tools/zt-digest/src/ledger.rs)（`15648–15812`）
- **改动要点：** 将 `event/layer.rs:484` 的 1,861 次单卡 `get_card` 改为单次 `get_tree(key)` / 批量 `get_cards`；将 `block_catalogue()` 改为单遍 `HashMap` 分组（$O(HN) \to O(N)$，保持轮转顺序与 40 行上限一致）；`findings:finish` 改为 `check.run_with_cache(zt, &mut cache)`。预计将 `task-846` + `task-1187` 从 **43.4 分钟压缩至 ~3–6 分钟**。

### `P2-D6`（P0/P1）— 批次共享 D7 Bridge 规划、仅失效局部续跑、不可变报告与 TOCTOU 修复
- **涉及文件：** [tools/zt-digest/src/bridge.rs](file:///E:/zet/tools/zt-digest/src/bridge.rs)（`523–795, 854`）、[tools/zt-digest/src/bridge/apply.rs](file:///E:/zet/tools/zt-digest/src/bridge/apply.rs)（`104–287, 420–486`）、`zt_digest_swarm_core.py:6050–6205`
- **改动要点：** 修复 **P2A-01**（`intended_body` 与 `base`/`base_fingerprint` 绑定同一次读取，删除 471 行危险重读）；修复 **P2A-02/05/06**（不可变 `bridge/reports/<report_id>/proposals.json` + `current.json`，禁止改名旧目录，分列各类计数并结转已验证对）；采用 **R4 方案 B**（保持严格目标指纹，发生 `partial` 时仅对失效的 ~19 条提案做局部续跑）；新增 `-SourceBooks` 参数，全批共享 1 份 D7 `CompactRelatedness`（保留全摘要 IDF 统计）+ 预计算 `HashSet`/`HashMap` + 批读端点，同时修复 **P2A-08** 与 **P2A-22**。预计将 Bridge 合计从 **82.3 分钟降至 ~6–14 分钟**。

### `P2-D7`（P1）— 缓存 `earlier.rs` 索引与批次共享 `prepare-link`
- **涉及文件：** [tools/zt-digest/src/earlier.rs](file:///E:/zet/tools/zt-digest/src/earlier.rs)（`364–379`）、[tools/zt-digest/src/ledger.rs](file:///E:/zet/tools/zt-digest/src/ledger.rs)（`10158–10187`）、[tools/zt-digest/src/prepare.rs](file:///E:/zet/tools/zt-digest/src/prepare.rs)（`1243–1386`）、`zt_digest_swarm_core.py:5441–5455`
- **改动要点：** 按 `(archive_id, archive_revision, exclusion_set_hash)` 缓存已构建的 `CompactRelatedness` 并传引用避免克隆目录；`step4b-start` 在批次栅栏只构建一次 `cards-all.md` 与相关性语料供全部 10 本书共享，将 `digest:start` + `step4b-start` 从 **~17 分钟降至 ~2–3 分钟**。

### `P2-D8`（P1）— 纯文献 I6 快速路径（驳斥 R5）与 `step4a` 批量写
- **涉及文件：** [tools/zt-check/src/check.rs](file:///E:/zet/tools/zt-check/src/check.rs)（`1117–1194`）、[tools/zt-digest/src/card.rs](file:///E:/zet/tools/zt-digest/src/card.rs)（`2197–2317`）
- **改动要点：** 在 `check.rs:1144` 调用 `export_titles({})` 之前判定被检卡片是否全属 I6 不适用范围（如全部为文献笔记）；若是则直接跳过全库标题导出与 `TitleContext` 构建，仅以局部查询获取归属与锚点数；`card.rs` 改用带 `base_fingerprint` 的 `apply_batch` 合并反向链接刷新。预计将 `digest:finish` + `step4a-apply` 从 **~33 分钟压缩至 ~5–8 分钟**。

### `P2-D9`（P0/P1）— Step 7 合并检查与 `dialogue.mjs` 多头批处理调查
- **涉及文件：** [skills/zt-evidence-dialogue/scripts/dialogue.mjs](file:///E:/zet/skills/zt-evidence-dialogue/scripts/dialogue.mjs)（`279–442`）、[zt.mjs](file:///E:/zet/skills/zt-evidence-dialogue/scripts/zt.mjs)（`32–55`）、[imports.mjs](file:///E:/zet/skills/zt-model-import/scripts/imports.mjs)（`274–314`）、`tools/zt-check/src/post_digest/`、`zt_econ_swarm_commands.py`
- **改动要点：** `dialogue.mjs survey` 支持多头/整书批量调用，共享一次文献树枚举、`get_tree_models`、去重 `get_cards`（分块由 25 提至 200）与普通 JS `Map`，保留逐头 `survey_id` 与确定性排序；修复 `imports.mjs`/`dialogue.mjs` 缺 `base`、`failedAt` 与写前落盘正判定缺陷；为 `zt-check` 增加单次多检查模式将 Step 7a 从 195 次降至 10 次并合并 `imports.mjs` `check+plan`。预计将 Step 7 从 **~75 分钟降至 ~2–5 分钟**。

### `P2-D10`（P2）— 安全日志写入、守护进程诊断与 Lock 报错透传
- **涉及文件：** [src/archive.rs](file:///E:/zet/src/archive.rs)（`33–44`）、[src/main.rs](file:///E:/zet/src/main.rs)（`1063–1072, 1477–1494, 1637–1654`）、[src/tree_lock.rs](file:///E:/zet/src/tree_lock.rs)（`1326`）
- **改动要点：** `zt.log` 改为单行缓冲 + 轻量跨进程文件锁 `write_all()`；既有退出/panic 日志增加 `parent_pid`、`ZT_MCP_OWNED_JOB` 与退出码；`tree_lock.rs:1326` 透传查询错误（**P2A-11**）。

---

## 七、分阶段实施路线、50 万卡扩展性与核心验收测试

### 7.1 三批发布顺序（按投入产出比排序）

| 批次 | 包含设计 | 工作量 | 10 书（154k 卡）预计回收 |
|---|---|---:|---:|
| **Release A（P0 安全 + SQL 速胜）** | `P2-D1`、`P2-D2`、`P2-D3`、`P2-D6` P0 修复、`P2-D9` P0 写路径修复、`P2-D10` | **小–中** | **~85–130 分钟** + 修复全部 4 项 P0 + 根除 5.5 GB OOM |
| **Release B（作用域审计 + I6 旁路 + Step 2–4）** | `P2-D4`、`P2-D5`、`P2-D7`、`P2-D8` | **中** | **~110–150 分钟** |
| **Release C（多书 Bridge + Step 7 批处理）** | `P2-D6` 共享规划与局部续跑、`P2-D9` 多头 Dialogue 与 Step 7a/7b 合并 | **中** | **~95–120 分钟**（含 Step 7c ~58 分钟） |
| **延后维护项** | `applied_ops` 离线无损压缩（仅磁盘空间，0 分钟提速）；Aho-Corasick / 流式游标 / 准入调度仅在 50 万卡实测确有瓶颈时引入 | — | 仅磁盘优化 |

*（注：各批次估算因 `P2-D1` 同时加速后续读取而存在重叠；去重合并后总耗时预计从 ~370.6 分钟降至 **~46–78 分钟**。）*

### 7.2 50 万卡规模扩展性（约为当前 3.24 倍）

- **不实施第二阶段：** 全库线性扫描放大 ~3.24 倍（308.7 分钟 → ~1,000 分钟），而二次复杂度路径（`block_catalogue`、Bridge 词命中去重）与全库 DOM 内存将放大 **~10.5 倍**，触发 16+ GB OOM 与 256 MiB MCP 回复上限失败。
- **实施第二阶段后：** `coord::aliases` 维持 $O(|\text{aliases}|)$（<0.1 ms），`incoming_many` 维持 $O(|\text{targets}|\log N)$，`skeleton`/`audit` 仅随单书规模增长，`digest:finish` 跳过全库标题导出，Bridge 与 Dialogue 跨整批摊销语料成本——50 万卡下 10 本书自动阶段可控在 **≤130–165 分钟**，单审计进程内存 **≤768 MiB**。

### 7.3 聚焦验收测试（基于副本档案）

1. **SQL 与读等价测试：** 校验 `EXPLAIN QUERY PLAN` 命中 `live_handle_aliases` 与 `target_rows` 驱动的 `CROSS JOIN`；在 0 别名、稀疏别名、多提升别名及提升/移动/删除/回滚事务下，对比新旧 `coord::aliases()`、`incoming_many()` 与两处 `term.rs` 查询结果完全一致。
2. **Audit 与 Skeleton 等价及内存测试：** 逐项比对 `skeleton` 输出与单书 `audit.json`（`bridge_counts`、入度、孤立卡、告警），验证峰值内存 ≤128 MiB（Skeleton）/ ≤512 MiB（Audit）。
3. **Bridge 正确性与恢复测试：** 验证共享 D7 排序完全等价；模拟规划与写入间并发改卡，断言 P0 TOCTOU 被拒绝；模拟跨书 `partial` 续跑，验证历史报告 SHA-256 保持有效、仅失效提案重跑、累计已验证数与 SQLite `links` 一致。
4. **纯文献快速路径与实证规划测试：** 验证 `digest:finish` 与 `findings:finish` 诊断输出完全不变；验证 `block_catalogue` 轮转结果逐字节一致。
5. **Step 7 等价与写保护测试：** 验证多头 `dialogue.mjs survey` 产出与逐头运行完全一致的 `survey_id` 与配对列表；模拟并发修改验证 `imports.mjs` 与 `dialogue.mjs` 在旧 `base` 上严格拒绝，且绝不落盘未校验的正判定。
