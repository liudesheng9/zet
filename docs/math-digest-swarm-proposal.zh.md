# 提案：基于与 `/zt-econ-digest-swarm` 共享核心构建 `/zt-math-digest-swarm`（含移除 `link-check` 同步对齐）

Owner: Xingtong Chen

| 字段 | 内容 |
|---|---|
| **状态** | 提案（待 Astra 独立审计与负责人审阅；尚未改动生产代码或 `D:\zt` 实库） |
| **日期** | 2026-12-01 |
| **代码基线** | `E:\zet`（`848cd6bb` **+ 本地工作区未提交修改**）、`zt 0.71.0`、`zt-check 0.24.0`、`zt-digest 0.67.0`、`zt-digest-base 5.13.1`、`zt-econ-digest 6.13.1`、`zt-math-digest 5.15.1`、`/zt-econ-digest-swarm` *（`848cd6bb` 早于工作区中的 `0.67.0` 与移除 `link-check` 改动）* |
| **英文版** | [`docs/math-digest-swarm-proposal.md`](math-digest-swarm-proposal.md)（共用决策编号 `M1`–`M7`、审计裁决编号 `A1`–`A26`/`R1`–`R5` 与章节编号 `§0`–`§6`） |
| **关联文档** | [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md)、[`docs/agents/digest-job-map.md`](agents/digest-job-map.md)、[`docs/agents/workflow-principles.md`](agents/workflow-principles.md)、[`docs/remove-link-check-proposal.zh.md`](remove-link-check-proposal.zh.md)、[`docs/math-digest-redesign-proposal.md`](math-digest-redesign-proposal.md)、[`docs/math-digest-p1a-design.md`](math-digest-p1a-design.md)、[`docs/swarm-term-discovery-proposal.zh.md`](swarm-term-discovery-proposal.zh.md) |

---

## 0. 执行摘要

**核心方案：** 将现有的 `zt-math-digest`（v5.15.1，目前为 Claude Code + Haiku/DeepSeek 架构）迁移为 Antigravity 蜂群技能 **`/zt-math-digest-swarm`**（默认工作模型 `gemini-4-hydrogen-high` + 确定性 Python 协调引擎）。两个工作流的**重叠阶段与 `/zt-econ-digest-swarm` 共享完全相同的结构与单一公共 Python 核心引擎**，在两套工作流中同步保持 **`link-check`（第 4c 步）永久移除**（`L1`–`L5`），并清晰挂载数学专属阶段（`math-skeleton`、`math-boundary`、`math-proof`、`math-theory`、`math-check`）。

通过对 `zt_econ_swarm.py`（6,279 行）、`zt-math-digest.blueprint.json`（v5.15.1）、`math-steps.ps1`、`model-steps.ps1` 以及 `tools/zt-digest/src/{ledger,math,prepare,bridge,figure_explain,model/compiler,model/formal}.rs` 的逐行审计，得出三项核心发现：

1. **约 70% 的重叠阶段应共享单一引擎，绝不复制粘贴 6,000 余行代码：** `preflight`、`figure-explain`、`terms`（`#terms-explore` + `#terms-merge` + `terms-check`）、`cited`（`#cited-list`）、`digest` + `cards`、`models`（`3c-1..9`，档案参数化 + 有界就绪波次排空循环）、`step4a`（`cards-book`）、`step4b`（`link`、`cited-cards`、`term-cards`）、`step5a`（`organize`）、`step5b`（`skeleton` + `verify-skeleton`）、`step5c`（`figures`）、`step5d`（`bridge` + `term-link`）、`step6`（`audit`、`finalize`、`cleanup-run`、`verify`）与 `step6.5`（`tail-lists`）全部收归单一共享核心模块（`zt_digest_swarm_core.py`），由静态 `VariantProfile`（`econ` vs. `math`）配合每书冻结在 `run_config.json` 中的 `run_options` 驱动。
2. **`link-check`（第 4c 步）已在当前工作区（`base 5.13.1`、`econ 6.13.1`、`math 5.15.1`、`zt-digest 0.67.0`、`zt_econ_swarm.py`）移除，在 `/zt-math-digest-swarm` 中同样彻底移除：** 在 `zt-digest-base 5.13.0+`（[`docs/remove-link-check-proposal.zh.md`](remove-link-check-proposal.zh.md)）中，`link/gNNN@1`（`settled`）直接连向 `link_barrier_layer(contract)`（数学启用 `theory` 时为 `"theory"`，否则为 `"organize"`），`link` 已加入 `TERM_LINK_WRITERS` 与 `"theory"`/`"organize"` 的 `publication_sources`，`owned_paragraph` 也通过服务端棘轮门禁 `gate::check_proposed` 拦截新增硬故障（同时 `ledger::target`、`is_legacy_link_check` 与 `patch_compatible` 保留对历史运行记录的只读兼容）。因此第 4b 步完成后直接衔接第 5-pre 步（`math-theory`），发布当前有效版本 `theory/book@N` 后再进入 `step5a-start`。
3. **直接照搬 `zt_econ_swarm.py` 跑数学会触发 6 处经济学硬编码接缝以及若干代码审计发现的共享驱动 Bug：**
   - `cmd_prepare` 硬编码 `-Variant econ`、`-ModelMap` 与 `dsh-model-fragments.zh.md`，见到 `ledger.sqlite3` 不校验身份即跳过，且漏传归档路径与章节范围参数（数学要求 `-Variant math`、**不传** `-ModelMap`、`dsh-digest-base.zh.md,dsh-model-cards.zh.md` 且自动 `keep_exercises = true`）。
   - `cmd_models_*` 漏传 `-SkipForms theory` 与全步骤 `-BriefDoc`/`-FillDoc`/`-ReviewDoc`（含 PowerShell `model-steps.ps1`），`#models-architect` 缺少 `model-architect-math.md`，`_batch_live_state`/`_infer_batch_flags` 将无 `推导` 分卡的 `formal` 数学单元误送审，且单次 `--take 64` 无法排空超过 64 个模型的大书或 `3f` 之后遗留的独立 `explain` 单元。
   - `cmd_step5d_bridge_start` 硬编码 `"-Profile", "book"`，而数学必须传 `"-Profile", "math"`（`bridge.rs:509-527` 靠它筛选理论卡 `main_results`/`objects`、定义与 `load >= 2` 单元）。
   - `math-skeleton`（第 0d 步）必须运行在 `terms`/`cited`/`digest` **之前**，以注册 `models/gNNN-uIIII@1` 并在分组任务末尾写入 `本组的数学单元` 与 `本组原文的归属`（`math_writer_note`）。
   - `math-boundary`（第 3e 步）与 `math-proof`（第 3f 步）必须在 `models-finish`（启用 `models` 时 `models/*@1 = done`）**之后**运行，且必须采用诚实的账本门禁与非破坏性断点续跑（避免 `open = total - done - failed` 误判复用与 `boundary-apply` 后覆盖 `state.json`）；`math-theory`（第 5-pre 步）须先验齐第 4b 步三道门禁及全部 `t-*.json` 答案，再发布有效 `theory/book@N`。
   - `math-check`（第 6c-2 步）必须严格插在成功的 `finalize -Step final`（发布终版 `audit/book@N`）**之后**、`cleanup-run -Step settle-empty -Report` **之前**；`verify` 须核验 `math_audit["blocking"] == 0`（`M0`、`M19`、`M21` 及文本含 `"待写"` 的 `M1`）、匹配的 `audit_revision`、禁止缺失指标归零以及全部已启用数学层门禁完备。

### 核心决策汇总（`M1`–`M7`）

| 编号 | 决策项 | 覆盖范围 | 建议方案 |
|---|---|---|---|
| **`M1`** | **共享核心引擎 + 薄变体入口** | `zt_digest_swarm_core.py` + `zt_econ_swarm.py` + `zt_math_swarm.py` | 将全部重叠命令、`ZtBatchSession`、`ps_step`、BOM/JSONL/Lock 防护与波次切片收归单一共享核心，由静态 `VariantProfile` 与冻结在 `run_config.json` 的每书 `run_options` 共同驱动；显式传入 `entrypoint_path` 与规范加引号命令。 |
| **`M2`** | **`link-check`（第 4c 步）移除对齐** | 第 4 步 → 第 5 步衔接 | 确认两套蜂群技能均永久移除 `Step 4c`（`link_barrier_layer`）。数学第 4b 步直接衔接第 5-pre 步（`math-theory`）或第 5a 步（`organize`），保留历史运行只读兼容。 |
| **`M3`** | **经济学专属 vs. 数学专属阶段拆分** | 第 0d、2.5、3a/3b/3d/3e/3f/3g、5-pre、6c-2、7 步 | 从 `math` 移除 `model-map`（2.5）、`events`/`findings`（3a/3b）、`evidence-link`（3d）与 `post-*`（7）；新增 `math-skeleton`（0d）、`math-boundary`（3e）、`math-proof`（3f）、`proof` 后 `explain` 排空（3g）、`math-theory`（5-pre）与 `math-check`（6c-2）。 |
| **`M4`** | **修复变体参数化接缝与共享屏障 Bug** | `prepare`、`check-bom`、`models`、`bridge`、`step4`–`step6`、`verify` | 修复 6 处经济学硬编码 **以及** 审计查明的共享缺陷：隔离归档/章节预检、`figures -Work/-Model`、PS1 `card_locked` 透传、`math_unit` 路由 + >64 排空 + 全步 `compilerDocs`、第 4–6 步 fail-closed 返回码/发布屏障，与精确 `"blocking"` 核验。 |
| **`M5`** | **数学专属步骤保持固定任务范围** | `#math-index`、`#math-notation`、`#math-boundary`、`#math-boundary-review`、`#math-proof`、`#math-theory` | 严守“执行器任务范围不变”原则（`gemini-4-hydrogen-high`）：`index` 每片约 `30k` 软目标、`notation` 每书 1 份、`boundary`/`proof` 每份 `4` 单元、独立上下文复核、`theory` 固定 `chunks(4)`（每份 `1–4` 张理论卡）；绝不下放提交权限。 |
| **`M6`** | **加固复用第 6.5 步 `tail-lists` 与外部技能解耦** | `tail-lists` + 外部技能（`S4`–`S6`） | 收紧 `tail-lists` 无角色 `cited` 后备匹配，确定性将 `[Term, Cited]` 移至顶层尾部（不动 `符号表`）并跑只读确定性后验（`zt-check --tree` + `term-link -PlanOnly` + `math -Step check`）；创意技能保留在蜂群之外。 |
| **`M7`** | **精准单元测试 + 隔离副本盒 Baby Rudin 试点** | 精准夹具单测 + 隔离 `D:\zt-test\...` | 针对真实失败模式补齐单测（`A26`，拒绝 `R1`/`R4`/`R5` 过度防卫测试膨胀），通过后按 `workflow-principles.md` 在隔离副本盒跑 Baby Rudin 第 1–3 章全流程试点。 |

---

## 1. 两套作业地图（Job Map）逐阶段对比

### 1.1 跨工作流结构对比（经济学蜂群 vs. Claude Code 数学 vs. 目标数学蜂群）

| 阶段 | `/zt-econ-digest-swarm`（现行） | `zt-math-digest` v5.15.1（现行 Claude Code / DeepSeek） | `/zt-math-digest-swarm`（目标提案） | 结构归属 |
|---|---|---|---|---|
| **0a. 预检与备份** | `preflight --backup --dry-run`（`0 LLM`） | `args` + `source` + 人工清旗标 | `preflight --backup --dry-run`（`0 LLM`，隐含 `MATH_PROFILE`；支持 `--archive-dir`/`--backup-dir`/章节范围） | **共享相同**（按档案与归档路径参数化） |
| **0b. 插图预解读** | `figure-explain-start` → `#figure-explain`（`8` 图/份）→ `figures -Step explain-finish -Work <w> -Model ...` | `zt-figure-explain`（`8` 图/份） | `figure-explain-start` → `#figure-explain`（`8` 图/份）→ `figures -Step explain-finish -Work <w> -Model gemini-4-hydrogen-high` | **共享相同** *（同步修复 `-Apply` 文档错误 `A6`）* |
| **0c. 预处理准备** | `prepare`（`-Variant econ -ModelMap`，`25k` 软目标 / `3` 节；支持 `--no-model-map`） | `zt-digest prepare -Variant math`（保留习题，`group_extension`） | `prepare`（`-Variant math`，**无** `-ModelMap`，`25k` 软目标 / `3` 节；转发 `-StartHeading`/`-EndHeading`/`-SkipHeadings`；校验身份后复用） | **共享 + 档案参数** |
| **0d. 数学骨架与符号表** | *无* | `zt-math-skeleton`：`index`（`~30k` 软目标）→ 拼接与 `repair` → `skeleton`（`index-apply` + `docs` + `skeleton -Apply` + `ledger math`）→ `notation`（`1`/书）→ `notation-apply` | `math-index-start` → `#math-index`（`~30k` 软目标/片，`index-check`）→ 无条件 `math-index-join`（仅 `repair>0` 派发修复波）→ `math-skeleton-apply`（`0 LLM`）→ `#math-notation`（`1`/书，启用时）→ `math-notation-finish` | **数学专属**（位于第 1 步之前） |
| **1a-1. 术语探索** | `#terms-explore`（`te-*`，严格 `1` 个约 30k 分段/节点，波次 ≤12）→ `terms-check --kind explore` | `terms` 探索器（约 30k 字，1 消息/任务，8/管理器） | **完全相同**（`#terms-explore`，`te-*`，1 分段/节点，波次 ≤12） | **共享相同** |
| **1a-2. 参考文献表读取** | `#cited-list`（`cl-*`，`1` 条目 = `4×60` 行）→ `cited list-finish` | `cited` 列表（`4×60` 行，4 消息/对话） | **完全相同**（`#cited-list`，`cl-*`，与 `1a-1` 并行于 `1b` 之前） | **共享相同** *（保留蜂群并行调度 `R3`）* |
| **1b. 术语合并** | `#terms-merge`（`tm-*`，`1` 书/全新节点）→ `terms-check --kind merge` → `layer terms finish` | `terms-merge`（每书 1 个全新对话） | **完全相同**（`#terms-merge`，`tm-*`，1 书/全新节点） | **共享相同** |
| **2a. 核心阅读笔记** | `#digest`（`dg-*`，`1` 组 `~25k` 软目标 / `≤3` 节，`-ModelMap` 下输出 `model_fragments`）→ `group-finish` + `coverage` | `digest`（`1` 组/消息；`shared-prefix.md` + `math_writer_note`（`本组的数学单元` + `本组原文的归属`）；`group_finish` 禁写 `type:model` 与 `C6`；写章节习题） | **同一调度器**（`#digest`，`dg-*`，`--workers == total_groups` 保证 `1` 组/节点；数学冻结 `shared-prefix.md` + `math_writer_note` 归属块、`C6`、章节习题） | **共享 + 档案内容** |
| **2b. 组级离线卡检** | `layer cards start`（`0 LLM`） | `zt-cards-layer`（`cards/gNNN@1`） | `layer cards start`（`0 LLM`，进第 3 步前校验 `_finish_gate_ok`） | **共享相同** |
| **2.5. 编译前 `model-map`** | `model-map-packet` → `1` 次 **`gemini-4-neon-medium`** / 书 → `model-map-apply` | *无*（第 0d 步 `math-skeleton` 已预分配全部规范单元头） | *无* | **经济学专属** |
| **3a. 事件层** | `events`（`3` 组/份） | *无*（`noEventCandidates: true`） | *无* | **经济学专属** |
| **3b. 实证发现层** | `findings`（`3` 组/份，`≤16` 候选） | *无* | *无* | **经济学专属** |
| **3c. 模型层 + 解读** | `3c-1..9`：brief → 书级 architect（`formal-v2` + `empirical`）→ fill → derive → 独立 reviewer（经济学 `≤12` 卡）→ split → close（≤3）→ explain（`-Batch`）→ `models-finish --strict-head-r2` | `models` + `explain`：`model-steps.ps1` 传 `-SkipForms theory`、全步转发 `-BriefDoc`/`-FillDoc`/`-ReviewDoc`、`model-architect-math.md`、以 `form != ""` 识别 `math_unit`、`推导` 用 `-IndependentReview` | **完全相同的状态机（`3c-1..9`）** + **有界排空循环（>64 模型）** + 全步 `compilerDocs` + 修复 `math_unit` 路由（`needs_review = has_derive`；每复核任务涵盖该单元全部 `推导` 目标）→ 先结清 `models/*@1` 再进 `3e` | **共享 + 档案参数** |
| **3d. 证据关联** | `evidence-link`（`0 LLM`） | *无* | *无* | **经济学专属** |
| **3e. 数学边界** | *无* | `zt-math-boundary`（`4` 单元/份写 → 创建分卡并对补写项做 `boundary-review-check` → 删错并结算；`layer-state`/`settle`） | `math-boundary-start`（启用 `models` 时校验 `models/*@1`；`apply`–`settle` 间非破坏续跑）→ `#math-boundary`（`4` 单元/份）→ `math-boundary-apply` → `#math-boundary-review`（独立上下文，`boundary-review-check`）→ `math-boundary-settle`（`0 LLM`） | **数学专属**（在 `3c` 之后） |
| **3f. 数学证明复核** | *无* | `zt-math-proof`（`4` 正式结果/份复核并跑 `proof-check` → 被拒丢链修 1 轮 `proof-repair` → `proof-apply` 结算） | `math-proof-start`（诚实账本门禁续跑）→ `#math-proof`（独立上下文，`4` 结果/份，`proof-check`）→ `math-proof-repair` → 若 `repair>0` 修 1 轮 → `math-proof-apply`（`0 LLM`） | **数学专属**（在 `3e` 之后） |
| **3g. 证明后残余解读排空** | *（在 `3c` 内完成）* | `zt-explain`（在 `zt-math-digest.js` 中排在 `math-proof` 之后） | 若 `3f` 后仍有待办独立 `explain` 单元，在 `4a` 前执行 `models-explain-drain` | **共享机制 / 条件时序** |
| **4a. 全书卡片循环** | `cards-book`（`≤40` 卡，分 `≤12` 卡 `then` 段；`16` 卡孤卡包；修卡 `8`/份） | `zt-cards-book`（`40` 卡/份，`12`/段，`16` 卡孤卡包；修卡 `8`/份；单元缺陷回流单元负责人） | **完全相同**（`step4a-start/apply/finish`，严格校验返回码与 `quality_complete=true`） | **共享相同** |
| **4b-1a. 跨组链接** | `prepare-link`（`0 LLM`）+ `link`（`≤3` 组 / `≤30` 缺口，`link-prefix.md`） | `prepare-link` + `link`（`≤3` 组 / `≤30` 缺口，`ledger.rs:12611` 自动用 `math-link-prefix.md`） | **完全相同**（单次 `step4b-start`、`step4b-finish --only link`，自动选 `math-link-prefix.md`） | **共享相同** |
| **4b-1b. 引用文献卡** | `cited-cards`（`4×12` = `48` 篇/份） | `cited-cards`（`4×12` = `48` 篇/份） | **完全相同**（单次 `step4b-start`、`step4b-finish --only cited`） | **共享相同** |
| **4b-2. 术语卡** | `term-cards`（概念 `4×12`；数学 `2` 词 + 自审）+ 1 轮重试 | `term-cards`（概念 `4×12`；数学 `2` 词 + 自审）+ 1 轮重试 | **完全相同**（单次 `step4b-start`、`step4b-finish --only term-cards --retry`）*（预留未来 §3.4 精简词条入口）* | **共享相同** |
| **4c. `link-check`** | **已永久移除**（[`remove-link-check-proposal.zh.md`](remove-link-check-proposal.zh.md)） | **已永久移除**（`zt-math-digest 5.15.0`、`zt-digest-base 5.13.0`） | **永久移除**（`link_barrier_layer(contract)` 直连 `5-pre math-theory` 或 `5a`） | **移除对齐（`L1`–`L5`）** |
| **5-pre. 数学理论卡** | *无* | `zt-math-theory`（`chunks(4)` = 每份 1–4 张理论卡 → `theory-apply` → `finalize -Step stage -Layer theory`） | `math-theory-start`（先校验 4b 全部三门禁！）→ `#math-theory`（`chunks(4)`）→ `math-theory-finish`（先验齐 `t-*.json` 覆盖完整性 → `theory-apply` → 发布当前有效 `theory/book@N`） | **数学专属**（介于 4b 与 5a 之间） |
| **5a. 整理决策** | `step5a-start`（校验 4b + `organize-survey`）→ `#organize` → `step5a-finish`（+ `cards-notes`） | `zt-organize`：survey → Opus 决策 → apply + 笔记循环 + `publish organize` | **完全相同**（`step5a-start` 校验 4b 与有效 `theory/book@N` → `organize-survey` → `#organize` → `step5a-finish` 延续晚到 skeleton 任务与发布校验） | **共享相同**（叠加 `theory` 门禁） |
| **5b. 结构卡与索引** | `#skeleton`（`sk-*`）→ `verify-skeleton`（`≤31` 字）→ `step5b-finish` | `zt-digest skeleton` + `publish skeleton` | **完全相同**（严格检查 `publish skeleton` 返回码） | **共享相同** |
| **5c. 附图挂载** | `#figures`（`fr-*`，`≤80` 卡/份）→ `step5c-finish`（全批书目屏障） | `zt-figures`（`≤80` 卡/份）+ `publish figures` | **完全相同**（全批书目屏障） | **共享相同** |
| **5d-1. 跨书 Bridge** | `step5d-bridge-start`（`-Profile book`，`60×5`，`12`/份）→ `#bridge` → `step5d-bridge-apply` | `zt-bridge`（`profile: "math"`，`60×5`，`12` 源卡/份） | **完全相同**，传入 `-Profile math`（`partial`/发布失败 fail-closed 且保留全批名单） | **共享 + 档案参数** |
| **5d-2. 术语链接** | `step5d-term-link`（`0 LLM`，幂等 `2nd == 0`） | `zt-term-link`（`0 LLM`，幂等） | **完全相同**（先验全批 Bridge 均已发布） | **共享相同** |
| **6a–6b. 审计与定稿修卡** | `step6-plan` → 条件 `#card-cycle`（`ff-*`，`8`/份）→ `step6-fix-apply` → `step6-fix-scope` | `audit` → `finalize`（`plan` → 修卡 → `scope`/`refresh`/term-link） | **完全相同**（全步 fail-closed 返回码；显式暴露 `fix`/`conflict`/`unresolved`/`no_fix`） | **共享相同** |
| **6c-1. 终版审计提交** | `finalize -Step final`（位于 `step6-finish`） | `finalize -Step final` | `finalize -Step final`（位于 `step6-finish`；仅完全成功才往下流转） | **共享相同** |
| **6c-2. 数学专项检查** | *无* | `zt-math-check`：`math-steps.ps1 -Step check`（M1–M21，已结算则重开并绑定 `audit/book@N`） | `math-check`（`0 LLM`，在 `step6-finish` 内于 `finalize` 与 `cleanup-run` 之间只跑一次） | **数学专属** |
| **6c-3. 清理与运行报告** | `cleanup-run -Step settle-empty -Report` | `zt-dsh-cleanup` + `zt-digest-report` | `cleanup-run -Step settle-empty -Report`（仅在 `finalize` 与 `math-check` 均成功后执行） | **共享相同**（排在 `6c-2` 之后） |
| **6d. 全批次终验门禁** | `verify`（`0 LLM`） | `run-report` + `math-audit` | `verify`（`0 LLM`：共享门禁禁止缺失指标归零 **外加** `blocking == 0`、匹配 `audit_revision` 与数学层门禁） | **共享 + 档案参数** |
| **6.5. 尾部列表归位（`S4`）** | `tail-lists`（`0 LLM`，`术语表` + `参考文献` 移至顶层尾部） | *手工 / `zt-literature-organize`* | `tail-lists`（`0 LLM`，收紧 `cited` 标题/角色校验 + 写后确定性跑 `zt-check --tree`、`term-link -PlanOnly` 与只读 `math -Step check`） | **共享相同**（+ 只读 `math` 后验） |
| **7. 消化后模型精修** | `post-triage`、`post-hygiene`、`post-import`、`post-dialogue`、`post-report`（`S2`/`S3`/`S7`） | *无*（`math-digest-redesign-proposal.md` §6.4 要求首版即结构干净） | *无*（`zt-literature-organize`、`zt-model-illustrate`、`zt-term-sync` 保持独立外部技能） | **经济学专属** |

---

### 1.2 参考作业地图 A：现行 `/zt-econ-digest-swarm`（基线摘要）

完整细节见 [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md)：
- **第 0 步：** `0a` 预检备份（`0 LLM`），`0b` `#figure-explain`（`gemini-4-hydrogen-high`，`8` 图/份；文档需同步修正 CLI 为 `-Work <w> -Model <m>` 而非 `-Apply`），`0c` `prepare -Variant econ`（默认 `-ModelMap`，支持 `--no-model-map`，`0 LLM`）。
- **第 1 步：** `1a-1` `#terms-explore`（`1` 个约 30k 分段/节点，波次 ≤12），`1a-2` `#cited-list`（`1` 条目 = `4×60` 行），`1b` `#terms-merge`（`1` 书/全新节点）。
- **第 2 步：** `2a` `#digest`（`1` 组约 25k 软目标 / ≤3 节），`2b` `cards start`（`0 LLM`）。
- **第 2.5 步：** `#model-map`（**`gemini-4-neon-medium`**，每书 `1` 次）→ `model-map-apply`（`0 LLM`）。
- **第 3 步：** `3a` `events`（`3` 组/份），`3b` `findings`（`3` 组/份 ≤16 候选），`3c-1..9`（`#models-brief` → `#models-architect` → `#models-writer` fill/derive → 独立 `#models-reviewer` ≤12 卡/份 → `#models-writer` split/close/explain → `models-finish --strict-head-r2`），`3d` `evidence-link`（`0 LLM`，`cmd_evidence_link` 位于 `zt_econ_swarm.py:3124`）。
- **第 4 步：** `4a` `#card-cycle`（`≤40` 卡，每段 `≤12` 卡；`16` 卡孤卡包；修卡 `8`/份），`4b-1a` `link`（`≤3` 组 / `≤30` 缺口），`4b-1b` `cited-cards`（`4×12`），`4b-2` `term-cards`（概念 `4×12`、数学 `2` + 重试）。*（第 4c 步 `link-check` 已永久移除。）*
- **第 5 步：** `5a-0` `step5a-start`（`0 LLM`），`5a` `#organize`（`1` 书），`5b` `#skeleton`（`1` 书，≤31 字），`5c` `#figures`（`≤80` 卡/份，全批屏障），`5d-1` `#bridge`（`-Profile book`，`12` 源卡/份，全批屏障），`5d-2` `term-link`（`0 LLM`，`second_cards_changed == 0`）。
- **第 6 步与第 6.5 步：** `6a` `step6-plan`（`0 LLM`），`6b` 条件 `#card-cycle`（`8`/份），`6c` `step6-finish`（`0 LLM`），`6d` `verify`（`0 LLM`），`6.5` `tail-lists`（`0 LLM`）。
- **第 7 步（`S2`/`S3`/`S7`）：** `7a` `post-triage`（`0 LLM`），`7b-fallback` `#post-hygiene`，`7b` `#post-import`，`7c` `#post-dialogue`（`12` 对/消息 + 协调者复核），`7d` `post-report`（`0 LLM`）。

---

### 1.3 目标作业地图 B：拟建 `/zt-math-digest-swarm`（完整分步作业地图）

#### 模型角色与推理强度策略（`math`）

| 角色 | Antigravity 模型 ID | 显示名称与推理强度 | 职责边界 |
|---|---|---|---|
| **协调者（Coordinator）** | 当前会话模型 | 协调者会话 | 运行 `zt_math_swarm.py`（底层调用共享核心 `zt_digest_swarm_core.py` + `ZtBatchSession`），维护波次清单与 `plan.json`，串行执行全部 `0 LLM` 步骤及账本/档案提交。绝不下放 `apply`/`publish`/`settle`/`finish-batch` 给工作节点。 |
| **批量执行器（Workers）** | `gemini-4-hydrogen-high` | **Gemini 4 Hydrogen (High)** | 承担第 `0b`、`0d`（`math-index`、`math-notation`）、`1`、`2`、`3c-1..8`、`3e`（`math-boundary`、`math-boundary-review`）、`3f`（`math-proof`）、`3g`（残余 `explain`，若有）、`4a/4b`、`5-pre`（`math-theory`）、`5a/5b/5c/5d` 与 `6b` 全部并行认知任务。 |
| **确定性引擎步骤** | `— (0 LLM)` | 无模型 | `preflight`、`prepare (-Variant math)`、`math-skeleton`（`index-apply` + `docs` + `skeleton -Apply` + `ledger math`）、`math-notation-finish`、`cards start`、`math-boundary-apply/settle`、`math-proof-repair/apply`、`math-theory-finish`、`term-link`、`step6-plan`、`math-check`、`cleanup-run`、`verify`、`tail-lists`。 |
| **外部独立技能（`S4`–`S6`）** | 蜂群之外 | Neon / Opus（外部） | 创意性 `zt-literature-organize`、`zt-model-illustrate`（参数化 SVG 绘图）与 `zt-term-sync`。 |

#### 完整分阶段作业表（`/zt-math-digest-swarm`）

| 步骤 / 阶段 | 引擎命令（`zt_math_swarm.py` / 共享核心） | 节点简报与命名 | 模型与强度 | 单任务覆盖范围 | 执行模式与固定节点边界 | 自查 / 门禁与字数/份量设置来源 |
|---|---|---|---|---|---|---|
| **0a. 预检与备份** | `preflight --backup --dry-run` *（绑定隔离归档与备份路径；支持章节范围）* | `—` | `0 LLM` | 整批清单 | 在绑定归档上执行 SQLite `VACUUM INTO` + `PRAGMA integrity_check` + `prepare -Variant math` 预演（保留习题） | 校验 `zt_up`、`integrity_ok`、`pwsh_ok`、`backup["ok"]`、新跑要求 `existing_trees == []` 及章节分组一致 |
| **0b. 插图预解读** | `figure-explain-start` → `zt-digest figures -Step explain-finish -Work <work> -Model gemini-4-hydrogen-high` | `#figure-explain`（`fig-1..N`） | `gemini-4-hydrogen-high` | 每份 **8 张图** | 单轮任务（`read_file` 读图写 JSON） | `SELF-CHECK:` 到 `faults: 0`；`explain-finish` 要求 `ok=true, open=0, refused=0`（`IMAGES_PER_JOB=8`） |
| **0c. 预处理准备（`-Variant math`）** | `prepare` *（隐含 `MATH_PROFILE`；转发 `-StartHeading`/`-EndHeading`/`-SkipHeadings`）* | `—` | `0 LLM` | 每书 1 次调用 | 确定性切分（`-Variant math`、**无** `-ModelMap`、`keep_exercises=true`、`group_extension`）；复用现有 `ledger.sqlite3` 前校验身份 | 要求 `ok=true, groups > 0`（`--max-chars 25000` 软目标、`--max-units 3`、`MaxAttempts=3`、`DshRunCap=1200`） |
| **0d-1. 数学对象提取（`math-index`）** | `math-index-start --slices-out` → `check-bom --stage math-index` → 无条件 `math-index-join` *（仅 `repair>0` 派修复波）* | `#math-index`（`mi-1..N`，修复 `mir-*`） | `gemini-4-hydrogen-high` | **1 个分段切片**（约 `30,000` 字软目标，不可分割整组允许超出） | **严格 1 片/独立节点**（Schema 2 片段，认领每段原文）；拼接后写 `repair.json`，仅 `repair>0` 派 1 轮修复 | `SELF-CHECK: zt-digest math -Step index-check -Staging <out> -Job <id>` 到 `faults: 0`（`-IndexChars 30000`，`math.rs:528, 896`） |
| **0d-2. 骨架建卡与注册（`math-skeleton`）** | `math-skeleton-apply`（`math-steps.ps1 -Step skeleton`，透传 Lock） | `—` | `0 LLM` | 每书 1 次调用 | 串行执行 `index-apply` → `docs`（`math-prefix.md`、`math-link-prefix.md`、`math/*.zh.md`）→ `skeleton -Apply` → 结算 `math-index`/`math-docs`/`math-skeleton` → `ledger math -Layer models` | 要求 `ok=true`、`settle_refused == 0`、`skeleton_units > 0`、`models/*@1` 已注册；遇到类型化 Lock 返回退出码 `2` |
| **0d-3. 全书符号表（`math-notation`，启用时）** | `math-notation-start` → `check-bom --stage math-notation` → `math-notation-finish` | `#math-notation`（`mn-<key>`） | `gemini-4-hydrogen-high` | **1 本书**（`notation/job.md` → `notation/out/notation.json`，≤80 符号） | 单轮任务（`<key>/1`）；0 符号写 `card: null`（`enabled-empty` 结算）；区分 `disabled` / `enabled-empty` / `enabled-failed` | `math-steps.ps1 -Step notation-apply` 结算 `notation/book@1`（`MaxSymbols=80`，`ledger.rs:3094`） |
| **1a-1. 术语探索** | `layer terms start --slices-out --max-concurrent 12` → `terms-check --batch-check --kind explore` → `check-bom --stage terms` | `#terms-explore`（`te-1..N`） | `gemini-4-hydrogen-high` | **1 个探索分段**（约 `30,000` UTF-16 字符） | **与经济学完全相同：** 严格 1 片/独立节点，每波 ≤12 | `terms-check --kind explore`（`faults: 0`）；`terms-check --batch-check`（`-ExploreChars 30000`） |
| **1a-2. 参考文献表读取** | `cited list` → `cited list-finish` | `#cited-list`（`cl-1..M`） | `gemini-4-hydrogen-high` | **1 条 `cited` 任务**（`4 × ≤60` 行 / `≤12,000` 字） | **与经济学完全相同：** 独立 `cl-*` 池与 `1a-1` 并行（`R3`） | 验证末行 `faults: 0`；`list-finish` 要求 `unit == "done"` |
| **1b. 术语合并** | `layer terms apply --slices-out` → `terms-check --batch-check --kind merge` → `check-bom --stage terms` → `layer terms finish` | `#terms-merge`（`tm-1..K`） | `gemini-4-hydrogen-high` | **1 本书的 `terms-merge` 任务** | **与经济学完全相同：** 严格 1 书/全新节点 | `terms-check --kind merge`（`faults: 0`）；`terms finish` 要求 `ok=true, gate_complete=true` |
| **2a. 核心阅读笔记** | `layer digest start --workers <total_groups> --buckets-out` → `check-bom --stage digest` *（扫 `group-jobs/**/draft.json`）* → `layer digest finish` | `#digest`（`dg-1..N`） | `gemini-4-hydrogen-high` | **1 个摘要分组**（约 `25,000` 软目标，`≤3` 节） | **同一驱动**（`--workers == total_groups` 即 `1` 组/节点）；数学分组冻结 `shared-prefix.md`（`dsh-model-cards.zh.md`）+ `math_writer_note`（`本组的数学单元`、`本组原文的归属`）+ 习题；`group_finish` 禁写 `type:model` 与 `C6` | `group-finish -CheckOnly` 与 `coverage` 双重 `faults: 0`；`digest finish` 要求 `gate_complete=true` |
| **2b. 组级离线卡检** | `layer cards start` | `—` | `0 LLM` | 每组离线校验 | **与经济学完全相同**（校验 `_finish_gate_ok` 后才进第 3 步） | 要求 `cards` `gate_complete: true` |
| **3c-1..9. 数学单元编译与解读** | **有界排空循环**（`models-start -SkipForms theory` → `models-architect-jobs`（`model-architect-math.md`）→ `models-fill` → `models-derive` → `models-review` → `models-split` → `models-close` → `models-explain`/`apply` → 下一批）→ `models-finish --strict-head-r2` | `#models-brief`（`mb-*`）、`#models-architect`（`ma-*`）、`#models-writer`（`mw-*`/`md-*`）、`#models-reviewer`（`mr-*`） | `gemini-4-hydrogen-high` | `brief`/`fill`/`derive`/`split`/`close`/`explain`：**1 单元**；`architect`：**1 书**；`review`：**单数学单元全部 `推导` 目标**（`all_targets.len().max(1)`） | **完全相同的波次状态机** + 全步 `compilerDocs`（含 PS1）+ `math_unit` 路由（`needs_review = has_derive`，哪怕 `plan.level == "formal"`）；有界循环支持 `>64` 模型且绝不盲目 `reclaim` | `validate`（`faults: 0`）；`CHECK:`/`SELF-CHECK:`（`faults: 0`）；`review-audit` + `split -StrictAudit`；先结清 `models/*@1` 再进 `3e` |
| **3e. 数学边界（启用时）** | `math-boundary-start`（启用 `models` 时校验 `models/*@1`；`apply`–`settle` 间非破坏续跑）→ `math-boundary-apply` → `math-boundary-settle` | `#math-boundary`（`bd-1..N`）、`#math-boundary-review`（`bdr-1..M`） | `gemini-4-hydrogen-high` | 写任务 **4 单元/份**；复核 **1 批补写分卡/份** | 单轮写出（`4` 单元/份）→ 创建分卡并派发独立上下文 `#math-boundary-review` 核对补写项 → 删错并结算 `boundary/*@1` | 诚实账本门禁检查（`open==0 && failed==0 && ready==0`）；复核跑 `boundary-review-check` 到 `faults: 0`；`settle`（`-UnitsPerJob 4`） |
| **3f. 数学证明复核（启用时）** | `math-proof-start`（诚实账本门禁续跑）→ `math-proof-repair` → `math-proof-apply` | `#math-proof`（`mp-1..N`，修复 `mpr-*`） | `gemini-4-hydrogen-high` | 每份 **4 个正式结果** | 独立上下文逐条对照原文复核主卡 + `证明` + `结论` → 对丢链退回项跑 1 轮修复波 → `proof-apply` 与结算 `proof/*@1` | 复核员跑 `zt-digest math -Step proof-check` 到 `faults: 0`；区分 `refused`、`settle_refused`、`unmet`（`-UnitsPerJob 4`） |
| **3g. 证明后残余解读排空（若有）** | `models-explain-drain`（排空 `3f` 后仍未结算的独立 `explain` 单元） | `#models-writer`（`me-*`，若有） | `gemini-4-hydrogen-high` | **1 个解读单元** | 按 `zt-math-digest.js` / `framework-harness.mjs` 在 `3f` 后、`4a` 前兜底排空 `explain` | 确认进 `4a` 前 `explain` 门禁完成 |
| **4a. 全书卡片循环** | `step4a-start` → `step4a-apply` → `step4a-finish` *（严格返回码 + `quality_complete`）* | `#card-cycle`（`cb-*`，修卡 `cbf-*`） | `gemini-4-hydrogen-high` | `≤40` 卡分 `12` 卡 `then` 段；`16` 卡孤卡包；修卡 `8`/份 | **与经济学完全相同**（单元缺陷回流单元负责人，严格 fail-closed 返回码） | 末段 `SELF-CHECK:` 到 `faults: 0`；`quality_complete=true` |
| **4b-1a. 跨组链接** | `step4b-start`（`prepare-link` + `layer link start`，严格返回码）→ `step4b-finish --only link` | `#step4b-link-cited`（`lc-*`） | `gemini-4-hydrogen-high` | `≤3` 组或 `≤30` 缺口 | **与经济学完全相同**（`ledger.rs:12611` 自动用 `math-link-prefix.md`） | `SELF-CHECK:` 到 `faults: 0`；`gate_complete=true`；服务端 `owned_paragraph` R22 棘轮门禁 |
| **4b-1b. 引用文献卡** | *（由 `step4b-start` 规划）* → `step4b-finish --only cited` | `#step4b-link-cited`（`lc-*`） | `gemini-4-hydrogen-high` | `48` 篇引用（`4 × 12`） | **与经济学完全相同** | `SELF-CHECK:` 到 `faults: 0`；`book == "done"` |
| **4b-2. 术语卡** | *（由 `step4b-start` 规划）* → `step4b-finish --only term-cards --retry` | `#step4b-term-cards`（`tc-*`） | `gemini-4-hydrogen-high` | 概念 `4×12`；数学 `2`（+ 自审） | **与经济学完全相同** + 1 轮重试 | `SELF-CHECK:` 到 `faults: 0` + 裁决文件；`book == "done"` |
| **5-pre. 数学理论卡（启用时）** | `math-theory-start`（先校验 4b 全部三门禁！）→ `check-bom --stage math-theory` → `math-theory-finish` | `#math-theory`（`mt-1..N`） | `gemini-4-hydrogen-high` | 每份 **1–4 张理论卡**（固定 `chunks(4)`） | 单轮任务 → 先验明精确 `t-*.json` 全覆盖（禁静默漏答写卡）→ `theory-apply` → 发布当前有效 `theory/book@N` | 先验 4b 门禁；发布有效 `theory/book@N`（`math.rs:2347, 2389`） |
| **5a. 整理决策** | `step5a-start`（验 4b + 有效 `theory/book@N` → `organize-survey`）→ `check-bom` → `step5a-finish`（+ `notes`，转传晚到 skeleton 任务） | `#organize`（`org-*`）、`#card-cycle` | `gemini-4-hydrogen-high` | **1 本书** | **与经济学完全相同**（外加有效 `theory/book@N` 前置门禁与晚到 skeleton 传递） | BOM 检查 + `organize-apply` + `publish organize` |
| **5b. 结构卡与索引** | `verify-skeleton` → `step5b-finish` *（检查 `publish skeleton` 返回码）* | `#skeleton`（`sk-*`） | `gemini-4-hydrogen-high` | **1 本书** | **与经济学完全相同**（每条摘要 ≤31 字） | `skeleton -Step apply` 预演 + `verify-skeleton` + `publish skeleton` 返回码 |
| **5c. 附图挂载** | （由 `5b-finish` 规划）→ `step5c-finish` | `#figures`（`fr-*`） | `gemini-4-hydrogen-high` | 每份 `≤80` 卡 | **与经济学完全相同**（全批书目屏障） | `SELF-CHECK:` 到 `faults: 0`；`publish figures` |
| **5d-1. 跨书 Bridge** | `step5d-bridge-start`（`-Profile math`）→ `step5d-bridge-apply` *（partial/发布 fail-closed 且保留全批）* | `#bridge`（`br-*`） | `gemini-4-hydrogen-high` | 每份 `12` 源卡（`60×5`） | **与经济学完全相同**，传入 `-Profile math` | `SELF-CHECK:` 到 `faults: 0`；`bridge-apply -Accept all` + 发布返回码 |
| **5d-2. 术语链接** | `step5d-term-link` | `—` | `0 LLM` | 每书 1 次（全批 Bridge 完成后） | **与经济学完全相同**（先验全批 Bridge 均已发布） | `second_cards_changed == 0` |
| **6a–6b. 审计与定稿修卡** | `step6-plan` → 条件 `#card-cycle`（`ff-*`）→ `step6-fix-apply` → `step6-fix-scope` *（全步严格返回码）* | `#card-cycle`（`ff-*`） | `gemini-4-hydrogen-high` | `8` 张有故障卡/份 | **与经济学完全相同**（显式区分 `fix`/`conflict`/`unresolved`/`no_fix`） | `SELF-CHECK:` 到 `faults: 0`；严格返回码 |
| **6c. 终版提交顺序（`finalize` → `math-check` → `cleanup-run`）** | 公共命令 `step6-finish` *（成功执行 `finalize -Step final` → 单次 `math-steps.ps1 -Step check` → `cleanup-run -Step settle-empty -Report`）* | `—` | `0 LLM` | 整批 / 每书 `math-check` | fail-closed 顺序：`math-check` 严禁在 `finalize` 失败时运行，亦严禁重复调用重开 `math-check/book@1` | 终版 `audit/book@N` + `math-check/book@1 == done`（`math-audit.json`）+ `run-report.json` |
| **6d. 全批次终验门禁** | `verify` | `—` | `0 LLM` | 整批 + 绑定归档库 | 确定性端到端门禁 | 共享门禁禁止缺失指标归零 + `math_audit["blocking"] == 0`（`M0, M19, M21, M1 含 待写`）+ 匹配 `audit_revision` + 已启用数学层门禁 |
| **6.5. 尾部列表归位（`S4`）** | `tail-lists` | `—` | `0 LLM` | 1 本书（`术语表`、`参考文献` 移至顶层尾部） | **与经济学完全相同** + 收紧 `cited` 标题/角色守卫（`R4`：不重跑重型第 6 步）+ 写后确定性校验 | `apply_batch` `complete=true`、`broken_links==0`、`term-link -PlanOnly` `cards_changed==0`、只读 `math -Step check` `blocking==0`、两批间中断恢复 |

---

## 2. 重叠阶段完全同构设计（`M1` & `M2`）

### 2.1 共享核心引擎架构（`zt_digest_swarm_core.py`）

为严格落实“两个工作流的重叠部分共享完全相同的结构”，避免复制 6,279 行 Python 代码造成日后漂移：

```text
单一共享核心：
  C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py
    ├── VariantProfile 数据类（econ vs. math）+ 冻结在 run_config.json 的每书 RunOptions 读取器
    ├── ZtBatchSession、ps_step、load_books、check-bom（精确波次输出）、progress、layer、cited、terms-check
    ├── 共享步骤 0a/0b、1、2、3c-1..9（有界排空 + math_unit + 全步 compilerDocs）、4a、4b、5a..5d、6a/6b/6c/6d、6.5
    └── CLI 构造器（显式传入 entrypoint_path + 规范引号；注册公共子命令 + 按变体注册专属子命令）

薄变体入口：
  ├── zt-econ-digest-swarm/scripts/zt_econ_swarm.py   -> 注册 ECON_PROFILE + 第 2.5 步（model-map）+ 第 3a/3b/3d 步 + 第 7 步（post-*）
  └── zt-math-digest-swarm/scripts/zt_math_swarm.py   -> 注册 MATH_PROFILE + 第 0d 步（math-skeleton/notation）+ 第 3e/3f 步 + 第 3g 步 + 第 5-pre 步 + 第 6c-2 步（math-check）
```

**核心调度与抽取契约（依独立审计 `A2`/`A3`/`A4`/`A7`/`A11` 加固）：**
1. **入口传播与路径引号（`A2`）：** `_build_layer_slices_manifest` 与所有工作节点自查命令生成器一律显式接收 `entrypoint_path`（绝不在 `_shared` 内用 `__file__`），并对解释器与脚本路径规范加引号，保证从技能目录外部目录亦可直接运行。
2. **三类分派边界（`A3`）：** 严格区分：(a) PowerShell 包装入口 `ps_step(script, step, "-Out", out_dir, ...)`；(b) 原生命令 `zt-digest math -Step ... -Staging ...`；(c) `ZtBatchSession.call` 原生工具与 argv 数组。严禁在传输故障时自动重放有写入副作用的请求。
3. **类型化 Lock 透传（`A4`）：** `math-steps.ps1` 在首个内部调用返回 `card_locked` / `refused` 时立即保留 `{ok:false, code:"card_locked", tree, detail}` 并通过 `Send-StepFail` 退出，绝不继续执行 `Save-Jobs` 或 `ledger math`；Python 将类型化 Lock（区别于普通参数错误退出码 `2`）映射为协调者退出码 `2`；工作节点自检遇 Lock 时同样干净停机。
4. **静态 `VariantProfile` vs. 冻结 `RunOptions`（`A7`）：** `VariantProfile` 仅保存变体级静态定义；每书开关（`models`、`notation`、`boundary`、`proof`、`theory`、`termCards`、`termLink`、`cited`、`figures`、`bridge`、`organize`）、`--no-model-map` 与章节范围（`-StartHeading`/`-EndHeading`/`-SkipHeadings`）统一从冻结的 `run_config.json` 读取。`_is_layer_excluded` 覆盖全部 4 个数学开关，`cmd_prepare` 复用现有 `ledger.sqlite3` 前校验变体与书目身份，只读 `status` 检查绝不误耗一次 `ledger resume`。
5. **`layer cards start` 双重检查（`A11`）：** `cmd_layer` 对 `cards start`（第 `2b` 步）同样校验 `_finish_gate_ok`；所有新树列表地址读取统一按返回角色/地址记录查询（因数学启用 `notation` 时会占用 `<key>/1`）。

**`VariantProfile` 契约（纯声明式变体配置，每书开关读自 `run_config.json`）：**

| 字段 | `ECON_PROFILE` | `MATH_PROFILE` |
|---|---|---|
| `variant` | `"econ"` | `"math"` |
| `prepare_instructions` | `"dsh-digest-base.zh.md,dsh-model-fragments.zh.md"` *（启用 `ModelMap` 时）* | `"dsh-digest-base.zh.md,dsh-model-cards.zh.md"` |
| `use_model_map` | `True` *（可通过 `--no-model-map` 关闭）* | `False` |
| `skip_forms` | `()` | `("theory",)` |
| `compiler_docs` | `{}` | `{"BriefDoc": "math\\brief.zh.md", "FillDoc": "math\\fill.zh.md", "ReviewDoc": "math\\review.zh.md"}` *（相对各书 `out_dir` 解析）* |
| `architect_supplement` | `None` | `"E:\\zet\\scripts\\book-digest\\model-architect-math.md"` |
| `bridge_profile` | `"book"` | `"math"` |
| `link_barrier_layer` | `None`（直连 `"organize"`） | `"theory"` *（启用 `run_options.theory` 时，否则 `"organize"`）* |
| `has_math_stages` | `False` | `True` |
| `has_post_digest` | `True` | `False` |

**共享节点简报对齐：** `#figure-explain`、`#terms-explore`、`#cited-list`、`#terms-merge`、`#digest`、`#models-brief`、`#models-writer`、`#models-reviewer`、`#card-cycle`、`#step4b-link-cited`、`#step4b-term-cards`、`#organize`、`#skeleton`、`#figures`、`#bridge` 全部使用**同一套简报模板**，仅在数学侧增加两条定向补充：
1. `#digest`：明确说明 `group_start` 会把 `shared-prefix.md`（`dsh-model-cards.zh.md`）写入 `files[0]` 并在 prompt 末尾注入 `math_writer_note`（`本组的数学单元` + `本组原文的归属` (`C6`) + 章节习题格式，`ledger.rs:8704, 8863`），`group_finish` 严禁写入 `type: model` 或违反 `C6`。*（不再画蛇添足地在 Python 层额外重复塞入 `math-prefix.md`，见 `R2`。）*
2. `#models-architect`：先读 `model-architect.md` 再读 `model-architect-math.md`；明确 `plan.level` 只有 `concept`/`formal`/`empirical`（数学单元通过档案 `form != ""` / `math_unit` 区分，而非伪造 `"math_unit"` 级别），按 `前提`/`证明思路`/`证明：…`/`推导：…`/`结论` 与 `explain` 规划，不走经济学 `formal-v2` 的 `claim_objects` / `inventory.json` / `empirical` 路径。

### 2.2 `link-check`（第 4c 步）移除对齐核验（`M2`）

经核对当前代码库工作区（[`docs/remove-link-check-proposal.zh.md`](remove-link-check-proposal.zh.md)）：
- **工作区已完成移除（`0.67.0` / `5.13.1` / `6.13.1` / `5.15.1`）：** `zt-digest-base.blueprint.json`（`v5.13.1`）、`zt-econ-digest.blueprint.json`（`v6.13.1`）、`zt-math-digest.blueprint.json`（`v5.15.1`）、`tools/zt-digest/src/{ledger,finalize,pilot}.rs` 与 `zt_econ_swarm.py`（已删 `cmd_step4c_*`）均已移除 `link-check`。*（说明：commit `848cd6bb` 早于本轮工作区改动；`ledger::target`、`is_legacy_link_check` 与 `patch_compatible` 保留对历史运行记录的只读兼容。）*
- **数学账本依赖已就绪（`ledger.rs:743-765`）：**
  - `link_barrier_layer(contract)` 在数学启用 `theory` 时返回 `"theory"`，否则返回 `"organize"`。
  - `group_finish`（`ledger.rs:11119`）已将 `link/gNNN@1`（`settled`）直接连向 `theory/book@1`（或 `run_options.theory: false` 时的 `organize/book@1`）。
  - `TERM_LINK_WRITERS` 已包含 `"link"`，`publication_sources("theory")` 已包含 `"digest"`、`"models"`、`"link"`、`"explain"`。
- **在 `/zt-math-digest-swarm` 中：**
  - 不存在第 4c 步。
  - `math-theory-start`（第 `5-pre` 步）先全量校验 `_step4b_gates_ok`（`link`、`citedcards`、`termcards`），再启动 `math-steps.ps1 -Step theory`。
  - `step5a-start`（第 `5a` 步）校验 `_step4b_gates_ok` **及**（启用 `theory` 时）**当前有效 `theory/book@N` 发布记录**（`ledger.rs:5566`）已达 `done`/`settled`，再执行 `organize-survey`。

---

## 3. 变体参数化接缝与共享驱动修复清单（`M4`）

逐行比对 `zt_econ_swarm.py` 与 `zt-math-digest.blueprint.json`、`math-steps.ps1`、`model-steps.ps1`、`bridge.rs`、`figure_explain.rs`、`finalize.rs`、`compiler.rs`、`math.rs`、`ledger.rs`，汇总出 **6 处变体硬编码接缝与审计发现的共享驱动 Bug（`A5`–`A23`）**，均须在 `zt_digest_swarm_core.py` 中一并修复：

1. **`cmd_preflight` 与 `cmd_prepare`（`:781-920`）— 隔离归档绑定、章节范围、`-Variant math` 与 `figures` 参数（`A5`、`A6`、`A7`）：**
   - 现状 `cmd_preflight` 跑未绑定归档的 `zt status`、打开硬编码 `D:\zt\zt.sqlite3` / `D:\zt\backups`、忽略 SQL 查询异常且新跑不阻断 `existing_trees`、预演硬编码 `-Variant econ` 且漏传章节范围。
   - **修复：** `preflight` 与 `verify` 全程绑定 `zt-box.txt` / `--archive-dir` / `--backup-dir`；新跑出现 `existing_trees != []` 直接失败（保留 `--resume` 区分）；校验 `backup["ok"]`；在预演和正式 `prepare` 中转发 `profile.variant`、`profile.prepare_instructions`、`profile.use_model_map` 与可选章节范围（`-StartHeading`/`-EndHeading`/`-SkipHeadings`）；复用 `ledger.sqlite3` 前校验书目与变体身份；将第 `0b` 步修正为 `zt-digest figures -Step explain-finish -Work <work> -Model gemini-4-hydrogen-high`（取消无效 `-Apply` 开关）。
2. **`cmd_check_bom`（`:982-1056`）— 扫描盲区与冻结证据保护（`A10`）：**
   - 现状扫描 `groups/*.json` 而漏扫真实的 `group-jobs/**/draft.json`，缺少数学 `math/{index,notation,boundary,proof,theory}/out/*.json`（含 `v-*.json`、`p-*.r1.json`），且零匹配时返回 `ok=true`。
   - **修复：** 精确校验每波已派发任务的预期输出文件，空匹配报错，且 `--fix` 严禁改写认领/合并/结算后已绑定哈希的冻结文件。
3. **`cmd_models_*`（`:2108-2889`）— `SkipForms`、全步 `compilerDocs`、`math_unit` 路由与 >64 排空循环（`A12`、`A13`、`A14`）：**
   - **修复：**
     - `model-steps.ps1 start` 传入 `"-SkipForms", ",".join(profile.skip_forms)`（`"theory"`）。
     - 向 **全部** 原生与 PowerShell 编译器调用（`brief`/`fill`/`derive`/`review`/`split`/`close`/`explain` 及 `model-steps.ps1`）转发解析后的 `compiler_docs`（使 `self.docs.fill` 续写不再退回经济学指令，`compiler.rs:5521`）；原样传 `MODEL_LIMITS`（由 `part_steps` 自乘）；向 `#models-architect` 传入 `model-architect-math.md`；对 `is_math_unit` 抑制 `inventory_missing`（`compiler.rs:3271`）。
     - **修复 Python 路由 Bug（`_batch_live_state:2556` 与 `_infer_batch_flags:2112`）：** 当 `is_math_unit` 为真时，绝不能仅仅因为 `plan.level == "formal"` 就把 `needs_review` 强行置 `True`（须设 `needs_review = has_derive`）；数学单元 `review` 会打包单单元全部 `推导` 目标（`compiler.rs:4144` 用 `all_targets.len().max(1)` 而非 `12`），保留 `-IndependentReview`。
     - **有界排空循环（>64 模型）+ `3g` 兜底解读：** 将单次 `--take 64` 升级为有界“认领 → 编译 → 结算 → 下一批就绪”排空循环（绝不盲目 `reclaim -All -Release`），在 `3e` 前结清 `models/*@1`；并在 `3f`（`math-proof`）之后、`4a` 之前增设条件步骤 `3g`（`models-explain-drain`），排空遗留的独立 `explain` 单元（对齐 `framework-harness.mjs:2203`）。
4. **`cmd_step4a_*`、`cmd_step4b_*` 与 `cmd_step5*`（`:3148-3663`）— fail-closed 返回码与全批发布屏障（`A18`、`A20`）：**
   - **修复：** 禁止吞掉 `step4a-start/finish` 与 `step4b-start` 非零退出码；`4a-finish` 必须断言 `quality_complete == true`；`4b` 采用单次 `step4b-start` + 定向重试；`step5a-notes-finish` 把晚到 skeleton 任务写回 `step5b_skeleton_jobs.json`；`step5b-finish` 校验 `publish skeleton`；`step5d-bridge-start` 传 `"-Profile", profile.bridge_profile`（`"math"`）；`step5d-bridge-apply` 在 `partial` 或 `new == 0` 发布失败时报错退出并保留整批成员；`step5d-term-link` 前检查全批 Bridge 发布完毕。
5. **`cmd_step6_*`（`:3705-3877`）— 分支显式化与 `finalize` → `math-check` → `cleanup-run` 严格顺序（`A21`、`A24`）：**
   - **修复：** `step6-plan/fix-apply/fix-scope/finish` 全面 fail-closed 校验退出码，显式保留 `branch_of`（`fix`/`conflict`/`unresolved`/`no_fix`，`finalize.rs:335`）与 `status:"partial", complete:false`；暴露单一公共命令 `step6-finish`，仅当 `finalize -Step final` 成功后再对每书运行一次 `math-steps.ps1 -Step check`（防止重跑重开 `math-check/book@1`），最后才执行 `cleanup-run -Step settle-empty -Report`。
6. **`cmd_verify`（`:3880-4026`）与 `tail-lists`（`:4407-4685`）— 精确 `"blocking"` 谓词、禁止缺失归零与守卫收尾（`A22`、`A23`）：**
   - **修复（`verify`）：** 严禁将缺失审计指标（`broken_links`、`blocking` 等）默认补为 `0`。对数学变体解析 `math-audit.json` 的实际字段 **`"blocking"`**（即 `M0`、`M19`、`M21` 及文本含 `"待写"` 的 `M1` 故障；`faults` 中提示性 `M6`/`M7` 与非阻断项单独展示，`math.rs:2773`），核验 `math-check/book@1 == done` 且 `audit_revision` 与终版审计一致（`ledger.rs:3541`），并校验全部已启用数学层门禁。
   - **修复（`tail-lists`）：** 收紧 `plan_tail_list_moves` 中无角色 `type: "cited"` 后备条件，要求标题包含 `"参考文献"`/`"引用文献"` 等清单标识而非抓走正文独篇引用卡（`A23`）；覆盖两批移动间崩溃恢复；保留确定性写后验算（`zt-check --tree` + `term-link -PlanOnly` + 只读 `zt-digest math -Step check`），拒绝重跑重型第 6 步 LLM 审计（`R4`）。

---

## 4. 数学专属阶段状态机详细设计（`M3` & `M5`）

所有数学专属步骤直接封装 `E:\zet\scripts\book-digest\math-steps.ps1`（先修复类型化 `card_locked` 透传 `A4`）与 `zt-digest math` / `ledger`：

1. **第 0d 步 — 数学对象提取、骨架建卡与符号表：**
   - `math-index-start --slices-out`：调用 `math-steps.ps1 -Step index -IndexChars 30000`，生成 1 片/波次清单（`#math-index`，波次 ≤`12`，软目标约 `30,000` 字）。节点写 `math/index/out/ix-NN.json` 并跑 `index-check` 至 `faults: 0`。
   - `math-index-join`：**无条件** 调用 `math-steps.ps1 -Step index`（`A8`）执行全书拼接并更新 `repair.json`，仅当 `repair > 0` 时派发 1 轮修复波。
   - `math-skeleton-apply`：调用 `math-steps.ps1 -Step skeleton`（`0 LLM`：`index-apply` + `docs` + `skeleton -Apply` + 结算 `math-index`/`math-docs`/`math-skeleton` + `ledger math -Layer models`），遇 Lock 退出码 `2`，否则断言 `ok=true, settle_refused==0, skeleton_units>0`。
   - `math-notation-start` / `math-notation-finish`：遵守冻结的 `run_options.notation`（绝不向没有 `-Notation` 参数的 `math-steps.ps1` 盲传 `-Notation:$false`，`A7`）；运行 `#math-notation`（1/书，占 `<key>/1`）→ `check-bom` → `notation-apply`。显式区分 **`disabled`**、**`enabled-empty`**（0 符号写 `card: null` + `disposition: "no_symbols"` 使 `notation_finish` 干净结算 `A9`）与 **`enabled-failed`**（阻断/报错而非在下游 `success` 依赖上假装继续）。
2. **第 3e 步 — 数学边界（`boundary`，启用时）：**
   - 仅当 `run_options.models` 为真时先核验 `models` 门禁完成（`A15`：补齐 `0d` 与 `3e` 跨调用注册 `build_of` 为空的衔接，同时兼容 `models:false`）。
   - `math-boundary-start`：查询诚实账本门禁状态（`open`、`failed`、`ready`、在途复核任务及 `state.json` 已创建地址 —— **绝不用** `open = total - done - failed` 假复用 `A16`，**绝不**在 `boundary-apply` 已建卡尚未 `settle` 时重跑 `step_boundary` 覆盖 `state.json` `created` 记录 `A17`）：
     - 若全部完成（`open==0 && failed==0 && ready==0` 且已封账结算）：跳过（复用）。
     - 若存在待复核任务或 `state.json` `created`：直接续接 `#math-boundary-review` / `math-boundary-settle`（并在中途写卡中断时先对账）。
     - 否则若 `evidence == true`：跑 `settle -Layer boundary`。
     - 否则：跑 `boundary -UnitsPerJob 4 -Supply examples`（`#math-boundary`，`4` 单元/份）。
   - `math-boundary-apply` → `#math-boundary-review`（`boundary-review-check` 到 `faults: 0`）→ `check-bom`（`math/boundary/out/*.json` 含 `v-*.json`）→ `math-boundary-settle`；分别报告因头卡未建而跳过的单元。
3. **第 3f 与 3g 步 — 数学证明复核（`proof`）与残余解读排空：**
   - 在 `3e` 之后运行。`math-proof-start` 使用同样诚实的账本门禁状态检查（严格区分 `refused`、`settle_refused` 与 `unmet`，`A16`）；有效 `evidence == true` 直跳 `math-proof-repair`，否则 `proof -UnitsPerJob 4`（`#math-proof`，`4` 正式结果/份，`proof-check` 到 `faults: 0`）。
   - `math-proof-repair`（先校验 `p-*.json` BOM，`proof-repair` 内部先调 `proof-apply`，仅 `repair>0` 派 1 轮修复波 `p-*.r1.json`）→ `math-proof-apply`。
   - **第 3g 步（`models-explain-drain`）：** 在 `3f` 后、`4a` 前兜底排空剩余独立 `explain` 单元（`A14`）。
4. **第 5-pre 步 — 数学理论卡（`theory`，启用时）：**
   - 在第 4b 步三道门禁全部通过**之后**、`step5a-start` **之前**运行。
   - `math-theory-start`：逐书验完 4b 三门禁后运行 `math-steps.ps1 -Step theory -MainResults 7`，派发 `#math-theory`（固定 `chunks(4)`，每份 1–4 张）。
   - `math-theory-finish`：检查 `math/theory/out/*.json` BOM，**强制校验全部预期 `t-*.json` 地址完整覆盖（无缺失、重复或越权地址后才允许首次写卡，`A19`）**，再跑 `theory-apply -MainResults 7` 并发布与验证**当前有效版本 `theory/book@N`**（`ledger.rs:5566`，兼容 `@2+` 刷新）。
5. **第 6c 步与第 6.5 步 — 终版提交、`math-check`、终验与尾部归位：**
   - 公共 `step6-finish` 依次跑完 `finalize -Step final` → *（仅成功时）* 每书单次 `math-steps.ps1 -Step check` → `cleanup-run -Step settle-empty -Report`。
   - `verify` 检查 `run-report.json`、非零默认审计指标、`math_audit["blocking"] == 0`、`audit_revision` 与全部已启用数学门禁。
   - `tail-lists` 执行收紧守卫后的 `[Term, Cited]` 尾部移动（`A23`）及写后确定性三项校验（`zt-check --tree`、`term-link -PlanOnly`、只读 `zt-digest math -Step check`）。

---

## 5. 实施文件清单与验证计划（`M7`）

| 层级 | 目标文件 | 变更摘要 |
|---|---|---|
| **共享蜂群引擎** | `C:\Users\chenx\.gemini\config\skills\_shared\zt_digest_swarm_core.py` | 抽离共享 `VariantProfile`、`ZtBatchSession`、`ps_step`、BOM/JSONL/Lock 防护及第 `0a/0b`、`1`、`2`、`3c`（+ 排空与 `3g`）、`4a/4b`、`5a..5d`、`6`、`6.5` 步，合并全部 `M4` 与审计修复（`A2`–`A23`）。 |
| **仓库包装与 Rust 边界** | `E:\zet\scripts\book-digest\math-steps.ps1`、`E:\zet\tools\zt-digest\src\{math,ledger}.rs` | 修复 `math-steps.ps1` 类型化 `card_locked` 透传（`A4`）、0 符号 `notation` 写 `card: null`（`A9`）、`ledger math` 复用已注册 `models` 依赖与 `layer-state` `failed` 计数（`A15`、`A16`）、拦截部分缺答的 `theory-apply`（`A19`），并按发布规范重编与升版（若改 Rust）。 |
| **经济学薄入口** | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\zt_econ_swarm.py`（+ `SKILL.md:94` 第 `0b` 步文档修复） | 引用共享核心 + 注册 `ECON_PROFILE` + 经济学专属命令，保留 `--no-model-map` 与 CLI 兼容（`test_zt_econ_swarm.py` 100% 通过）。 |
| **数学蜂群技能与引擎** | `C:\Users\chenx\.gemini\config\skills\zt-math-digest-swarm\`（`SKILL.md`、`scripts/zt_math_swarm.py`、`scripts/test_zt_math_swarm.py`、`references/{job-map,worker-briefs,quality-and-recovery}.md`） | 注册 `MATH_PROFILE` + `math-*` 子命令；按 `link-skills` 规范注册到 `~/.gemini/config/skills.json`。 |
| **作业地图与仓库文档** | `E:\zet\docs\agents\zt-math-digest-swarm-job-map.md`、`E:\zet\docs\agents\digest-job-map.md`、`E:\zet\docs\agents\zt-econ-digest-swarm-job-map.md` *（修正 `2169`→`3124` 并补第 6 步分支说明）*、`E:\zet\AGENTS.md`、`E:\zet\docs\wiki\digest-workflows.md` | 补全数学蜂群作业地图及重启入口，运行 `wiki.mjs check` 保持 0 过期块。 |

### 验证计划（`A26` + `R5` 精简边界）

1. **经济学回归：** 抽离共享核心后运行 `python3 test_zt_econ_swarm.py`（同时验证两套入口并以真实执行命名空间打补丁 `A2`），必须 100% 通过。
2. **聚焦数学与共享故障夹具单测（`test_zt_math_swarm.py`）：**
   - `MATH_PROFILE` 命令与隐含变体行为（`prepare -Variant math`、经济学 `--no-model-map` 保留、`models-start -SkipForms theory`、全步 `compilerDocs`、`bridge -Profile math`、`figures -Work/-Model`、在技能目录外运行带引号的 `check_cmd`）。
   - 审计发现的核心故障夹具：(a) `math-steps.ps1` 内部 `card_locked` → 退出码 `2`；(b) 0 符号空 `notation`（`enabled-empty`）vs 缺答（`enabled-failed`）vs `disabled`；(c) 仅含证明的 `formal` 数学单元（`needs_review=False`）vs 超过 12 个推导目标（`all_targets.len()`）；(d) `>64` 模型排空 + `3f` 后独立 `explain` 排空（`3g`）；(e) `layer-state` 含失败单元（`open=0, failed>0` 不得复用）+ `boundary-apply` 后非破坏续跑；(f) 4b 未完时阻断 `math-theory-start`、拒绝部分缺答 `t-*.json` 与 `theory/book@2`；(g) 两书部分 Bridge 保留整批成员；(h) 第 6 步退出码传播 + `"blocking"` 与禁止缺失指标归零的 `verify`；(i) `tail-lists` 拒选正文独篇 `type: cited` 及两批移动中断恢复。*（按 `R1`/`R5` 拒绝堆砌冗长 UNC/双第 6 步组合测试矩阵。）*
3. **仓库检查与发布规范：** `cargo test`（若改动 Rust 则执行单测与 release 重编）、`node ~/.claude/skills/project-wiki/scripts/wiki.mjs check`（0 过期块）与 `framework-harness.mjs`（确认移除 `link-check` 及 `3f` 后 `explain` 顺序）。
4. **隔离副本盒端到端试点（`D:\zt-test\...`，绝不动用 `D:\zt`）：** `preflight` 前即绑定副本盒归档与 Baby Rudin 第 1–3 章范围（`--start-heading`/`--end-heading`，开跑前核查章节分组划分，并注明 `explain-save` 对 `scholar` 侧状态的影响 `A5`/`A6`），跑通第 0 步至第 6.5 步，断言 `verify` 退出码 `0`（`complete=true, settled=true, placeholders=0, blocking=0, broken_links=0, coverage=100%, term_link_2nd_changed=0`）且 `6.5` 后 `math -Step check` 干净通过。

---

## 6. Astra 独立对抗审计与裁决（`A1`–`A26` / `R1`–`R5`）

由 **Astra**（`gpt-6.2-astra`，`reasoning_effort="high"`，标准档；会话 `01a23491-17d1-7a23-81b2-24558a36f7d2`）基于 `E:\zet` 当前工作区及已安装的 `zt-econ-digest-swarm` 技能对本提案进行了对抗性代码审计，并通过 4 组归档桩只读探针复现行为，共提出 **26 项发现（`#1`–`#26`）**。我们逐项对照源码与 `workflow-principles.md`（“单一结构，无 fallback”“保持简单，避免过度设计”“开跑前核对源输入”“遇到 Lock 立即停止”）完成核实与裁决。

### 6.1 裁决总览

- **采纳（`A1`–`A26`）：** **21 项全盘采纳 + 5 项拆分采纳** —— 涵盖真实存在的 Python 协调器、PowerShell 包装器、Rust 生产/消费契约错配及中英文提案本身笔误（如 `#6` 无效 `figures -Apply`、`#12` `needs_review` 误路由与 `compiler.rs:4144` 不切分、`#22` `"blocking"` 字段名与谓词、`#4`/`#9`/`#15`/`#16`/`#17`/`#19` Lock/符号表/续跑/边界/理论卡状态机漏洞、`#5`/`#18`/`#20`/`#21`/`#23` 预检及第 4–6.5 步屏障缺陷）。以上全部已修订写入本提案 `§§0–5`。
- **驳回（`R1`–`R5`）：** **驳回 5 项过度设计或过度防御建议**，避免重复塞入提示词、串行化第 1 步并行池、重跑重型第 6 步 LLM 审计或膨胀无益的路径语法测试矩阵。

### 6.2 逐项核实与裁决矩阵（`#1`–`#26`）

| Astra `#` | Astra 严重度 | 源码核实结论 | 裁决 | 提案处理 / 理由 |
|---|---|---|---|---|
| **#1** | `INCONSISTENCY` | 属实（`git status -s`；`ledger.rs:335,743`） | **采纳（`A1`）** | 明确基线为 `848cd6bb` + 工作区修改，纠正 `post_link_barrier` → `link_barrier_layer`，注明历史只读兼容。 |
| **#2** | `BUG` | 属实（`zt_econ_swarm.py:1181,1361,1402`；`test_zt_econ_swarm.py:17`） | **采纳（`A2`）** | 显式传递 `entrypoint_path`（禁在 `_shared` 用 `__file__`）、规范加引号、测试双入口并修补真实查找命名空间。 |
| **#3** | `GAP` | 部分属实（`zt_econ_swarm.py:101,305,1649`；`batch_runner.rs:99,289`） | **拆分（`A3` + `R1`）** | **`A3`：** 明晰 3 类分派边界、相对 `out_dir` 解析 `compilerDocs`、不重放写请求。**`R1`：** 驳回构建 `\\?\`/UNC/含 `/` 地址组合测试矩阵（过度防御，`batch_runner.rs` 与 `zt-box.txt` 已覆盖）。 |
| **#4** | `BUG` | 属实（`math-steps.ps1:217-246`；`math.rs:2848`；`step-line.ps1:151`） | **采纳（`A4`）** | 要求 `math-steps.ps1` 遇类型化 `card_locked` 立即止步并透传 JSON，Python 映射为退出码 `2`。 |
| **#5** | `BUG` | 属实（`zt_econ_swarm.py:45,781-868,3947`） | **采纳（`A5`）** | 隔离试点绑定归档/备份路径、修正 `backup["ok"]`、新跑遇现有树必败、传入 `-Variant math` 与章节范围。 |
| **#6** | `BUG` | 属实（`figure_explain.rs:38-48`；`SKILL.md:94`） | **采纳（`A6`）** | 将两份映射表的 `figures -Apply` 更正为 `-Work <work> -Model gemini-4-hydrogen-high`，同步记入经济学文档待修及试点 `scholar` 副作用提示。 |
| **#7** | `BUG` | 属实（`zt_econ_swarm.py:895,1153`；`math-steps.ps1:30`；`ledger.rs:364`） | **采纳（`A7`）** | 拆分静态 `VariantProfile` 与冻结 `run_options`，`_is_layer_excluded` 补全 4 个数学开关，校验 `ledger.sqlite3` 身份，保留 `--no-model-map` 与清晰区分 `--resume` / `status`。 |
| **#8** | `INCONSISTENCY` | 属实（`math.rs:528,896`；`prepare.rs:396`） | **采纳（`A8`）** | 明确 `math-index-join` 必跑、`repair>0` 才派修复波、持久化 `repair.json`，统一将 `30k`/`25k` 表述为软打包目标。 |
| **#9** | `BUG` | 属实（`math.rs:1422-1457`；`ledger.rs:1582,3094-3118`） | **采纳（`A9`）** | 对齐 0 符号 `notation` 产消契约（`card: null` + `no_symbols`），显式区分 `disabled`、`enabled-empty` 与 `enabled-failed`。 |
| **#10** | `GAP` | 属实（`ledger.rs:8704,8861`；`zt_econ_swarm.py:982-1055`） | **拆分（`A10` + `R2`）** | **`A10`：** 修正正文误述（实为 `shared-prefix.md` + `math_writer_note`），补齐 `check-bom` 对 `draft.json` 与 `math/*/out/*.json` 扫描及空匹配/冻结文件保护。**`R2`：** 驳回额外塞入 `math-prefix.md` 文件造成重复提示（现行蓝图仅需 `shared-prefix.md` + `math_writer_note`）。 |
| **#11** | `INCONSISTENCY` | 属实（`SKILL.md:116`；`math.rs:1431`；`zt_econ_swarm.py:1090,1466`） | **拆分（`A11` + `R3`）** | **`A11`：** `cards start` 校验 `_finish_gate_ok`，用角色/地址记录查列表（`<key>/1` 给符号表）。**`R3`：** 驳回将第 1 步 `cited` 退回串行在 `terms` 之后或弃用 `pack_buckets`（并行与 `--workers == total_groups` 属有意蜂群设计）。 |
| **#12** | `BUG` | 属实（`zt_econ_swarm.py:2108,2531`；`compiler.rs:4144`） | **采纳（`A12`）** | 修复 `_batch_live_state`/`_infer_batch_flags` 对 `math_unit` 的 `needs_review` 误置，更正表内数学复核为 `all_targets.len().max(1)`（非 `≤12`），保留 `-IndependentReview`。 |
| **#13** | `GAP` | 属实（`model-steps.ps1:90`；`compiler.rs:625,2186,5521`） | **采纳（`A13`）** | 全步（含 PS1）转发 `compilerDocs`，保持 `-SkipForms theory` 与未预乘 `MODEL_LIMITS`，厘清 `math_unit` 来自 `form` 而非 `plan.level`。 |
| **#14** | `BUG` | 属实（`zt-model-layer.js:65`；`framework-harness.mjs:2203`） | **采纳（`A14`）** | 增加 >64 模型有界排空循环（禁盲目 `reclaim`）以及 `3f` 后、`4a` 前的独立 `explain` 排空（`3g`）。 |
| **#15** | `BUG` | 属实（`ledger.rs:1500-1593`；`math-steps.ps1:232`） | **采纳（`A15`）** | 兼容 `models:false`，修复 `0d` 与 `3e` 间 `build_of` 为空的依赖缺口，并区分未建头卡跳过与 `unmet` 证明。 |
| **#16** | `BUG` | 属实（`math-steps.ps1:87,155`；`ledger.rs:1607,5767`） | **采纳（`A16`）** | 废除 `open = total - done - failed` 假复用判断，改用诚实账本门禁；保持 `refused`/`settle_refused`/`unmet` 语义分离。 |
| **#17** | `BUG` | 属实（`math.rs:1549,1650-1709`；`math-steps.ps1:147`） | **采纳（`A17`）** | 禁止在 `boundary-apply` 后、`settle` 前重跑 `step_boundary` 覆盖 `state.json` `created` 映射，并补齐半途建卡对账。 |
| **#18** | `BUG` | 属实（`zt_econ_swarm.py:3148-3338,6112`） | **采纳（`A18`）** | 严格第 4 步退出码与 `quality_complete` 校验，统一为单次 `step4b-start` + 定向完成/重试。 |
| **#19** | `BUG` | 属实（`math.rs:2389-2483`；`finalize.rs:1412`；`ledger.rs:5566`） | **采纳（`A19`）** | `theory-apply` 前先校验 `t-*.json` 全覆盖，发布与核验均绑定当前有效 `theory/book@N` 而非写死 `@1`。 |
| **#20** | `BUG` | 属实（`zt_econ_swarm.py:3424-3663`） | **采纳（`A20`）** | 修复第 5 步四处全批屏障漏洞（晚到 skeleton 传递、`skeleton` 发布校验、`partial`/`new==0` Bridge fail-closed 且保整批、`term-link` 门禁）。 |
| **#21** | `BUG` | 属实（`zt_econ_swarm.py:3705-3877`；`finalize.rs:335,1786`） | **采纳（`A21`）** | 第 6 步全步 fail-closed 返回码，显式保留 `fix`/`conflict`/`unresolved`/`no_fix` 与 `partial`，禁止 `finalize` 失败后进 `math-check`/`cleanup-run`。 |
| **#22** | `BUG` | 属实（`math.rs:2773`；`ledger.rs:3541`；`zt_econ_swarm.py:3880`） | **采纳（`A22`）** | 更正字段为 `"blocking"`（`M0, M19, M21, M1 含 待写`），绑定 `audit_revision` 与启用层门禁，禁止 `verify` 将缺失指标默认归零。 |
| **#23** | `BUG` | 属实（`zt_econ_swarm.py:4417-4430,4617-4685`） | **拆分（`A23` + `R4`）** | **`A23`：** 收紧无角色 `cited` 后备匹配并测试两批间崩溃恢复。**`R4`：** 驳回 `tail-lists` 后整轮重跑第 6 步 LLM 审计与定稿；改为写后跑零 LLM 确定性 `zt-check --tree`、`term-link -PlanOnly` 与只读 `math -Step check`。 |
| **#24** | `INCONSISTENCY` | 属实（中英文对照；`math-steps.ps1:295`） | **采纳（`A24`）** | 修正 `zt-math-swarm` 笔误、`§§0–7`、单次公共 `step6-finish` 防重开 `math-check`、`math-notation-finish` 与隐含 `--variant math` 口径。 |
| **#25** | `INCONSISTENCY` | 属实（`zt-econ-digest-swarm-job-map.md`；`math.rs:2347`） | **采纳（`A25`）** | 补充 `4a` `16` 卡孤卡包、`theory` `chunks(4)` 尾批（1–4 张）说明，并登记经济学作业地图 `2169` → `3124` 过期行号修复项。 |
| **#26** | `GAP` | 属实（`§5`；`framework-harness.mjs`） | **拆分（`A26` + `R5`）** | **`A26`：** 补全核心真实故障夹具与变更 Rust/PS1 时的发布规范。**`R5`：** 驳回堆砌冗余 UNC/双第 6 步组合测试夹具。 |

### 6.3 驳回建议说明（`R1`–`R5`）

1. **`R1`（针对 `#3` Python 端 `\\?\`/UNC/含 `/` 地址全排列测试矩阵）：** Python 协调者只将 `prepare` 规范化并经 `zt-box.txt` 解析的书目暂存目录交给底层工具，而 Rust `batch_runner.rs`（`collect_request_path_args`）已原生处理嵌套清单与 `-Model K/1` 传参。在 Python 端重建跨路径语法组合测试违背 `workflow-principles.md`“保持简单 / 不得过度构建”原则。
2. **`R2`（针对 `#10` 强行把 `math-prefix.md` 额外插进 `digest` 输入列表）：** 我们已修正提案中的失实表述（`A10`：`group_start` 注入的是 `shared-prefix.md` + `math_writer_note`），但 `zt-math-digest` 有意保持 `shared-prefix.md`（`dsh-model-cards.zh.md`）+ `math_writer_note` 的提示结构（`ledger.rs:8863`）；在 Python 层重复塞入额外文件既冗余又偏离现行蓝图。
3. **`R3`（针对 `#11` 把第 1 步 `cited` 改回 `terms` 之后串行或禁用 `pack_buckets`）：** `#terms-explore`（`1a-1`）与 `#cited-list`（`1a-2`）无前驱依赖、与 `/zt-econ-digest-swarm` 保持并行是明确的吞吐优化；而 `pack_buckets` 在 `--workers == total_groups` 下本就严格保证每组 1 节点，无需另造调度器。
4. **`R4`（针对 `#23` 在 `tail-lists` 后重跑完整第 6 步审计与定稿）：** `S4` 已明确将 `tail-lists` 定位为终验之后的确定性搬运步骤，重跑含 LLM 能力的全套第 6 步会形成循环返工。在 `tail-lists` 写后叠加零成本确定性 `zt-digest math -Step check`（只读 `blocking == 0`）配合 `zt-check --tree` 与 `term-link -PlanOnly`，即可严密锁死结构与链接不变量。
5. **`R5`（针对 `#26` 过度膨胀的合成测试集）：** §5 测试保留覆盖全部真实缺陷与回归风险的聚焦夹具（`A26`），剔除 `R1`/`R4` 带来的冗余夹具以维持简洁可维护的测试成本。
