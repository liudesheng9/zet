# 提案与详细设计：基于共享核心引擎将 `zt-history-digest` 迁移至 `/zt-history-digest-swarm`

Owner: Xingtong Chen

| 字段 | 内容 |
|---|---|
| **状态** | 提案与详细设计（已由 **Astra** `gpt-6.3-astra` 高推理强度、标准通道对抗审查，会话 `01a2731a-fdad-70e3-82b1-25b9b05b3ea1`；逐项源码核验并裁定 `A1`–`A13` 与 `R1`–`R5`；待所有者审批——未修改任何生产代码、已安装技能、任务地图或 `D:\zt` 归档） |
| **日期** | 2026-12-13 |
| **代码与引擎基线** | `E:\zet` 提交 `18549341`（`zt 0.80.0`、`zt-digest 0.68.0`、`zt-check 0.25.2`、`zt-digest-base 5.13.1`、`zt-econ-digest 6.13.1`、`zt-math-digest 5.15.1`、`zt-history-digest 1.2.1`）；共享蜂群核心 `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py`（`7,242` 行） |
| **目标技能与入口** | `C:\Users\chenx\.gemini\config\skills\zt-history-digest-swarm\`（`SKILL.md`、`scripts/zt_history_swarm.py`、`scripts/test_zt_history_swarm.py`、`references/{job-map,worker-briefs,quality-and-recovery}.md`） |
| **目标执行模型** | 所有并行认知工作体统一采用 `gemini-4-hydrogen-high`（**Gemini 4 Hydrogen, High**）；**`0` 次 Neon 调用**（无 `model-map`）；确定性协调步骤 **`0 LLM`** |
| **实测数据基线** | `D:\zt-digest\` 下 11 部真实 `group_by="chapter"` 历史著作运行产物（`machiavelli1883discourses`、`malleson2019fayum`、`sylla2018hamilton`、`rowlandson1996landowners`、`bowman2007oxyrhynchus`、`hickey2012wine`、`borrut2016christians`、`kennedy2001armies`、`kennedy2025land`、`sijpesteijn2013shaping`、`ugolini2017evolution`）及 4 部早期按节分组历史运行 |
| **英文版本** | [`docs/history-digest-swarm-proposal.md`](history-digest-swarm-proposal.md)（共享决策编号 `H1`–`H7`、Astra 审查编号 `F01`–`F15`、采纳编号 `A1`–`A13`、驳回编号 `R1`–`R5` 及章节编号 `§0`–`§7`） |
| **关联文档** | [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md)、[`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md)、[`docs/agents/digest-job-map.md`](agents/digest-job-map.md)、[`docs/agents/workflow-principles.md`](agents/workflow-principles.md)、[`docs/math-digest-swarm-proposal.md`](math-digest-swarm-proposal.md)、[`docs/digest-swarm-2d-optimization-proposal.md`](digest-swarm-2d-optimization-proposal.md)、[`docs/digest-group-boundary-proposal.md`](digest-group-boundary-proposal.md)、[`docs/swarm-term-discovery-proposal.md`](swarm-term-discovery-proposal.md)、[`docs/remove-link-check-proposal.md`](remove-link-check-proposal.md) |

---

## 0. 执行摘要

**核心论点：** 将第三个也是最后一个仍在 Claude Code 中运行的历史文献精读工作流 `zt-history-digest`（`v1.2.1`，现为 Haiku 管理员 + Opus 整理者 + DeepSeek 子代理架构）迁移为 Antigravity 蜂群技能 **`/zt-history-digest-swarm`**，直接复用与 `/zt-econ-digest-swarm` 和 `/zt-math-digest-swarm` **完全相同的共享 Python 协调引擎**（`_shared/zt_digest_swarm_core.py`）。由于 `zt-history-digest` 本质上是 ZT 精读基础管线加上历史卡补充说明（`dsh-history-cards.zh.md`）和 `-GroupBy chapter`，且**完全不包含**模型、事件、实证发现或数学层，因此本次迁移可以实现 **100% 零 Rust 改动、零 PowerShell 改动**：只需在 `_shared/zt_digest_swarm_core.py` 中新增静态 `HISTORY_PROFILE`、修复 `13` 处经源码核验的 Python/契约缺口（`A1`–`A13`，其中多处同时惠及经济与数学蜂群），并提供约 35 行的极简薄入口 `zt_history_swarm.py`（`extra_registrars=()`）。

基于对 `zt-history-digest.blueprint.json`、`dsh-history-cards.zh.md`、`tools/zt-digest/src/{prepare,ledger,coverage,term_cards,card,figures,bridge,skeleton,finalize,report,term_link}.rs`、`scripts/book-digest/{layer,cited,term,book}-steps.ps1`、`_shared/zt_digest_swarm_core.py` 以及 11 部真实 `group_by="chapter"` 历史著作的审计，以下四项核验结论决定了本设计：

1. **零变体专属阶段，100% 复用共享核心：** `zt-history-digest` 的全部活动阶段（`0a` 预检与备份、`0b` 插图解释、`0c` 准备、`1a-1` 术语探索、`1a-2` 引文表读取、`1b` 术语归并、`2a` 精读笔记、`2b` 离线组卡检查、`4a` 全书卡片循环、`4b` 链接/引文卡/术语卡、`5a` 整理、`5b` 骨架、`5c` 插图挂接、`5d` 跨书桥接与术语回链、`6a–6d` 审计/定稿/清理/验收、`6.5` 末尾列表归位）均已在 `_shared/zt_digest_swarm_core.py` 中就位。步骤 `0d`（数学骨架/符号表）、`2.5`（Neon `model-map`）、`3a–3g`（事件、实证、模型、推导解释、证据链接、数学边界/证明）、`4c`（`link-check`，已永久移除）、`5-pre`（数学理论）、`6c-2`（数学终检）以及 `7`（后置模型通道）在历史蜂群中全部不存在。
2. **完整保留从原 Claude Code 工作流迁移至蜂群以来的全部改进（`H2`）：** 包括多书批量原生编排、持久化 `ZtBatchSession`（`NDJSON`）、自动化 `0a` 预检与 `VACUUM INTO` 热备份及复用身份校验、集成化 `0b` `4 × 8` 打包插图解释、`1` 阶段蜂群术语发现（`T1`–`T5`：`1×` 隔离 `~30k` 分片 + 通读区间覆盖规则 + `terms-check` + 并发 `1a-2` `#cited-list` + `LE4` 全新上下文 `tm-*` 合并）、`2a` 自适应打包、`4a-fix`/`4b-1a`/`5c`/`5d-1`/`6b` 的 `LE1` `4×` 打包、`link-check`（`4c`）移除对齐（`link_barrier_layer = "organize"`）、`5a→5b` `VM4 + LE4` 热续接与小书跨书打包（`≤4` 书 / `≤80 KiB` `skeleton/job.md`）、`verify-skeleton` R2 干跑守卫、跨书零陈旧 `5c → 5d-1 → 5d-2` 屏障、失败即停的第 `6` 步定稿与强制 `verify`、第 `6.5` 步确定性 `tail-lists`（`S4`）、UTF-8 无 BOM 与 Tree Lock 守卫，以及向后兼容的 `child_keys`（`book:id`）跨书标识。
3. **历史变体最核心的机制差异在于 `-GroupBy chapter` 带来的多消息 `then` 精读任务（及第 `4a` 步超 40 张卡的整组复核任务）：** 在 11 部真实 `group_by="chapter"` 历史著作中，数据呈现出两种截然不同的分组形态：
   - **跨多小节的按章边界分组**（`sijpesteijn2013shaping`：16/16 组多小节，单组最多 **15** 小节 / `14` 条 `then`，中位 `24,728` 字；`hickey2012wine` 最多 12 小节；`ugolini2017evolution` 最多 12 小节；`kennedy2025land`：33/43 组多小节，最多 9 小节）。此时 `ledger.rs:10394` 会生成仅含第 1 小节且移除了 `SELF-CHECK:` 的 `prompt.md`，再将 `part-2.md .. part-N.md` 放入 `then`（仅最后一段 `part-N.md` 携带两条 `SELF-CHECK:`）。此类任务必须严格 **`1×` 独享工作体**，按序逐段写完所有 `then` 并追加到 `draft.json`，且绝不能用 `cmd_progress` 放行第 `2a` 步提交屏障（`A2`）。
   - **单小节短章分组**（`machiavelli1883discourses`：105 组中 102 组 `then == []`，中位仅 `2,952` 字；`rowlandson1996landowners`：36/44 组单小节）。在同书内将剩余单小节短章按输入顺序打包为最多 **`4×` 且合计 `≤25,000` UTF-16 原文字数**（每轮处理 `1` 组，复用 `pack_job_bundles`），可将《论说集》第 `2a` 步工作体从 **`105` 降至 `30`（`-71.4%`）**，同时自动保持全部多小节 `then` 组及 `>25k` 大组严格 `1×` 独享（`A6`）。
4. **代码自审与 Astra 对抗审查捕获的真实缺陷（采纳 `A1`–`A13`，驳回过度设计 `R1`–`R5`）：** 引入 `HISTORY_PROFILE` 暴露了共享 Python 核心中的多处真实缺陷（同时惠及经济与数学蜂群）：`_prepare_argv` / `_prepared_identity_issue` 缺少 `-GroupBy chapter`、分组方式与蓝图版本兼容校验；分散的 `variant == "econ"` 分支会导致历史变体在 `step5a-*` 静默接受 `--bundles-out` 却不写打包文件；`--slices-out` 丢失 `then` 且 `pack_buckets` 漏计 `then[*].files` 字节；`cmd_step4b_start` 将缺失 `kind` 默认成 `"math"`；`cmd_verify` 读取不存在的 `rr["contracts"]["base_version"]` 而非 `rr["identity"]["workflow"]["base_version"]` 且未检查 `coverage.uncovered`；`cmd_tail_lists` 先判 `cards_changed > 0` 再判 `complete`/`cards_refused` 且在条件回链后未重跑 `zt-check --tree`。同时，我们严格依据 `workflow-principles.md` 明确驳回了 Astra 报告中的 `5` 项过度设计或过度防御建议（`R1`–`R5`），确保本次迁移保持**零 Rust、零 PowerShell** 的精简边界。

### 决策总览（`H1`–`H7`）

| 编号 | 决策 | 涉及范围 | 具体设计方案 |
|---|---|---|---|
| **`H1`** | **共享核心 + `HISTORY_PROFILE` + 极简入口（`0` Rust / `0` PS1）** | `_shared/zt_digest_swarm_core.py`、`zt_history_swarm.py` | 新增 `HISTORY_PROFILE`（`variant="history"`、`group_by="chapter"`、`has_models=False`、`bundle_small_books=True`、`bridge_profile="book"`、`link_barrier_layer=None`、`has_math_stages=False`、`has_post_digest=False`）与约 35 行薄入口 `zt_history_swarm.py`（`extra_registrars=()`）。不修改任何 Rust `zt-digest` 或 PowerShell `*-steps.ps1`（`R1`、`R2`、`R5`）。 |
| **`H2`** | **完整保留蜂群相较 Claude Code 的全部改进** | 步骤 `0a`–`6.5` | 保持 `ZtBatchSession`、`gemini-4-hydrogen-high` 统一执行阵容（`0` Neon）、`T1`–`T5` 第 `1` 步术语发现与并发 `cited-list`、`LE1` `4×` 打包（`0b`、`4a-fix`、`4b-1a`、`5c`、`5d-1`、`6b`）、`LE4` 小书打包（`1b` `tm-*`、`5a/5b` `org→sk`）、`VM4` `org→sk` 热续接、`link-check`（`4c`）移除对齐、失败即停第 `6` 步、以及 `S4` 第 `6.5` 步 `tail-lists`。 |
| **`H3`** | **自适应第 `2a` 步历史精读（`group_by="chapter"` + `then` 守卫）** | `cmd_layer`、`_emit_layer_bundles`、`#digest` 简报 | `_prepare_argv` 传递 `-GroupBy chapter`。历史 `step2-digest` 打包规则：凡 `bool(job.get("then"))` 或字数缺失/`>25,000` 者严格 **`1×` 独享**；单小节 `then == []` 组按同书打包至多 **`4×` 且合计 `≤25,000` UTF-16 原文字数**（每轮 `1` 组）。修复 `pack_buckets` 与 `--slices-out` 保留 `then`；明确区分包级 `turn_count` 与包内 `then` 续段（`A2`、`A5`、`A6`、`A7`）。 |
| **`H4`** | **跨精读、术语与验收的全链路“纯笔记 + 零数学”约束** | `prepare`、`digest`、`step4b-start`、`verify`、CLI 解析器 | 执行 `dsh-history-cards.zh.md`（`C5` + `notes_only_fault`）；`not profile.has_models` 时不在 `build_core_parser` 注册任何 `models-*` 子命令，并将 `layer` 限制为 `terms|digest|cards|link`；历史 `step4b-start` 拒绝非 `concept` 类型的 `term-cards`（简报明确要求忽略 `term-steps.ps1` 的数学提升样板句，不写 `*-self.json`，`A10`/`R5`）；`verify` 强制校验 `identity.variant == "history"`、`placeholders.status == "verified"`、`model_count == 0`、`part_count == 0`（`A12`）。 |
| **`H5`** | **统一经济与历史的 `bundle_small_books`（`VM4 + LE4`）** | `core.py:655, 667, 5498, 5591, 5677` | 用声明式 `profile.bundle_small_books`（`econ` 与 `history` 为 `True`，`math` 为 `False`）替代四处硬编码的 `variant == "econ"`，使历史同步享有 `LE4` 全新上下文 `tm-*` 打包（`≤4` 篇小文且 `≤300` 行，`>150` 行自动独享）及 `VM4 + LE4` `org → sk` 热续接（`≤4` 书且 `≤80 KiB` `skeleton/job.md`，`>80 KiB` 自动冷跑独享），并完整保留条件性 `cards-notes` → `step5a-notes-finish` 分支（`A11`）。 |
| **`H6`** | **修复共享复用校验、验收与第 `6.5` 步 `tail-lists` 漏洞** | `_prepared_identity_issue`、`cmd_verify`、`cmd_tail_lists` | 复用已有账本时增加 `group_by` 与蓝图主次版本兼容校验（`A12`）；`cmd_verify` 改读 `rr["identity"]["workflow"]["base_version"]`（修复不存在的 `contracts` 键缺陷）并强制 `coverage.uncovered == 0`（保持 `c2`/`c4` 为非阻塞观测指标，`A3`/`R3`）；`tail-lists` 仅在初始 `-PlanOnly` 完整且零拒绝时允许条件回链，且回链写入后必须重跑 `zt-check --tree`（`A13`）。 |
| **`H7`** | **精简自动化测试与独立副本盒历史试点** | `test_zt_history_swarm.py` + `D:\zt-test\...` | 要求既有 `test_zt_econ_swarm.py` 与 `test_zt_math_swarm.py` 100% 回归通过，新增覆盖 `H1`–`H6`（`A1`–`A13`）的聚焦单元测试，随后在独立副本盒（`D:\zt-test\...`，绝不触碰 `D:\zt`）上跑通一部短历史著作（或含多小节 `then` 的章节片段）端到端试点。外部创意/独立技能 `zt-literature-organize`、`zt-term-sync`（`-Type history`）、`zt-original-text-subtree` 与 `zt-idea-grow` 保持解耦。 |

---

## 1. 实测数据基线与跨工作流对比

### 1.1 真实历史著作运行特征统计（`D:\zt-digest\`，`group_by="chapter"`）

以下数据来自对磁盘上 11 部 `group_by="chapter"` 历史著作产物的只读采集（含 Astra 对拟定 Python 打包器的只读回放结果）：

| 著作（`CitationKey`） | 组数 | 小节数 | 多小节组（`then != []`） | 最大小节/组（`then` 长度） | 中位组字数 | 术语数（`te` 份 / `tm` 候选行） | 插图数（`fig_j`） | `org` KB | `sk` KB | 拟定 `2a` 包数 | 拟定 `5a/5b` 形态 |
|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `machiavelli1883discourses` | 105 | 111 | 3 | 4（`3`） | 2,952 | 230（`9` / `381`） | 1（`0`） | 1.6 | **195.7** | **30**（`-71%`） | 冷跑独享（`>80 KiB`） |
| `malleson2019fayum` | 20 | 44 | 12 | 6（`5`） | 15,452 | 255（`10` / `428`） | 70（`9`） | 1.4 | 35.1 | ~14–16 | `org→sk` 热续接 |
| `sylla2018hamilton` | 19 | 31 | 8 | 5（`4`） | 10,564 | 279（`10` / `395`） | 2（`8`） | 1.5 | 34.8 | ~11–12 | `org→sk` 热续接 |
| `rowlandson1996landowners` | 44 | 59 | 8 | 4（`3`） | 8,039 | 390（`16` / `546`） | 17（`9`） | 3.7 | 74.8 | ~20–24 | `org→sk` 热续接 |
| `bowman2007oxyrhynchus` | 38 | 90 | 20 | 7（`6`） | 20,274 | 774（`28` / `1,172`） | 129（`13`） | 2.1 | 65.9 | ~26–28 | `org→sk` 热续接 |
| `hickey2012wine` | 19 | 67 | 14 | 12（`11`） | 19,366 | 305（`12` / `441`） | 6（`8`） | 1.3 | 35.5 | **19**（独享） | `org→sk` 热续接 |
| `borrut2016christians` | 14 | 54 | 13 | 6（`5`） | 23,160 | 341（`12` / `453`） | 22（`7`） | 1.8 | 26.0 | ~14（独享） | `org→sk` 热续接 |
| `kennedy2001armies` | 15 | 56 | 11 | 8（`7`） | 13,050 | 267（`8` / `360`） | 5（`9`） | 1.1 | 28.5 | ~12–13 | `org→sk` 热续接 |
| `kennedy2025land` | 43 | 151 | 33 | 9（`8`） | 21,006 | 785（`33` / `974`） | 89（`16`） | 2.3 | 79.2 | ~36–37 | `org→sk` 热续接 |
| `sijpesteijn2013shaping` | 16 | 127 | **16** | **15（`14`）** | 24,728 | 230（`14` / `417`） | 57（`13`） | 0.8 | 33.5 | **16**（独享） | `org→sk` 热续接 |
| `ugolini2017evolution` | 13 | 65 | **13** | **12（`11`）** | 22,774 | 458（`8` / `607`） | 1（`8`） | 2.7 | 24.1 | **13**（独享） | `org→sk` 热续接 |

**驱动设计的关键实测规律：**
- **第 `2a` 步的双形态分布：** 现代学术专著通常打包为 `13–43` 个跨多小节 `then` 组（单组可达 `15` 小节 / `24.7k` 字），而经典短章体著作（如马基雅维利《论说集》）则形成 `105` 个 `~3k` 字单小节章。自适应规则用同一套逻辑优雅覆盖两种形态。
- **第 `4a` 步超过 40 张卡的整组复核是常态（`A9`）：** 按章边界分组后，单组卡片常达 `40–90` 张，11 部书中有 `10` 部存在超 40 张卡的复核任务（Hickey 最大 `94` 张卡 / `9` 段，Kennedy《军队》`89`，Sijpesteijn `87`，Sylla `78`，Ugolini `72`）。
- **插图（`0b`/`5c`）与跨书桥接（`5d-1`）在 `4×` 打包下收益显著：** 富图历史专著（`bowman` 129 图 / 13 任务、`kennedy2025` 89 图 / 16 任务、`sijpesteijn` 57 图 / 13 任务）在 `0b` 与 `5c` 均缩减 75% 工作体；默认上限 `5` 个 Bridge 任务（`60` 源卡 ÷ `12`）从 `5` 个工作体降至 `2` 个。
- **第 `5a` 步整理批注（`cards-notes`）在真实历史书中实际触发（`A11`）：** Borrut（`5` 条批注）、Kennedy《土地》（`1` 条）和 Sylla（`1` 条）均走过 `cards-notes` 条件回路。
- **第 `5a→5b` `VM4 + LE4` 命中 10/11 著作：** `org` 概览仅 `0.8–3.7 KB`；11 部书中有 `10` 部的 `skeleton/job.md` 处于 `24.1–79.2 KB ≤ 80 KiB` 区间，可直接热续接；仅《论说集》为 `195.7 KB`（`200,437` 字节），自动回退为冷跑独享。
- **第 `1b` 步术语归并专著自动独享：** 11 部完整专著候选行均为 `360–1,172` 行（`>150`），在 `LE4` 规则下自动 `1×` 独享，同时允许批量短篇历史论文（单篇 `≤150` 行，合并 `≤300` 行，最多 `4` 篇）共享全新 `tm-*` 工作体。

### 1.2 四工作流横向结构对照表

| 阶段 / 步骤 | `/zt-econ-digest-swarm`（现行） | `/zt-math-digest-swarm`（现行） | `zt-history-digest` v1.2.1（Claude Code） | `/zt-history-digest-swarm`（目标设计） | 结构归类 |
|---|---|---|---|---|---|
| **0a. 预检与备份** | `preflight --backup --dry-run`（`-Variant econ -ModelMap`） | `preflight --backup --dry-run`（`-Variant math`） | 手工干跑 `prepare -GroupBy chapter` + `args`/`source` | `preflight --backup --dry-run`（`-Variant history -GroupBy chapter`，`dsh-history-cards.zh.md`，`VACUUM INTO`，归档与章节范围锁定） | **共享 + 配置钩子** |
| **0b. 插图解释** | `figure-explain-start`（`4 × 8` 图）→ `explain-finish` | `figure-explain-start`（`4 × 8` 图）→ `explain-finish` | 独立运行 `zt-figure-explain` 工作流 | **完全一致**（`step0_fig_bundles.json` `4 × 8` 图，要求 `open == 0 && refused == 0`，`A8`） | **完全共享** |
| **0c. 准备** | `prepare`（`-Variant econ -ModelMap`） | `prepare`（`-Variant math`，保留习题） | `book-steps.ps1 prepare`（`-Variant history -GroupBy chapter`） | `prepare`（`-Variant history -GroupBy chapter`，`dsh-digest-base.zh.md,dsh-history-cards.zh.md`，无 `-ModelMap`；复用时核验身份 + `group_by` + 蓝图兼容 `A12`） | **共享 + 配置钩子** |
| **0d. 数学骨架与符号表** | *无* | `math-index` → `math-skeleton` → `math-notation` | *无* | *无* | **仅数学** |
| **1a-1. 术语探索** | `#terms-explore`（`1×` `~30k` 分片，波次 `≤12`）→ `terms-check` | **完全一致** | `terms` 探索者（`8`/Haiku 管理员，`~30k`） | **完全一致**（`--slices-out` 严格 `1×` 隔离，通读区间覆盖规则，**在 `terms apply` 前强制通过 `terms-check --batch-check --kind explore` 与 `check-bom`**，`A8`） | **完全共享** |
| **1a-2. 引文表读取** | `#cited-list`（`1×`，`4×60` 行，并发 `cl-*` 池） | **完全一致** | `zt-cited-cards` 列表（`4×60` 行） | **完全一致**（与 `1a-1` 并发的独立 `cl-*` 池，持久化 `swarm-list-state.json`，`list-finish` 断言 `unit == "done"`） | **完全共享** |
| **1b. 术语归并** | `#terms-merge`（`LE4`：`≤4` 小文 / `≤300` 行，`>150` 独享） | `#terms-merge`（`1×` 全新上下文/书） | `terms-merge`（每书 `1` 个全新 DeepSeek） | **与经济 `LE4` 一致**（`bundle_small_books=True`：全新 `tm-*`，`≤4` 小文且 `≤300` 行，`>150` 自动独享；`terms-check --kind merge` + `check-bom` + `terms finish`） | **共享（`LE4`）** |
| **2a. 精读笔记** | `1×` 经 `--buckets-out`（含 `model_fragments`） | `4×` 同章打包（`≤25k` 字）经 `*_bundles.json` | `group-start`（`group_by="chapter"`，`then` 每小节一消息，`C5` 纯笔记） | **自适应历史打包（`H3`）：** `then != []` 或 `>25k` → **`1×` 独享**（按序穷尽 `then` 写入 `draft.json`）；`then == []` 且 `≤25k` → **同书 `4×`（`≤25k`）**；必经 `check-bom --stage digest` → `layer digest finish`（`gate_complete=true`，`A1`） | **共享 + 历史策略** |
| **2b. 离线组卡检查** | `layer cards start`（`0 LLM`，`_finish_gate_ok`） | **完全一致** | `zt-cards-layer` | **完全一致**（`0 LLM`，断言 `gate_complete=true`）→ **直接进入第 `4a` 步** | **完全共享** |
| **2.5. `model-map`（Neon）** | 每书 `1` 次 **`gemini-4-neon-medium`** | *无* | *无* | *无* | **仅经济** |
| **3a–3g. 事件/实证/模型/数学** | `3a` 事件、`3b` 实证、`3c` 模型、`3d` 证据链接 | `3c` 数学单元、`3e` 边界、`3f` 证明、`3g` 解释排空 | *无*（`fill: {}`，拒绝开启 `models`/`events`/`findings`） | *无*（CLI 不注册 `models-*`；`layer` 拒绝 `events`/`findings`/`explain`） | **仅经济/数学** |
| **4a. 全书卡片循环** | `1×` 主循环（`40` 卡打包目标，`12` 卡 `then`）；`4 × ≤8` 修正 | **完全一致** | `zt-cards-book`（`40` 目标，`12`/段，`16` 孤立，`8` 修正） | **完全一致**（`step4a-start/apply/finish`，`40` 为软打包目标并整组保留超长章组 `A9`，`4 × ≤8` `cbf-*` 修正，`quality_complete=true`） | **完全共享** |
| **4b-1a. 链接补全** | `4×` 原生 `Join-LinkJobs`（`≤3` 组 / `≤30` 缺口） | **完全一致**（`math-link-prefix.md`） | `prepare-link` + `link`（`link-prefix.md`） | **完全一致**（`step4b_link_bundles.json` `4×`，`link-prefix.md`，核验全部 `expected_outputs`） | **完全共享** |
| **4b-1b. 引文卡** | `1×`，`4 × 12` `then` 文献 | **完全一致** | `cited-cards`（`4 × 12` `then`） | **完全一致**（`1×`，`4 × 12` `then`，平滑兼容无引文表 `no_list`） | **完全共享** |
| **4b-2. 术语卡** | 概念 `1×`（`4×12`）；数学 `4 × 2`（含自审） | **完全一致** | `term-cards`（100% `concept` `4×12`，无数学术语） | **100% `concept` `1×`（`4 × 12` `then`）** + 1 轮重试；拒绝非 `concept` `kind`，简报明令禁止数学提升与自审结论文件（`A10`、`R5`） | **共享 + 历史守卫** |
| **4c. `link-check`** | **已移除** | **已移除** | **已移除**（`v1.2.1`，`base 5.13.1`） | **已移除**（`link_barrier_layer = None`，`4b` 直接衔接 `5a`） | **移除对齐** |
| **5-pre. 数学理论** | *无* | `4 × (1–4)` 理论卡 | *无* | *无* | **仅数学** |
| **5a. 整理** | `VM4 + LE4`（`≤4` 书 `org-*`）+ 条件 `cards-notes` | `1×` `org-*` + `VM4` + `cards-notes` | Opus `zt-organize` + `cards-notes` | **与经济 `VM4 + LE4` 一致**（`≤4` 书 `org-*`，Hydrogen High，含条件 `cards-notes` → `step5a-notes-finish`，`A11`） | **共享（`VM4 + LE4`）** |
| **5b. 骨架** | `VM4 + LE4`（`≤4` 书 / `≤80 KiB`），`verify-skeleton` | `1×` `sk-*` + `VM4`，`verify-skeleton` | `zt-digest skeleton` + `publish` | **与经济 `VM4 + LE4` 一致**（`≤4` 书 / `≤80 KiB` 热续接或冷跑；`>80 KiB` 独享；`verify-skeleton` 干跑 R2 守卫） | **共享（`VM4 + LE4`）** |
| **5c. 插图挂接** | `4 × ≤80` 卡（`step5c_fig_bundles.json`），全批屏障 | **完全一致** | `zt-figures`（`≤80` 卡/任务） | **完全一致**（`4 × ≤80` 卡，全批屏障；0 插图著作同样须完成发布） | **完全共享** |
| **5d-1. 跨书桥接** | `4 × ≤12` 源卡（`-Profile book`，`60×5`），全批屏障 | `4 × ≤12` 源卡（`-Profile math`） | `zt-bridge`（`profile: "book"`） | **与经济一致**（`-Profile book`，`step5d_bridge_bundles.json` `4 × ≤12`，自动归档 `partial` 为 `bridge-r1` 并逐书重跑） | **完全共享** |
| **5d-2. 术语回链** | `step5d-term-link`（`0 LLM`，`second_cards_changed == 0`） | **完全一致** | `zt-term-link`（`0 LLM`） | **完全一致**（严格在全部启用书完成 Bridge 发布后运行） | **完全共享** |
| **6a–6d. 定稿与验收** | `step6-plan` → `6b`（`4 × ≤8` 修正）→ `step6-finish` → `verify` | 同左 + `6c-2 math-check` | `audit` → `finalize` → `cleanup` → `report` | **与经济一致** + 修复 `identity.workflow.base_version`、强制 `uncovered == 0`、`identity.variant == "history"`、`placeholders.status == "verified"`、`models == 0`、`parts == 0`（`A3`、`A12`） | **共享 + 加固** |
| **6.5. 末尾列表归位** | `tail-lists`（`0 LLM`，`[术语表, 参考文献]` 置尾 + 回链） | 同左 + 只读 `math check` | *手工 / `zt-literature-organize`* | **与经济一致** + 初始 `-PlanOnly` 完整零拒绝守卫及回链后重跑 `zt-check --tree`（`A13`） | **共享 + 加固** |
| **7. 后置模型通道** | `post-triage/hygiene/import/dialogue/report` | *无* | *无* | *无*（外部独立技能：`zt-literature-organize`、`zt-term-sync`、`zt-original-text-subtree`、`zt-idea-grow`） | **仅经济** |

---

## 2. 从原 Claude Code 迁移至蜂群所保留的全部改进（`H2`）

迁移经济与数学工作流过程中沉淀的全部架构、质量与效率改进均完整延续至 `/zt-history-digest-swarm`：

1. **确定性 Python 协调器 + 持久化 `ZtBatchSession`（`NDJSON`）：** 彻底消除 Haiku 驱动管理员、DSMP 400 字符 JSON 行截断/重抄错误及反复启停子进程开销；所有账本与归档提交（`apply`/`publish`/`finish`/`tail-lists`）均由协调器串行执行，工作体永不直接写入账本。
2. **统一 `gemini-4-hydrogen-high` 执行阵容（零 Neon / 零 Opus / 零 DeepSeek Desktop）：** 将原多模型混合编排（Haiku + Opus 整理 + DeepSeek 桌面端）收拢为单一 Hydrogen High 执行池，配合零 DeepSeek 会话清理（`cleanup-run -Step settle-empty -Report`）与 `swarm(action="model")` 原地配额切换。
3. **原生多书批量编排与跨书零陈旧屏障：** 单份 `batch.json` 可统一驱动 `1..N` 部历史专著或论文，强制执行批级屏障（`4b → 5a`、`5c 插图 → 5d-1 桥接 → 5d-2 术语回链`），杜绝兄弟书并发导致的陈旧 Bridge 提议。
4. **自动化第 `0a` 步预检、WAL 安全热备份与复用身份校验：** 自动检查 `pwsh >= 7.5` / `zt status` / `zt-digest` / `zt-check`，执行 `VACUUM INTO` + `PRAGMA integrity_check` 热备份、检查 `existing_trees == []`、干跑 `prepare -Variant history -GroupBy chapter`（启动前暴露源文本标记），并在复用已有暂存目录时核验身份、`group_by` 及蓝图版本兼容性（`A12`）。
5. **集成化第 `0b` 步插图解释（`4 × 8` 打包）：** 无需再提前手工跑独立的 `zt-figure-explain`，直接按 `4 × 8` 图打包并通过 `read_file` 审图，在 `explain-finish` 严格校验 `open == 0 && refused == 0`（`A8`）。
6. **第 `1` 步蜂群术语发现（`T1`–`T5`）+ 并发引文表读取（`R3`）+ `LE4` 归并：** 保留严格 `1×` 隔离 `~30k` 探索切片（`--slices-out`，拒绝 `--bundles-out`）、通读区间覆盖规则（防止 `2.63×` 术语发现坍缩）、数值小节排序（`terms.rs:141`）、`apply` 前只读 `terms-check --batch-check` 校验（`A8`）、并发 `cl-*` 引文表读取与已结状态持久化，以及 `LE4` 全新上下文 `tm-*` 小文打包（`≤4` 篇 / `≤300` 行，`>150` 行自动独享）。
7. **第 `2a` 步自适应历史精读（`H3`）：** 保留 `-GroupBy chapter`（`digest-group-boundary-proposal.md`）与 `then` 多段深度（所有多小节章组严格 `1×` 独享），同时为单小节短章引入 `LE2` 同书 `4×` 打包（合计 `≤25,000` UTF-16 原文字数，每轮 `1` 组），将马基雅维利《论说集》从 `105` 个工作体降至 `30` 个。
8. **全无状态执行池 `LE1` `4×` 打包 + `link-check`（`4c`）移除对齐：** 在 `0b`（`fig-*`）、`4a-fix`（`cbf-*`）、`4b-1a`（`lc-*`）、`5c`（`fr-*`）、`5d-1`（`br-*`）与 `6b`（`ff-*`）默认启用 `4×` 波次广播打包，携带向后兼容的 `child_keys`（`book:id`），且零 `link-check` 开销。
9. **`VM4 + LE4` `5a 整理 → 5b 骨架` 热续接 + `verify-skeleton` R2 干跑守卫：** 合格书直接复用等待中的 `org` 工作体续写 `sk`（单书减半、多书批最高减 80%+），自动将 `>80 KiB` 大书（如《论说集》`195.7 KiB`）隔离为冷跑独享，完整保留条件 `cards-notes` 回路（`A11`），并在写入前通过原生 `skeleton -Step apply` 干跑拦截索引行超字数（R2）故障。
10. **失败即停第 `6` 步验收 + 第 `6.5` 步确定性 `tail-lists`（`S4`）：** 自动将 `[术语表, 参考文献]` 原子迁至顶行末尾（超过 `1,000` / 合计 `1,900` 自动拆两批，超过 `2,000` 上报），同步更新根索引尾部条目，并执行 `zt-check --tree` 与 `term-link -PlanOnly` 收敛（含条件回链后重检 `A13`）。
11. **全流程工程护栏：** 强制 `write_file` UTF-8 无 BOM 写入与哈希绑定文件 `check-bom` 保护、类型化 `card_locked`/`scope_refused` 退出码 `2` 向上透传、`progress --jobs` 产出遥测（配合多段 `then` 草稿禁作屏障的明确规约 `A2`），以及 `.system_generated/swarm/plan.json` 波次追踪。

---

## 3. 目标任务地图（`/zt-history-digest-swarm`）

### 3.1 模型阵容与推理强度策略（`history`）

| 角色 | Antigravity 模型 ID | 显示名称与强度 | 职责范围 |
|---|---|---|---|
| **协调器（Coordinator）** | 当前会话模型 | 协调器会话 | 运行基于 `_shared/zt_digest_swarm_core.py`（含持久化 `ZtBatchSession`）的 `zt_history_swarm.py`，维护蜂群波次与 `plan.json`，串行执行全部 `0 LLM` 步骤及账本提交/发布。绝不向工作体下放 `apply`/`publish`/`finish`。 |
| **批量执行工作体** | `gemini-4-hydrogen-high` | **Gemini 4 Hydrogen (High)** | 承担步骤 `0b`、`1a-1`、`1a-2`、`1b`、`2a`、`4a`、`4b-1a`、`4b-1b`、`4b-2`、`5a`、`5b`、`5c`、`5d-1`、`6b` 中的全部并行认知任务。 |
| **确定性引擎步骤** | `— (0 LLM)` | 无模型 | `preflight`、`prepare (-Variant history -GroupBy chapter)`、`cards start`、`prepare-link`、`verify-skeleton`、`term-link`、`step6-plan`、`step6-finish`、`verify`、`tail-lists` 以及全部 `start`/`apply`/`finish`/`publish` 状态转换。 |
| **解耦外部技能** | 独立于本蜂群 | Neon / Opus / 独立会话 | 创意版 `zt-literature-organize`、`zt-term-sync`（`-Type history`）、`zt-original-text-subtree`（`<key>~1` 逐段双语原文子树）与 `zt-idea-grow`（主题树、枢纽卡、概念登记表）。 |

> **配额安全切模：** 启动大波次前检查 `swarm(action="models")`；若工作体触发配额或限流，在其 `waiting` 状态时用 `swarm(action="model", name="<worker>", model="<fallback>")` 原地切模，切勿中途 `kill` 后重建。

### 3.2 完整分阶段任务地图（`/zt-history-digest-swarm`）

> **流水线拓扑：** `0a → 0b → 0c → (1a-1 ∥ 1a-2) → 1b → 2a → 2b → 4a → 4b → 5a（+ 条件 cards-notes）→ 5b → 5c → 5d-1 → 5d-2 → 6a →（条件 6b）→ 6c → 6d → 6.5`。
> 步骤 `0d`、`2.5`、`3a–3g`、`4c`、`5-pre`、`6c-2`、`7` 在 `/zt-history-digest-swarm` 中**均不存在**。

| 步骤 / 阶段 | 协调器命令（`zt_history_swarm.py` / Core） | 工作体简报与命名 | 模型与强度 | 单任务 / 单包覆盖范围 | 执行模式与固定范围 | 自检 / 门禁与容量定义处 |
|---|---|---|---|---|---|---|
| **0a. 预检与备份** | `preflight --backup --dry-run`（锁定归档与备份路径；可选章节范围） | `—` | `0 LLM` | 整批清单 | 确定性 SQLite `VACUUM INTO` + `PRAGMA integrity_check` + 干跑 `prepare -Variant history -GroupBy chapter`（`dsh-history-cards.zh.md`，`-NoEventCandidates`） | 断言 `pwsh >= 7.5`、`zt_up`、`integrity_ok`、`coordinates_ok`、`backup["ok"]`、新跑时 `existing_trees == []`、0 未处理源文本标记（按 `workflow-principles.md` 规范化或豁免） |
| **0b. 插图解释** | `figure-explain-start --work <W>` → `zt-digest figures -Step explain-finish -Work <W> -Model gemini-4-hydrogen-high` | `#figure-explain`（`fig-1..N`） | `gemini-4-hydrogen-high` | **至多 `4 × 8` 张插图**（`step0_fig_bundles.json`，每轮 `8` 图） | 波次广播第 `1..4` 轮（`read_file` 看图；保持 `IMAGES_PER_JOB = 8`） | 每包 `SELF-CHECK:` 至 `faults: 0`；`explain-finish` **必须同时断言 `ok == true`、`open == 0` 且 `refused == 0`**（`A8`） |
| **0c. 准备（`-Variant history -GroupBy chapter`）** | `prepare`（隐式 `HISTORY_PROFILE`；透传起止与跳过标题） | `—` | `0 LLM` | 每次调用 `1` 书 | 按章边界确定性分组（`-MaxChars 25000 -GroupBy chapter`，原生忽略 `-MaxUnits`；先合并 `<1,000` 字微小节 `A4`；无 `-ModelMap`）；自动设置根卡 `literature_type = "history"`（`prepare.rs:1174`） | 断言 `ok == true` 且 `groups > 0`；复用已有账本时同时校验身份、`group_by == "chapter"` 与蓝图主次版本兼容性（`A12`） |
| **1a-1. 术语探索** | `layer terms start --slices-out --max-concurrent 12` → `terms-check --batch-check --kind explore` → `check-bom --stage terms` | `#terms-explore`（`te-1..N`） | `gemini-4-hydrogen-high` | **严格 `1` 个探索分片**（`~30,000` UTF-16 字符，整小节） | `--slices-out` 严格 **`1×` 隔离工作体**（波次 `≤12`，拒绝 `--bundles-out`）；通读区间覆盖规则；不与 `cited` 混池 | 每片 `check_cmd` 至 `faults: 0`；**必须在 `layer terms apply` 之前通过 `terms-check --batch-check --kind explore` 与只读 `check-bom --stage terms`**（`A8`）；`terms.rs:141` 数值排序 |
| **1a-2. 引文表读取** | `cited list` → `cited list-finish` | `#cited-list`（`cl-1..M`） | `gemini-4-hydrogen-high` | **`1` 个 `cited` 条目**（`4` 段 `then` × `≤60` 行 / `≤12,000` 字 = 最多 `240` 行） | 与 `1a-1` 并发的独立 `cl-*` 池；按序处理主段与全部 `then` | 每段 `SELF-CHECK:`（`cited precheck` 有错仍返回 0，必须确认末行字面打印 `faults: 0`）；`list-finish` 跳过已结书并断言 `unit == "done"` |
| **1b. 术语归并（`LE4`）** | `layer terms apply --slices-out --bundles-out` → `terms-check --batch-check --kind merge` → `check-bom --stage terms` → `layer terms finish` | `#terms-merge`（`tm-1..K`） | `gemini-4-hydrogen-high` | **至多 `4` 篇小文且合计 `≤300` 候选行**（`>150` 行自动 `1×` 独享） | 全新上下文 `tm-*`（绝不复用 `te-*`），每轮 `1` 书，波次 `≤12`；保留冻结的 `explore-*.json` 哈希；完整历史专著（`360–1,172` 行）自动独享 | 每片 `check_cmd`（`terms-check --kind merge`，退出 0 且 `faults: 0`）+ `--batch-check` + `check-bom` + `layer terms finish`（`ok == true && gate_complete == true`） |
| **2a. 精读笔记（`H3`）** | `layer digest start --jobs-out --slices-out`（产出 `step2_digest_bundles.json`）→ `check-bom --stage digest` → `layer digest finish`（`A1`） | `#digest`（`di-1..N`） | `gemini-4-hydrogen-high` | **多小节（`then != []`）或 `>25k`：** 严格 **`1×` 独享**（`1` 个按章边界组，实测 `2..15` 条消息，含 1 条初始消息与至多 14 条有序 `then` 续段）。**单小节（`then == []` 且 `≤25k`）：** 同书至多 **`4×` 组**（合计 `≤25,000` UTF-16 原文字数，每轮 `1` 组） | 统一以 `step2_digest_bundles.json` 调度。多小节工作体先读 `shared-prefix.md`（`dsh-history-cards.zh.md`）与 `prompt.md`，再按序逐段写完**全部** `then`（`part-2.md`..`part-N.md`）追加到 `draft.json` 且不压缩前文（`A6`）。**禁止凭 `progress` 提前放行提交屏障（`A2`）** | 两条精确 `SELF-CHECK:`（`group-finish -CheckOnly` 与 `coverage`，多段任务位于末段 `part-N.md`）均须 `faults: 0`（`C5` + `notes_only_fault` 拒收模型/事件/实证卡）；`check-bom --stage digest` → `layer digest finish` 断言 `gate_complete == true`（`A1`） |
| **2b. 离线组卡检查** | `layer cards start` | `—` | `0 LLM` | 每组离线检查 | 严格在 `layer digest finish` 之后执行；完成后**直接进入第 `4a` 步** | 断言 `_finish_gate_ok` 且 `gate_complete == true` |
| **4a. 全书卡片循环** | `step4a-start` → `step4a-apply` → `step4a-finish` | `#card-cycle`（`cb-1..N`，修正 `cbf-*`） | `gemini-4-hydrogen-high` | 主循环：**`40` 卡软打包目标**（按 `≤12` 卡拆 `then` 段，超长整章组如 `94` 卡 / `9` 段保持整组 `A9`）+ `16` 卡孤立包。修正：**`4 × ≤8` 卡** | 主循环保持 `1×`（按序穷尽全部 `then` 段，绝不以 4 段为上限）；条件修正波通过 `step4a_fix_bundles.json` 按 `≤4` 包分发 `cbf-*` | 末段 `SELF-CHECK:` 至 `faults: 0`（沿用多小节组纯 `C2 file-only` 豁免规则）；`step4a-finish` 断言 `cards-book` `done` 且 `quality_complete == true` |
| **4b-1a. 链接补全** | `step4b-start --out-dir`（`prepare-link` + `layer link start`）→ `step4b-finish --only link` | `#step4b-link-cited`（`lc-1..N`） | `gemini-4-hydrogen-high` | **至多 `4×` 原生 `Join-LinkJobs` 条目**（每条目 `≤3` 组 / `≤30` 缺口） | 经 `step4b_link_bundles.json` 每轮处理 `1` 条目；核验 `expected_outputs` 中每组草稿；使用 `link-prefix.md`（`ledger.rs:23112`） | 每组 `SELF-CHECK:` 至 `faults: 0`；`link:finish` `gate_complete == true`；`owned_paragraph` R22 棘轮 |
| **4b-1b. 引文卡** | *（由 `step4b-start` 规划）* → `step4b-finish --only cited` | `#step4b-link-cited`（`lc-1..N`） | `gemini-4-hydrogen-high` | **48 篇引用文献**（`4` 段 `then` × `12` 篇） | `1×`，按序穷尽 `then`；无引文表著作以 `no_list` 平滑结算 | 每段 `SELF-CHECK:` 至 `faults: 0`；`cited:finish` 断言 `book == "done"`（或 `no_list`） |
| **4b-2. 术语卡（100% 概念）** | *（由 `step4b-start` 规划）* → `step4b-finish --only term-cards --retry` | `#step4b-term-cards`（`tc-1..N`） | `gemini-4-hydrogen-high` | **48 个概念术语**（`4` 段 `then` × `12` 词）；**`0` 数学术语** | `1×`，按序穷尽 `then`。**明令禁止数学提升与自审结论文件**（`A10`：忽略 `term-steps.ps1` 样板提升句，不读 `dsh-term-review-instructions.zh.md`，不写 `*-self.json`）；若 `retry > 0` 跑 1 轮重试 | 每段 `SELF-CHECK:` 至 `faults: 0`（`term_cards.rs:2778` 拒收 `category: "math"`）；协调器在历史模式下拒收非 `concept` `kind`；`term-cards:finish` 断言 `book == "done"` |
| **5a-0. 整理概览与 4b 门禁** | `step5a-start --out-dir` | `—` | `0 LLM` | 整批 | 在写出任何 `survey.md` 前校验全部著作的三项 `4b` 门禁（`link`、`citedcards`、`termcards`；无 `link-check`） | 任一书 `4b` 门禁未过即拒绝启动；产出 `step5a_org_bundles.json` 与 `swarm-org-worker.json` |
| **5a. 整理（`VM4 + LE4`）** | `check-bom --stage organize` → `step5a-finish --out-dir`（+ 条件 `cards-notes` → `step5a-notes-finish --keys <受影响书>`，`A11`） | `#organize`（`org-1..N`）；条件 `cards-notes` 用 `#card-cycle` | `gemini-4-hydrogen-high` | **至多 `4` 书**（每轮 `1` 份 `survey.md` → `decisions.json`） | 只读 `org` 写出 `thesis ≤40` 字、`merges: []`、`moves: []`、`notes`（仅限 `[[<key>]]` 内的笔记卡与锚点）。执行 `step5a-finish` 期间保持 `org` 等待；若 `step5a_notes_jobs.json` 非空，则运行 `#card-cycle` + `step5a-notes-finish --keys <受影响书>` 并重载 `step5b_skeleton_*`（`A11`） | BOM 检查 + `organize-apply` + `publish organize`。`warm_continue_eligible: true` 须同时满足发布成功、`skeleton-start` 成功、`jobs > 0`、`notes == 0` 且 `job_md_bytes <= 80 KiB`（单 `org` 累计 `≤80 KiB` 且 `≤4` 书） |
| **5b. 骨架（`VM4 + LE4`）** | `verify-skeleton` → `step5b-finish --jobs-out` | `#skeleton`（`sk-1..N` 或热续接 `org-*`） | `gemini-4-hydrogen-high` | **至多 `4` 书且合计 `≤80 KiB` `skeleton/job.md`**（`>80 KiB` 如《论说集》`195.7 KiB` 自动冷跑独享） | 对 `warm_continue_eligible: true` 的书直接向等待中的 `org` 发送骨架包；对超大书、溢出书及经 `cards-notes` 延迟出包的书派发全新冷 `sk-*` | 工作体干跑 `skeleton -Step apply`（`problems: []`）；协调器 `verify-skeleton` 强制 BOM + 原生干跑（拦截 `chapters`/`argument` R2 故障）；`step5b-finish` 校验 `publish skeleton` 并规划插图 |
| **5c. 插图挂接** | *（由 `step5b-finish` 规划）* → `step5c-finish` | `#figures`（`fr-1..N`） | `gemini-4-hydrogen-high` | **至多 `4 × 80` 张卡片**（`jNNN.md`，经 `step5c_fig_bundles.json` 每轮 `1` 包） | 读取 `list.md` 一次，严格复制 `F1`/`F2` 编号（绝不手抄印本图号）。全部启用书（含 0 插图著作）必须在 Bridge 前完成发布 | 精确 `SELF-CHECK:` 至 `faults: 0`；`step5c-finish` 应用并发布 `figures`（`CARDS_PER_JOB = 80`） |
| **5d-1. 跨书桥接裁定** | `step5d-bridge-start`（`-Profile book`）→ `step5d-bridge-apply` | `#bridge`（`br-1..N`） | `gemini-4-hydrogen-high` | **至多 `4 × 12` 张选定源卡**（每书上限 `60` 源 × `5` 候选 = 至多 `5` 原生任务） | 只读裁定，经 `step5d_bridge_bundles.json` 每轮 `1` 包；遇兄弟书 `partial` 时保留整批上下文并逐书重跑（自动归档为 `bridge-r1`） | 精确 `SELF-CHECK:` 至 `faults: 0`；`bridge-report` + `bridge-apply -Accept all -Apply`（或 `new == 0` 时 `publish bridge`） |
| **5d-2. 术语回链** | `step5d-term-link` | `—` | `0 LLM` | 每次调用 `1` 书（**严格在全部书完成 Bridge 后**） | 确定性 `term-link`（`-Occurrences first`）+ 二次幂等核验 | 断言 `status in ("done", "relinked")` 且 **`second_cards_changed == 0`** |
| **6a. 审计与定稿规划** | `step6-plan --out-dir` | `—` | `0 LLM` | 整批 | 确定性 `audit` + `coverage -Step` + `finalize -Step plan` | 保留 `fix`/`conflict`/`unresolved`/`no_fix` 分支；仅 `fix` 产出 `step6_fix_jobs.json` 与 `step6_fix_bundles.json` |
| **6b. 定稿修正（条件）** | `step6-fix-apply` → `step6-fix-scope` | `#card-cycle`（`ff-1..N`） | `gemini-4-hydrogen-high` | **至多 `4 × ≤8` 张目标卡**（`PerJob = 8`） | 经 `step6_fix_bundles.json` 每轮 `1` 包（至多再 1 轮），随后执行 `finalize scope`、`refresh` 与定稿 `term-link` | `SELF-CHECK:` 至 `faults: 0`；每步严查返回码，遇 `partial`/`complete: false` 立即停止 |
| **6c. 最终定稿与零 DeepSeek 清理** | `step6-finish --out-dir` | `—` | `0 LLM` | 整批 | 失败即停顺序：`finalize -Step final`（要求 `status == "done" && complete == true`）→ `cleanup-run -Step settle-empty -Report` | 发布 `run-report.json` / `run-report.md`（`complete=true, settled=true, placeholders=0`） |
| **6d. 强制批量验收** | `verify --json-out` | `—` | `0 LLM` | 整批 + 锁定归档 | 确定性端到端验收门禁 | 退出码 `0`（`ok=true`）：`zt_ok`、`complete`/`settled`/`content_complete`/`quality_complete`/`cleanup_complete`、`gaps == 0`、`placeholders == 0`、**`placeholders.status == "verified"`**、**`identity.variant == "history"`**、**`models == 0`**、**`parts == 0`**、**`coverage_uncovered == 0`**（`pct == 100`，`A3`）、`broken_links == 0`、`layer_faults == 0`、`residual == 0`、`term_link_2nd_changed == 0`（读取 `identity.workflow.base_version`，`A12`） |
| **6.5. 末尾列表归位（`S4`）** | `tail-lists --json-out` | `—` | `0 LLM` | `1` 书（`[术语表, 参考文献]` → 顶行末尾） | 预览后原子 `apply_batch`（单表 `>1,000` 或合计 `>1,900` 自动拆两批，`>2,000` 上报），仅更新根索引尾部条目 | `apply_batch` `complete=true`、`zt-check --tree` `faults == []`；初始 `term-link -PlanOnly` 必先满足 `ok && complete && cards_refused == 0` 才可条件回链，且**回链发生实际写入后必须重跑 `zt-check --tree`**（`A13`） |

---

## 4. 详细技术设计（`H1`、`H3`–`H6`）

### 4.1 `VariantProfile` 与 `HISTORY_PROFILE` 契约（`_shared/zt_digest_swarm_core.py`）

在 `VariantProfile`（`core.py:38–83`）中新增**三个极简、向后兼容的默认字段**（既有 `ECON_PROFILE` 与 `MATH_PROFILE` 调用零破坏）：

```python
@dataclass(frozen=True)
class VariantProfile:
    variant: str
    prepare_instructions: str
    use_model_map: bool
    skip_forms: tuple[str, ...]
    compiler_docs: Mapping[str, str]
    architect_supplement: str | None
    bridge_profile: str
    link_barrier_layer: str | None
    has_math_stages: bool
    has_post_digest: bool
    direct_formal: bool = False
    single_turn_math_review: bool = False
    concept_mw_6x: bool = False
    group_by: str | None = None          # 新增：history 为 "chapter"，econ/math 为 None
    has_models: bool = True              # 新增：history 为 False，econ/math 为 True
    bundle_small_books: bool = False     # 新增：econ 与 history 为 True（LE4 tm/org/sk），math 为 False
```

| 字段 | `ECON_PROFILE` | `MATH_PROFILE` | `HISTORY_PROFILE` |
|---|---|---|---|
| `variant` | `"econ"` | `"math"` | `"history"` |
| `group_by` | `None` | `None` | `"chapter"` |
| `prepare_instructions` | `"dsh-digest-base.zh.md,dsh-model-fragments.zh.md"` | `"dsh-digest-base.zh.md,dsh-model-cards.zh.md"` | `"dsh-digest-base.zh.md,dsh-history-cards.zh.md"` |
| `use_model_map` | `True`（支持 `--no-model-map` 关闭） | `False` | `False` |
| `skip_forms` | `()` | `("theory",)` | `()` |
| `compiler_docs` | `{}` | `{"BriefDoc": ..., "FillDoc": ..., "ReviewDoc": ...}` | `{}` |
| `architect_supplement` | `None` | `E:\zet\scripts\book-digest\model-architect-math.md` | `None` |
| `bridge_profile` | `"book"` | `"math"` | `"book"` |
| `link_barrier_layer` | `None` | `"theory"` | `None` |
| `has_models` | `True` | `True` | `False` |
| `has_math_stages` | `False` | `True` | `False` |
| `has_post_digest` | `True` | `False` | `False` |
| `bundle_small_books` | `True` | `False` | `True` |

### 4.2 `_shared/zt_digest_swarm_core.py` 逐点改造规范

全部改动严格限定于 `_shared/zt_digest_swarm_core.py` 内部，保证 `zt_econ_swarm.py` 与 `zt_math_swarm.py` 100% 向后兼容：

1. **按 Profile 驱动打包准入（`core.py:647–671`、`5498`、`5591`、`5677`）：**
   - `_layer_bundle_stage(layer, action, variant)`：
     - `action == "start"` 且 `layer == "digest"` 且 `variant in ("math", "history")` → `"step2-digest"`；
     - `action == "apply"` 且 `layer == "terms"` 且 `variant in ("econ", "history")` → `"step1-terms-merge"`。
   - `_validate_output_args`：仅在 `not profile.bundle_small_books` 时对 `step5a-start`/`step5a-finish`/`step5a-notes-finish` 置 `emits_bundles = False`（以及 `variant == "math"` 的 `models-architect-jobs`），消除历史变体接受 `--bundles-out` 却静默不产文件的隐患。
   - 将 `cmd_step5a_start:5498`、`_emit_skeleton_bundles:5591` 和 `cmd_step5a_finish:5677` 中的 `variant == "econ"` / `variant != "econ"` 统一替换为 `profile.bundle_small_books`。

2. **准备命令与复用身份守卫（`core.py:926–1000`、`A12`）：**
   - `_prepare_argv`：当 `profile.group_by` 非空时追加 `["-GroupBy", profile.group_by]`（`preflight --dry-run` 与 `prepare` 共用该函数，确保干跑与应用完全一致）。
   - `_prepared_identity_issue`：
     - 校验 `options.get("group_by") == profile.group_by`（空串按 `None` 处理），防止误复用按小节分组的旧暂存目录。
     - `zt-digest prepare` 将 `base_version` 和 `variant_version` 写入 `manifest.json` 的 `run_contract.contracts`，账本的 `preparation` 记录保存同一契约。`run-report.json` 将两个版本字段写入 `identity.workflow`。
     - 校验已准备账本的 `contracts` 字段与当前 `zt-digest version -Workflows` 的兼容性（对齐 `ledger.rs:793–800` 的 `patch_compatible`：主次版本一致且 `prepared_patch <= tool_patch`，同时检查 `base_version` 与 `variant_version`），在 `prepare` 阶段即快速拒绝旧版 `1.0.x`/`1.1.x` 目录。
   - `_is_layer_excluded:2092`：增补 `if layer in ("models", "explain") and variant == "history": return True`。

3. **第 `2a` 步自适应历史精读打包与 `then` 保留（`core.py:1535–1550`、`2345–2349`、`2494–2516`、`H3`、`A5`、`A6`、`A7`）：**
   - `pack_buckets:1540–1545`：文件权重同时累加 `j.get("files", [])` 与 `[f for sub in (j.get("then") or []) for f in (sub.get("files") or [])]`，修复多段 `then` 任务低估字节权重的问题（`A5`）。
   - `_build_layer_slices_manifest:2345–2349`：当 `job.get("then")` 非空时，在切片条目中保留规范化路径的 `sl["then"]`，杜绝 `--slices-out` 丢失续段日程（`A5`）。
   - `_emit_layer_bundles:2499–2505`：在 `stage == "step2-digest"` 下：
     - `variant == "math"` 保持现有逻辑不变（按 `(book, chapter)` 分组、`max_targets=25_000`）。
     - `variant == "history"` 采用：
       ```python
       _emit_stage_bundles(
           args, _digest_bundle_inputs(jobs), stage=stage,
           max_bundle=4, max_targets=25_000,
           group_key_fn=lambda j: {"book": j["_book"]},
           target_weight_fn=lambda j: j["_source_chars"] or 0,
           solo_if_fn=lambda j: bool(j.get("then")) or j["_source_chars"] is None or j["_source_chars"] > 25_000,
           fallback_jobs_out=fallback,
       )
       ```
     - **已验证回放表现：** `Sijpesteijn`（`16 → 16` 独享）、`Hickey`（`19 → 19` 独享）、`Ugolini`（`13 → 13` 独享）、`Machiavelli`（`105 → 30` 包，单包最多 `4` 组且 `≤25,000` UTF-16 原文字数）。在稀疏重试（如仅剩 `g002` 与 `g004`）时，同书剩余单小节组按输入顺序自然合并（`A7`/`R4`）。
     - **重要契约（`A6`）：** 打包清单的 `turn_count` 统计的是**工作体接收的任务包轮数**（独享多小节章为 `1`，打包单小节短章为 `1..4`），而非原生 `then` 消息数。独享多小节包在 `turn_count == 1` 下完整携带 `len(packet["then"]) == N - 1`（如 Sijpesteijn `g015` 共 15 条消息，含 1 条初始消息和 14 条 `then` 续段），工作体必须按序穷尽全部 `then` 后方可报告完成。

4. **第 `4b-2` 步历史术语卡类型守卫（`core.py:5361–5373`、`A10`）：**
   - 在 `cmd_step4b_start` 写出 `step4b_term_bundles.json` 之前，若 `_profile(args).variant == "history"`，严格校验每个任务均满足 `str(j.get("kind") or "").lower() == "concept"`（缺失或非 `concept` 直接失败退出 `1`）。
   - 历史打包清单使用阶段名 `step4b-term-cards`，设 `max_bundle=1`，工作体前缀为 `tc`。每个概念任务保留原生会话，包括 1 条初始消息及至多 3 条 `then` 续段，每条最多 12 个术语。

5. **第 `6d` 步验收修复（`core.py:6284–6489`、`A3`、`A12`）：**
   - `_read_verify_metrics`：新增读取 `coverage_uncovered = _metric_int(coverage.get("uncovered"))` 与非阻塞观测字段 `coverage_counted_faults = _metric_int((coverage.get("faults") or {}).get("counted"))`。
   - `cmd_verify`：
     - 从 `(rr.get("identity") or {}).get("workflow")` 读取 `base_version`（修复 `core.py:6461` 读取不存在的 `rr["contracts"]["base_version"]` 漏洞，`A12`）。
     - 强制要求 `row["coverage_uncovered"] == 0` 且 `row["coverage_pct"] == 100`（`A3`），保持 `coverage_counted_faults` 为信息性遥测而不阻塞验收（`R3`）。
     - 当 `_profile(args).variant == "history"` 时，额外断言：
       - `(rr.get("identity") or {}).get("variant") == "history"`，
       - `(rr.get("placeholders") or {}).get("status") == "verified"`，
       - `row["models"] == 0` 且 `row["parts"] == 0`（`A12`）。

6. **第 `6.5` 步 `tail-lists` 回链守卫与回链后重检（`core.py:6915–6933`、`A13`）：**
   - 先要求初始 `-PlanOnly` 返回 `zt_ok(rc_tl, j_tl)`，明确给出 `complete is True` 和 `cards_refused == 0`，再检查 `cards_changed`。缺少任一字段即失败。
   - 仅当初次规划干净且 `not _profile(args).has_math_stages and tl_changed is not None and tl_changed > 0` 时，执行 `_zt_term_relink_and_verify(...)`，并在回链写入后**立即重跑 `zt-check --tree <key> --format json`**（要求 `rc == 0 && ok is True && faults == []`），闭环历史变体无第 `7` 步复检的空白。

7. **CLI 解析器洁净度（`core.py:6976–7241`、`H4`）：**
   - 仅在 `profile.has_models` 为 `True` 时注册 `11` 个 `models-*` 子命令（`models-start` .. `models-finish`）。
   - 仅 `history` 的 `layer` 位置参数由 argparse 强制使用 `choices=("terms", "digest", "cards", "link")`。`math` 和 `econ` 保留不限制取值的位置参数解析，以保持向后兼容。现有 `test_zt_math_swarm.py` 要求无效输出参数由 `_validate_output_args` 以退出码 `1` 拒绝。若由 argparse 拒绝，退出码则为 `2`。

### 4.3 极简薄入口（`zt_history_swarm.py`）

`C:\Users\chenx\.gemini\config\skills\zt-history-digest-swarm\scripts\zt_history_swarm.py` 与 `zt_econ_swarm.py`（41 行）对称，且无需任何变体专属子命令：

```python
"""History digest swarm CLI and compatibility exports."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "_shared"))

import zt_digest_swarm_core as _core

HISTORY_PROFILE = _core.HISTORY_PROFILE


def __getattr__(name: str) -> Any:
    return getattr(_core, name)


def __dir__() -> list[str]:
    return sorted(set(globals()) | set(dir(_core)))


def build_parser() -> argparse.ArgumentParser:
    return _core.build_core_parser(HISTORY_PROFILE, __file__, ())


def main() -> int:
    args = build_parser().parse_args()
    return int(args.fn(args))


__all__ = [name for name in __dir__() if not name.startswith("_")]


if __name__ == "__main__":
    sys.exit(main())
```

### 4.4 历史工作体简报规范（`references/worker-briefs.md`）

`/zt-history-digest-swarm` 共有 **12 种独立的工作体角色，各有一份简报**（移除经济专属的模型/事件/实证/Neon/后置通道简报与数学专属简报）：

| 工作体简报 | 命名池 | 共享与历史特化说明 |
|---|---|---|
| `#figure-explain` | `fig-*` | 与经济/数学**完全一致**（`step0_fig_bundles.json` `4 × 8` 图，`read_file` 看图，`SELF-CHECK` 至 `faults: 0`）。 |
| `#terms-explore` | `te-*` | 与经济/数学**一致**（`--slices-out` 严格 `1×` `~30k` 分片，通读区间覆盖规则，调用 `zt_history_swarm.py terms-check --kind explore`），增加历史领域提示：提取官职、制度、税法、社会群体、史料类别与史学概念，不收孤立年代、普通日常词，也不把 `$...$` 中的外文转写当公式。 |
| `#cited-list` | `cl-*` | 与经济/数学**完全一致**（`1×` 条目，按序跑完 `then`，确认末行字面打印 `faults: 0`）。 |
| `#terms-merge` | `tm-*` | 与经济 `LE4` **一致**（全新工作体，`≤4` 小文且 `≤300` 行，`>150` 独享，调用 `zt_history_swarm.py terms-check --kind merge`）。 |
| `#digest` | `di-*` | **历史特化（`H3`、`A2`、`A6`）：** 一次读取 `zettelkasten/SKILL.md`、`asd-ste100-zh/SKILL.md` 与 `shared-prefix.md`（内嵌 `dsh-history-cards.zh.md`：**不写模型/事件/实证卡**，严格区分史料原话、他家观点与作者判断，保留史料名称/年代与时代用语，史学争论建为侧后继）。明确两类包形态：（a）**独享多小节章（`then` 非空）：** 先读 `prompt.md` 将第 1 段写入 `draft.json`，再按序逐段处理全部 `then`（`part-2.md`..`part-N.md`）将新卡追加至 `draft.json` 末尾且不压缩前文，补齐锚点改写后，运行末段 `part-N.md` 里的两条 `SELF-CHECK:`（`group-finish -CheckOnly` 与 `coverage`，校验 `C5`）直至均打印 `faults: 0`；（b）**打包单小节短章（`then` 空，至多 `4×` `≤25k`）：** 每轮处理 1 组并跑通两条 `SELF-CHECK:`。未穷尽全部 `then` 且通过末段双检前绝不回报 `@coordinator [done]`。 |
| `#card-cycle` | `cb-*`、`cbf-*`、`ff-*` | 与经济/数学**一致**，补充 `A9` 提示：历史按章分组常出现 `>40` 卡（最多可达 `~94` 卡 / `9` 段 `then`）的整组复核，必须按序跑完全部 `then`（不可假定上限 4 段），并严禁产出模型/事件/实证类型卡片。 |
| `#step4b-link-cited` | `lc-*` | 与经济/数学**完全一致**（`4×` Link 核验全部 `expected_outputs`；`1×` 引文卡 `4 × 12` `then`）。 |
| `#step4b-term-cards` | `tc-*` | **历史特化（`A10`、`R5`）：** `1×` 概念任务（`4 × 12` `then`）。明令要求：`category` **一律写 `concept`**；**忽略** `term-steps.ps1` 自动附加的数学提升与 `*-self.json` 样板句；**不要**读取 `dsh-term-review-instructions.zh.md`；**不要**写任何 `*-self.json` 审查结论文件；绝不将外文斜体转写或脚注上标（如 `$bakkā'ūn$`、`$^{e}$`）当成数学公式。 |
| `#organize` 与 `#skeleton` | `org-*`、`sk-*` | **与经济 `VM4 + LE4` 一致（`A11`）：** `#organize` 仅对 `[[<CitationKey>]]` 内的普通笔记卡与锚点写 `notes`（无模型/事件卡），完成后等待 `warm_continue_eligible: true` 信号（或遇 `cards-notes` / `>80 KiB` 退休）；`#skeleton` 干跑 `skeleton -Step apply`（历史无模型/事件段，重点保障 `chapters` 索引行与 `argument` 零 R2 故障）。 |
| `#figures` 与 `#bridge` | `fr-*`、`br-*` | 与经济**完全一致**（`fr-*` `4 × ≤80` 卡且严格复制 `F1`/`F2`；`br-*` 只读 `-Profile book` `4 × ≤12` 源卡）。 |

### 4.5 已知引擎层边界（与 Claude Code `zt-history-digest v1.2.1` 一致）

- **章节尾注传递（`F02` / `R2`）：** 如 [`docs/digest-group-boundary-proposal.md`](digest-group-boundary-proposal.md#L64) 所载，`prepare.rs` 仅按首个小节的 `chapter` 挂接尾注且 `ledger.rs` 从 `sections/sNN.md` 拼装提示词（11 部真实历史书的组级 `notes` 均为 `null`）。此为跨三变体的既有 `zt-digest` 引擎边界，非蜂群迁移引入的回归，保持单独追踪而不扩大本次迁移至 Rust。
- **旧版 `1.2.1` 之前的暂存目录（`A12`）：** 磁盘上历史运行（`1.0.26–1.1.10`）存在次版本不兼容及旧版 `link-check` 账本，仅可用作只读测试夹具，不可作为 `1.2.1` 续跑目录。

---

## 5. 实施文件清单与验证计划（`H7`）

### 5.1 拟修改/新建文件清单（获批前暂不实施）

| 层级 | 目标文件 | 变更摘要 |
|---|---|---|
| **共享蜂群引擎** | `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py` | 新增 `HISTORY_PROFILE` 及 `group_by`/`has_models`/`bundle_small_books`；更新 `_layer_bundle_stage`、`_validate_output_args`、`_prepare_argv`、`_prepared_identity_issue`（`group_by` + 蓝图兼容 `A12`）、`pack_buckets` 与 `_build_layer_slices_manifest`（保留 `then` `A5`）、`_emit_layer_bundles`（历史自适应 `step2-digest` `H3`）、`_is_layer_excluded`、`cmd_step4b_start`（历史 `concept` 守卫 `A10`）、`cmd_step5a_*`/`_emit_skeleton_bundles`（`bundle_small_books`）、`cmd_verify`（`identity.workflow.base_version`、`uncovered == 0`、历史零模型断言 `A3`/`A12`）、`cmd_tail_lists`（`A13`）及 `build_core_parser`（`has_models` + 仅历史模式的 `layer` 取值限制）。 |
| **历史蜂群技能** | `C:\Users\chenx\.gemini\config\skills\zt-history-digest-swarm\`（`SKILL.md`、`scripts/zt_history_swarm.py`、`scripts/test_zt_history_swarm.py`、`references/job-map.md`、`references/worker-briefs.md`、`references/quality-and-recovery.md`） | 约 35 行薄 CLI 入口、完整协调器运行手册、12 份独立的历史工作体简报、恢复指南与聚焦单元测试。按 `link-skills` 规范，Antigravity 会原生发现 `C:\Users\chenx\.gemini\config\skills\` 下的实际技能目录，无需在 `skills.json` 中重复注册。 |
| **仓库地图与文档** | `E:\zet\docs\agents\zt-history-digest-swarm-job-map.md`、`E:\zet\docs\agents\digest-job-map.md`、`E:\zet\AGENTS.md`、`E:\zet\docs\wiki\digest-workflows.md` | 补充 `/zt-history-digest-swarm` 重启入口与交叉链接；确保 `wiki.mjs check` 零过期块。 |
| **Rust / PowerShell** | **无（`0` 文件）** | 保持零 Rust、零 PowerShell 迁移边界（`R1`、`R2`、`R5`）。 |

### 5.2 验证计划（`H7`）

1. **既有蜂群零回归：** 更新 `_shared/zt_digest_swarm_core.py` 后完整运行 `test_zt_econ_swarm.py` 与 `test_zt_math_swarm.py`，要求 **100% 通过**。
2. **聚焦历史与共享修复单元测试（`test_zt_history_swarm.py`，`0 LLM`）：**
   - `HISTORY_PROFILE` CLI 洁净度：`models-*` 子命令不存在；`layer` 拒收 `events`/`findings`/`explain`；`preflight --dry-run` 与 `prepare` 生成 `-Variant history -GroupBy chapter -Instructions dsh-digest-base.zh.md,dsh-history-cards.zh.md -NoEventCandidates` 且不含 `-ModelMap`。
   - `_prepared_identity_issue`：拒收 `group_by` 不一致及旧版蓝图不兼容目录（`1.0.26`/`1.1.10` vs `1.2.1`，`A12`）。
   - 第 `2a` 步打包与 `then` 守卫：多小节 `then != []`（如 Sijpesteijn 的 15 条消息夹具，含 1 条初始消息和 14 条 `then` 续段）保持 `1×` 独享（`turn_count == 1`，完整保留 `then`）；单小节短章（马基雅维利形态夹具）按 `≤4×` 且 `≤25,000` UTF-16 字打包；`>25,000` 保持 `1×` 独享；`pack_buckets` 计入 `then[*].files`；`--slices-out` 保留 `then`（`A5`、`A6`）。
   - 第 `4b-2` 步守卫：`step4b-start` 在历史模式下拒收缺失或非 `concept` 的 `kind`，并保持 `concept` 为 `1×`（`A10`）。
   - 第 `5a/5b` 步 `VM4 + LE4`：`step5a-start` 产出 `step5a_org_bundles.json` 与 `swarm-org-worker.json`；`step5a-finish` 对 `≤80 KiB` 且无批注书置 `warm_continue_eligible=True`，对 `>80 KiB`（《论说集》`200,437` 字节夹具）或触发 `cards-notes` 的书置 `False`（`A11`）。
   - 第 `6d` 步 `verify`：读取 `identity.workflow.base_version`（非 `contracts`）；即使 `pct == 100`，只要 `coverage.uncovered > 0` 即失败（`A3`）；`uncovered == 0` 且 `c2 > 0` 时仍通过（`R3`）；若 `identity.variant != "history"`、`placeholders.status != "verified"`、`models > 0` 或 `parts > 0` 则失败（`A12`）。
   - 第 `6.5` 步 `tail-lists`：初始 `-PlanOnly` 若 `complete == false` 或 `cards_refused > 0`（即使 `cards_changed > 0`）立即失败；条件回链后验证再次执行了 `zt-check --tree`（`A13`）。
3. **独立副本盒端到端试点（`D:\zt-test\...`，绝不触碰 `D:\zt`）：**
   - 在独立副本盒（配置 `zt-box.txt`，若测 `0b` 同步隔离 Scholar Archive）上跑通一部短历史著作（或同时覆盖多小节 `then`、插图与跨书桥接的 2–3 章片段），完成 `0a → 6.5` 全流程。
   - 断言 `verify` 退出 `0`（`complete=true, settled=true, models=0, parts=0, uncovered=0, broken_links=0, layer_faults=0, residual=0, term_link_2nd_changed=0`）且 `tail-lists` 退出 `0`（`zt-check --tree` 零故障、`term-link -PlanOnly` 零变更）。

---

## 6. Astra 对抗审查与工程裁定（`F01`–`F15` → `A1`–`A13` / `R1`–`R5`）

**Astra（`gpt-6.3-astra`，`high` 推理强度，标准通道；`ASTRA_SESSION=01a2731a-fdad-70e3-82b1-25b9b05b3ea1`）** 独立审计了 `E:\zet`（`18549341`）、`_shared/zt_digest_swarm_core.py`、`zt-history-digest.blueprint.json`、Rust/PowerShell 源码及全部 11 部真实 `group_by="chapter"` 历史著作产物，只读回放了拟定的 Python 打包与校验逻辑，共报告 **15 项发现（`F01`–`F15`：5 项缺陷、4 项不一致、6 项缺口）**。

我们逐项对照源码与线上已完成蜂群（`rudin1976principles`、`stein2005real`、`mascolell1995microeconomic`、`hickey2012wine`、`machiavelli1883discourses`）完成了代码核验，并依据 [`docs/agents/workflow-principles.md`](agents/workflow-principles.md)（“保持简单……单一结构、不留回退……不要过度构建”）逐项裁定：

### 6.1 裁定汇总

- **采纳（`A1`–`A13`）：** **10 项全额采纳 + 3 项拆分采纳**——涵盖真实 Python 协调器缺陷（`F04`、`F05`-`uncovered`、`F07`、`F14`、`F15`）、遗漏阶段门禁（`F03`、`F10`、`F13`）及真实历史运行契约（`F06`、`F08`、`F09`-文档、`F11`、`F12`-Python/简报），已全部融入上文 `§§0–5`。
- **驳回（`R1`–`R5`）：** **2 项整项驳回（`F01`、`F02`）+ 3 项过度防御/过度设计拆分驳回（`F05`-`counted`、`F09`-拆包代码、`F12`-PS1 改动）**——确保迁移严格保持**零 Rust、零 PowerShell**，并避免对既有干净成书造成误杀。

### 6.2 逐项裁定矩阵（`F01`–`F15`）

| Astra 编号 | Astra 分类 | Astra 发现摘要（标明为 Astra 意见） | 我们的源码核验 | 裁定 | 处置与依据 |
|---|---|---|---|---|---|
| **`F01`** | `BUG` | `group_start`（`ledger.rs:10435–10459`）未把 `part-2.md..part-N.md` 的 SHA-256 记录进 `job["artifacts"]`；建议改 Rust `ledger.rs`。 | 已在 `ledger.rs:10435–10459` 核实。 | **驳回（`R1`）** | 对蜂群迁移属过度防御。`part-N.md` 是由哈希绑定的 `sections/sNN.md` 确定性生成的只读提示文件，工作体仅写 `draft.json`，且 `group-finish` 会校验原文哈希与完整 `coverage`/`zt-check`。不应为假设性的提示文件篡改打破零 Rust 迁移边界。 |
| **`F02`** | `BUG` | 章节尾注仅按首个小节的 `chapter` 挂接（`prepare.rs:1032`）且 `ledger.rs` 未将其送入工作体提示词；建议改 Rust `prepare.rs` + `ledger.rs`。 | 已在 `prepare.rs:1032–1056`、`ledger.rs:10408` 核实；但 `digest-group-boundary-proposal.md:64,118` 已明文暂缓，且 `0/11` 真实历史书存在组级 `notes`。 | **驳回（`R2`）** | 属跨三变体的独立 Rust 特性需求，非蜂群迁移缺陷。在 §4.5 透明记为已知引擎边界，维持零 Rust 范围。 |
| **`F03`** | `GAP` | 第 `2` 步流转从工作体自检直接跳至 `layer cards start`，遗漏了 `check-bom --stage digest` → `layer digest finish`（`gate_complete == true`）提交步骤。 | 已在 `core.py:2525–2535` 核实。 | **采纳（`A1`）** | 在 §3.2 补全强制链条：`layer digest start → 工作体 → check-bom --stage digest → layer digest finish (gate_complete=true) → layer cards start`。 |
| **`F04`** | `BUG` | 多段 `then` 精读任务在写完第 1 段 `draft.json` 后，`cmd_progress` 即报告 `done: 1, pending: 0`。 | 已在 `core.py:1403–1494` 核实。 | **采纳（`A2`）** | 明确 `progress` 对多段精读仅作文件存在遥测，绝不作为完成屏障；仅凭工作体穷尽全部 `then` 并通过末段双 `SELF-CHECK` 后的最终 `[done]` 放行（§3.2、§4.4）。 |
| **`F05`** | `BUG` | `coverage.rs:317` 将 `pct` 四舍五入为整数且 `-Step` 恒退出 0；Astra 建议在 `verify` 同时强制 `uncovered == 0` 与 `faults.counted == 0`。 | 核实了舍入问题，**同时**检查线上完结蜂群：`stein2005real`（`uncovered=0, c2=21`）、`mascolell1995microeconomic`（`uncovered=0, c2=124`）。 | **拆分（`A3` + `R3`）** | **`A3`：** 在 `verify` 强制要求 `coverage.uncovered == 0` 与 `pct == 100`。**`R3`：** 驳回将 `faults.counted == 0` 设为硬阻塞（会误杀线上已通过验收的干净著作，且违背 `worker-briefs.md:239` 多小节 `C2` 规则；保留为观测字段）。 |
| **`F06`** | `INCONSISTENCY` | `-GroupBy chapter` 实际是按章边界分组（仍受 `25k` 截断且先合并 `<1k` 微小节，如 Malleson 第 3 组），并非严格每章一组。 | 已在 `prepare.rs:344–369, 420–451` 核实。 | **采纳（`A4`）** | 统一术语为“按章边界精读组”，并以 `bool(job.get("then"))` 作为唯一权威多段判定（§3.2、§4.2）。 |
| **`F07`** | `BUG` | 通用 `--slices-out` 丢弃 `then`，且 `pack_buckets` 漏计 `then[*].files` 字节（Sijpesteijn `g015` 漏计 `47,103` 字节）。 | 已在 `core.py:1540–1545, 2345–2349` 核实。 | **采纳（`A5`）** | 切片输出保留 `then`、`pack_buckets` 计入 `then[*].files`，并统一以 `step2_digest_bundles.json` 作为执行清单（§4.2）。 |
| **`F08`** | `INCONSISTENCY` | 打包清单 `turn_count` 计量的是任务包轮数（1 条初始消息加 14 条 `then` 续段的独享章为 `1`），而非原生 `then` 消息数。 | 已在 `core.py:1776–1919` 核实；Astra 回放验证 `Sijpesteijn 16→16`、`Machiavelli 105→30`。 | **采纳（`A6`）** | 在 §3.2、§4.2 与 `#digest` 简报（§4.4）明确区分包轮次与包内 `then` 续段。 |
| **`F09`** | `GAP` | 同书打包仅保留输入顺序，稀疏重试（如 `g002` + `g004`）不校验组号连续。 | 已在 `core.py:1856–1895` 核实。 | **拆分（`A7` + `R4`）** | **`A7`：** 文档准确表述为“同书剩余单小节组按输入顺序至多 4 组”。**`R4`：** 驳回新增组号断点拆分代码（稀疏重试合并小任务是正向优化）。 |
| **`F10`** | `GAP` | `0b` `explain-finish` 在 `open > 0` 或 `refused > 0` 时仍返回 `ok: true` 与退出 0；第 `1` 步在 `terms apply` 冻结哈希前必须保留 `terms-check --batch-check --kind explore` 与 `check-bom`。 | 已在 `figure_explain.rs:338–348`、`core.py:3003–3137` 核实。 | **采纳（`A8`）** | 在 §3.2 显式恢复两处门禁（`0b` `open == 0 && refused == 0`；`1a-1` 在 `terms apply` 前批检 + BOM）。 |
| **`F11`** | `INCONSISTENCY` | 第 `4a` 步 `40` 张卡为软目标，Rust 整组保留超长组（11 书中有 10 书超 40 张，Hickey 达 `94` 卡 / `9` 段）。 | 已在 `card.rs:46–53, 664–681` 与 `hickey2012wine/cards/fix-13.md` 核实。 | **采纳（`A9`）** | 明确 `40` 为软打包目标并保留超长整章组；简报要求穷尽全部 `then` 段（§3.2、§4.4）。 |
| **`F12`** | `INCONSISTENCY` | `term-steps.ps1:210–221` 向每个概念任务都附加了 `dsh-term-review-instructions.zh.md`、数学提升句与 `verdicts`；`core.py:5365` 阶段名为 `step4b-term-cards-math`。 | 已在 `term-steps.ps1:210–221`、`core.py:5361–5371` 核实。 | **拆分（`A10` + `R5`）** | **`A10`：** `cmd_step4b_start` 在历史模式下拒收非 `concept` `kind`，历史 `#step4b-term-cards` 简报明确禁止提升与写结论文件（§4.2、§4.4）。**`R5`：** 驳回改动共享 `term-steps.ps1`（`term_cards.rs:1261` 与历史简报已完全覆盖）。 |
| **`F13`** | `GAP` | 第 `5a` 步条件 `cards-notes` 回路与 `step5a-notes-finish` 在真实历史书中实际发生（Borrut 5 条、Kennedy《土地》1 条、Sylla 1 条）并会延后骨架规划。 | 已在 `core.py:5639–5732` 核实。 | **采纳（`A11`）** | 在 §3.2 与 §4.4 完整纳入条件 `cards-notes` → `step5a-notes-finish --keys <受影响书>` → 冷跑骨架重载链路。 |
| **`F14`** | `GAP` | `_prepared_identity_issue` 未校验蓝图版本兼容（误放行被 `1.2.1` 拒绝的 `1.0.26–1.1.10` 旧目录）；`cmd_verify:6461` 读不存在的 `rr["contracts"]["base_version"]` 而非 `rr["identity"]["workflow"]["base_version"]`。 | 已在线上多份 `run-report.json` 实证（均存放在 `identity.workflow.base_version`，无 `contracts` 键）。 | **采纳（`A12`）** | `_prepared_identity_issue` 补齐蓝图兼容与 `group_by` 校验；`cmd_verify` 改读 `identity.workflow.base_version` 并对历史增补 `identity.variant == "history"`、`placeholders.status == "verified"`、`models == 0`、`parts == 0`（§4.2）。 |
| **`F15`** | `GAP` | 第 `6.5` 步 `cmd_tail_lists` 继承了经济自动回链分支（`has_math_stages=False`），先判 `cards_changed > 0` 再判 `complete`/`cards_refused`，且仅在回链*前*运行 `zt-check --tree`。 | 已在 `core.py:6906–6932`、`term_link.rs:346` 核实。 | **采纳（`A13`）** | 先严查 `zt_ok && complete && cards_refused == 0` 再允许条件回链，明确文档化该写入路径，并在回链后补跑 `zt-check --tree`（§3.2、§4.2）。 |

### 6.3 驳回过度设计与过度防御汇总（`R1`–`R5`）

1. **`R1`（驳回 `F01` 的 Rust `part-N.md` 哈希改造）：** `part-2.md..part-N.md` 是从哈希绑定的 `sections/sNN.md` 确定性派生的只读提示文件；工作体只写 `draft.json`，`group-finish` 已核验源小节哈希与完整 `coverage`/`zt-check`。为假设性的提示文件篡改触发 Rust 契约变动、版本升级与全量重编属于过度防御。
2. **`R2`（驳回 `F02` 的 Rust 章节尾注重构）：** 尾注传递是跨所有变体的既有暂缓项（`digest-group-boundary-proposal.md:64,118`），且 `0/11` 真实历史书受影响。把跨变体 Rust 特性塞入历史蜂群迁移违背“不要过度构建”原则。
3. **`R3`（驳回 `F05` 将 `coverage.faults.counted == 0` 设为 `verify` 硬阻塞）：** 增补 `coverage.uncovered == 0`（`A3`）即可彻底消除百分比舍入漏洞；但线上已通过的 `stein2005real`（`c2=21`）与 `mascolell1995microeconomic`（`c2=124`）证明，后续阶段编辑与多小节组会产生非阻塞 `C2` 计数（对应 `worker-briefs.md:239`）。强制 `counted == 0` 会误杀干净成书，保留为观测指标更为准确。
4. **`R4`（驳回 `F09` 在 `step2-digest` 打包器新增组号断点拆包）：** 常规全跑下组号天然连续；稀疏重试时将少量零散单小节组（如 `g002` + `g004`）合入同一工作体（每轮 `1` 组、`≤25k` 字）反而减少碎片开销且不损质量。仅澄清文档措辞（`A7`）即可，无需新增拆包逻辑。
5. **`R5`（驳回 `F12` 改动共享 PowerShell `term-steps.ps1`）：** Rust `term_cards.rs:839,1261,2778` 已强制历史术语全为 `concept`、在提示词写明 `category 一律写 concept` 并拒收 `math` 草稿；Python `cmd_step4b_start`（`A10`）拒收非 `concept` 任务，且历史 `#step4b-term-cards` 简报明令禁止提升与写结论文件。在共享 `term-steps.ps1` 中增加读取 `manifest.json` 的变体分支只增维护面而无实际收益。

---

## 7. 待所有者确认事项

| 编号 | 事项 | 推荐默认方案 | 需所有者确认 |
|---|---|---|---|
| **`O1`** | **批准零 Rust / 零 PowerShell 实施范围（`H1`、`R1`、`R2`、`R5`）** | 严格在 Python（`_shared/zt_digest_swarm_core.py` + `zt_history_swarm.py`）、技能文档与测试内落地 `/zt-history-digest-swarm`；`F01`/`F02` 不纳入本次迁移。 | 确认批准即可进入实施 |
| **`O2`** | **批准第 `2a` 步自适应历史打包规则（`H3`）** | 多小节 `then != []` 与 `>25k` 组严格 `1×` 独享；单小节 `then == []` 短章按同书至多 `4×` 且合计 `≤25,000` UTF-16 原文字数打包（每轮 `1` 组）。 | 确认采用，或选择全量 `2a` 维持 `1×` |
| **`O3`** | **选定独立副本盒试点书目（`H7`）** | 选定一部中短篇历史著作（或含多小节 `then` 的 2–3 章切片，如 `malleson2019fayum` 片段或新待精读历史书）在独立副本盒 `D:\zt-test\...` 上完成首次全流程验收后再接入实盘 `D:\zt`。 | 指定试点书目或授权实施阶段择定 |
