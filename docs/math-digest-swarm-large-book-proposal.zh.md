# 提案：面向大部头教材的 `/zt-math-digest-swarm` 就绪评估、作业地图对齐与小步更新方案

Owner: Xingtong Chen

| 字段 | 内容 |
|---|---|
| **状态** | 提案 —— 已完成 Astra 独立审计（`gpt-6.2-astra` high，会话 `01a236c7-939d-7722-b367-d49b01664c9a`）与逐条裁决（`A1`–`A21`、`R1`–`R3`）；待负责人审阅（尚未改动生产代码或 `D:\zt` 实库） |
| **日期** | 2026-12-02 |
| **代码与技能基线** | `E:\zet` 工作区 + `C:\Users\chenx\.gemini\config\skills\{_shared\zt_digest_swarm_core.py, zt-econ-digest-swarm\, zt-math-digest-swarm\}`（`test_zt_math_swarm.py` 含 51 个测试方法，`test_zt_econ_swarm.py` 含 60 个测试方法） |
| **关联文档** | [`docs/math-digest-swarm-proposal.zh.md`](math-digest-swarm-proposal.zh.md)、[`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md)、[`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md)、[`docs/agents/workflow-principles.md`](agents/workflow-principles.md)、[`docs/digest-cost-experience.md`](digest-cost-experience.md)、[`docs/math-digest-p1a-design.md`](math-digest-p1a-design.md)、[`docs/model-passes/mascolell1995microeconomic.md`](model-passes/mascolell1995microeconomic.md) |
| **英文版** | [`docs/math-digest-swarm-large-book-proposal.md`](math-digest-swarm-large-book-proposal.md)（共用决策编号 `B1`–`B7`、审计裁决编号 `A1`–`A21`/`R1`–`R3` 与章节编号 `§0`–`§6`） |

---

## 0. 执行摘要

**目标：** 让 `/zt-math-digest-swarm` 具备稳定消化大部头数学教材（特别是 Walter Rudin《数学分析原理》第 3 版，俗称 Baby Rudin）的能力——逐一核验 `/zt-econ-digest-swarm` 与 `/zt-math-digest-swarm` 每个子智能体的固定任务范围，吸收刚完成的经济学大书 `mascolell1995microeconomic`（Mas-Colell, Whinston & Green 1995，《微观经济理论》）实跑经验，核查 Baby Rudin 在 Scholar Archive 中的入库状态，并给出最小、无逻辑缺陷的改进方案。

经 Astra 对源码、两套测试、MWG 留存产物与协调器日志、Rudin 本地文件及 Scholar Archive 数据库进行只读审计并逐条核验后，核心结论如下：

1. **两套蜂群通过 [`zt_digest_swarm_core.py`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py) 共享约 70% 阶段，大书放大时暴露出三处具体问题（并非都需要改代码）：**
   - **第 3c 步架构师派发（`B1`）：** `models-start` 默认可连续认领 `--take 64 --max-batches 32` 个新单元，且在断点恢复时还会先恢复全部未过期持有单元；随后 [`cmd_models_architect_jobs`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L2724-L2792) 把全书所有 `todo` 单元拼进**单个** `#models-architect` 任务。与此同时，[`cmd_models_finish`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3544-L3549) 会检查整本 `models` 层的全局门禁，只要仍有未完成单元就会返回退出码 `1`——因此若简单把 `models-start` 默认参数改成 `--take 16 --max-batches 1`，不仅会破坏现有经济学回归测试（`test_math_models_start_claims_more_than_one_block_and_passes_docs`），还会导致中间波次 `models-finish` 必定失败。正确改法是保留 `models-start` 认领与门禁语义，改为**在架构师发包阶段限定单包规模**（或在确需分波提交时把“本波提交成功、尚有后续”与“整书完成”区分开），并统一计入恢复单元与新认领单元。
   - **第 2a 步阅读笔记切片（`B2`）：** `cmd_layer` 对 `digest` **已经**支持 `--slices-out --max-concurrent 12`（走 `_build_layer_slices_manifest` 通用切片分支，[`zt_digest_swarm_core.py:1562-1706`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L1562-L1706)），每组 1 片、每波 ≤12 并发。无需新增 Python 参数或把 `--workers` 改为 `None`，只需在数学技能文档与作业地图中将 `--jobs-out ... --slices-out ... --max-concurrent 12` 固定为唯一标准路径（按书名和作业 ID 关联完整作业字段）。
   - **4 位数术语行号正则 Bug（`B3`）：** [`E:\zet\scripts\book-digest\term-steps.ps1:270`](file:///E:/zet/scripts/book-digest/term-steps.ps1#L270) 仍写着 `^(.+-r\d{3}-).*$`，术语达到 `>= 1,000` 条（`r1000+`）时会漏掉数学术语自审结论文件的自动绑定。
2. **`mascolell1995microeconomic` 实跑经验（`1,286,427` 字符、`264` 组、`65` 个模型、`1,266` 条术语、`380` 篇引文、`5,406` → `5,484` 张卡）：**
   - 第 3c 步分 4 波推进（`17 + 16 + 16 + 16`）验证了约 16 个模型/波在调度上可行（第 1 波完成 `17` 个，4 波累计完成 `64/65` 个，仅 `67|b` 单独 `-Rebuild`），但第 1 波结束时 `models-finish` 因整书尚余 48 个未完成模型而返回 `exit 1`；且该分波只说明可行性，并无对照质量数据。
   - 实跑暴露的真实大书阻塞项：(a) 第 4b 步 `term-steps.ps1:270` 漏绑 `234` 个 4 位数自审结论；(b) 第 5b 步 `skeleton` 第 `177` 组因原生 [`skeleton.rs:314-318`](file:///E:/zet/tools/zt-digest/src/skeleton.rs#L314-L318) 拼接目录行前缀后达 `42` 字（超过 `40` 字 R2 上限）而失败，Python `verify-skeleton` 却未检查目录行；(c) 超过 `1,000` 张卡的术语子树触及 `240s` `zt-digest call` MCP 超时（`15` 对交换/`30` 卡的分块 `reorder` 试验同样在 **`242.5s` 超时**；仅直连 `zt` MCP 的整子树原子 `reorder` 在 `548.6s` 成功，`tail-lists` 移动术语表重写 `57,968` 条链接宏耗时 `254.6s`）；(d) `2` 张无编号装饰性分部插图（`kind: "logo"`）导致 `verify_report.json` 在账本全部 `settled`、0 占位符、0 断链的情况下仍报 `ok=false, quality_complete=false, gaps=2`。
3. **Baby Rudin 尚未入库 Scholar Archive（`E:\google_scholar_archive\data\archive.sqlite3`）：** `works` 与 `work_files` 中均无 Rudin 记录。本地现有全书 PDF（[`E:\Principles of Mathematical Analysis Third Edition.pdf`](file:///E:/Principles%20of%20Mathematical%20Analysis%20Third%20Edition.pdf)，`2,067,761` 字节，约 330 页）以及 11 月 23 日预留的第 1–3 章双语 OCR 切片（[`Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3.aligned.zh-bilingual.md`](file:///E:/OCR_Bilingual/Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3/Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3.aligned.zh-bilingual.md)，`248,225` 字符、`5,823` 行、`80` 个标题）。此外，`/zt-math-digest-swarm` 目前仅有单元测试，尚未跑过第 1–3 章隔离副本盒试点，且试点必须同时隔离 **ZT 盒（`D:\zt-test\...`）与 Scholar Archive 目标（`explain-save`）**。
4. **全书级数学步骤与单书例外项（`B4`、`B7`）：** `step_notation`（`math.rs:1395`）按文件顺序扫描 `"引入记号的句子"`，全球计数满 `200` 即截断（Rudin 第 1–3 章原文就已匹配 `56 + 93 + 71 = 220` 行，第 200 条停在第 5,379 行）；此外 `terms-merge`、`organize`、`skeleton` 等 `[*]` 单书阶段与 `math-theory`（`chunks(4)`）、`figures`/`bridge` 均受整书体积影响，须先在试点中按实际字节与条目数实测，再决定是否调优。

### 核心决策汇总（`B1`–`B7`）

| 编号 | 决策项 | 涉及范围 | 裁决后方案 |
|---|---|---|---|
| **`B1`** | **在不破坏认领/门禁的前提下约束 `#models-architect` 单包规模** | `zt_digest_swarm_core.py`（`cmd_models_architect_jobs`）、`SKILL.md`、`job-map.md` | 保留 `models-start` 默认参数（`--take 64 --max-batches 32`）与 `models-finish` 全局门禁语义；改为在**架构师发包侧**限制单个 `#models-architect` 包的 `todo` 单元数（同时计入恢复单元与新认领单元，例如上限 16），或显式区分波次提交与整书完成。补测 17 单元与断点重进恢复场景。 |
| **`B2`** | **第 2a 步 `digest` 直接复用现有 `--slices-out` 保持 1 组/节点** | `zt-math-digest-swarm` `SKILL.md` 与 `job-map.md`（零代码膨胀） | 统一使用已有的 `layer digest start --jobs-out ... --slices-out ... --max-concurrent 12`（按书名和作业 ID 关联完整作业），不修改 `pack_buckets` 或增加 `workers=None` 兼容风险。 |
| **`B3`** | **修复 4 位数术语自审结论绑定正则** | `E:\zet\scripts\book-digest\term-steps.ps1:270` + `term-steps.tests.ps1` | 将 `^(.+-r\d{3}-).*$` 改为 `^(.+-r\d+-).*$`。在 `term-steps.tests.ps1` 用带作业前缀的真实文件名（`t1000-r999-self.json`、`t1000-r1000-self.json`）验证当前轮绑定与相邻行隔离。直接从仓库生效，无需重编 Rust。 |
| **`B4`** | **先按印刷章实测 `math-notation`，再决定是否改 Rust** | `E:\zet\tools\zt-digest\src\math.rs:1388-1407` | 先在准备好的 Rudin 试点上按印刷章统计 `notation/job.md` 候选数与字节数。若确认后章被截断，再将固定预算优先平均分配给各非空章，而非按文件顺序硬截或每节 `20` × 全局 `250`。 |
| **`B5`** | **补齐第 5b 步目录行检查，并按真实 MWG 恢复路径更新排障手册** | `verify-skeleton` / `skeleton.rs`、`quality-and-recovery.md` | 第 5b 步以原生 `skeleton -Step apply` 演练作为验收门槛（拦截类似第 177 组的目录行 R2 超长）；删除会超时的“分块 `reorder`”建议，改为超时后先核对回执与当前树、保留预览确认并给出直连 MCP 实证；同时记录 Boundary 中断对账与第 4a/3g 步 7,200 秒租约提示。 |
| **`B6`** | **先用全隔离的 ZT + Scholar 目标完成 Rudin 第 1–3 章试点** | Scholar Archive + `D:\zt-test\...` | 先把第 1–3 章切片明确标注为第 3 版选章并入库至**隔离的** Scholar Archive 测试目标（同时隔离 ZT 测试盒 `D:\zt-test\...`），跑通第 0–6.5 步并核验 `math-digest-p1a-design.md` 的独立验收门禁（140 个正文编号项、75 道习题、定理 1.19 附录证明关联、`blocking == 0`），记录启用/排除层，再做全书 OCR 与消化。 |
| **`B7`** | **如实记录单书/多单元阶段的实际输入体量与内存延迟** | `terms-merge`、`organize`、`skeleton`、`3c`/`3e`/`3f`/`5-pre`/`5c`/`5d`/`6c-2` | 在试点中实测 `terms/merge.json`、`skeleton/job.md`、`organize/survey.md`、Figures `list.md`、Bridge `eligible/selected/omitted` 及 `math -Step check` 耗时与峰值内存，承认单书例外而非统称“轻量 JSON”。外部创意技能（`zt-literature-organize`、`zt-model-illustrate`、`zt-term-sync`）继续解耦。 |

---

## 1. 经济学 vs. 数学蜂群作业地图对比与完整任务范围表

### 1.1 两套工作流结构对比

两套技能共用 `zt_digest_swarm_core.py`、`ZtBatchSession`、UTF-8 无 BOM 门禁、协调器串行提交以及 `gemini-4-hydrogen-high` 并行执行器：

- **完全共享机制：** `0a` 预检备份、`0b` 插图预解读、`1a-1` 术语探索、`1a-2` 参考文献表读取、`1b` 术语合并、`2a` 核心阅读笔记（按档案切换指令）、`2b` 组级离线卡检、`3c-1..9` 角色隔离模型编译器 + 推导解释、`4a` 全书卡检周期、`4b` 链接 + 引用卡 + 术语卡（第 4c 步 `link-check` 均已永久移除）、`5a` 整理、`5b` 骨架、`5c` 图表匹配、`5d` 跨书关联 + 术语链接、`6a–6d` 审计/定稿/清理/核验、`6.5` 尾表放置。
- **经济学专属：** `2.5` `#model-map`（**每书 1 次 Gemini 4 Neon Medium**）、`3a` 事件、`3b` 发现、`3d` 证据链接、`7a–7d` 内化模型后处理通道（`post-triage`、`post-hygiene`、`post-import`、`post-dialogue`、`post-report`）。
- **数学专属：** `0d-1` `#math-index` + `math-index-join`（含条件修复波）、`0d-2` `math-skeleton-apply`、`0d-3` `#math-notation`、`3e` `#math-boundary` + 独立 `#math-boundary-review`、`3f` 独立 `#math-proof`（含修复波）、`3g` `models-explain-drain`、`5-pre` `#math-theory`（第 4b 步与第 5a 步之间）、`6c-2` `math-check`（在 `finalize -Step final` 之后、`cleanup-run` 之前，并在 `6d` 核验 `math_audit["blocking"] == 0` 及 `6.5` 后运行只读 `math -Step check`）。

### 1.2 完整作业地图（区分硬上限、软打包目标与单书例外）

标注 `[*]` 为按**整书**（或整批）计量的例外项；标注 `(~)` 为**软打包目标**（遇到不可拆分的组/节或超长末行时可略超目标）。

| 步骤 | 阶段 | 执行角色与模型 | 单节点 / 单作业任务范围 | 边界性质 | 限制来源 |
|---|---|---|---|---|---|
| **0a** | 预检与备份 | 协调器（`0 LLM`） | 整批清单 | 确定性 | `preflight --backup --dry-run` |
| **0b** | 插图预解读 | `#figure-explain`（Hydrogen High） | **≤8 张图** | 硬上限 | `IMAGES_PER_JOB = 8`（`figure_explain.rs:25`） |
| **0c** | 预处理 | 协调器（`0 LLM`） | 每书 1 次（~25k 字符、≤3 节/组） | 软目标 `(~)` | `--max-chars 25000 --max-units 3` |
| **0d-1** | 命题定位 *(数学)* | `#math-index`（Hydrogen High） | **1 个切片（~30k 字符，整组打包）**；波次 ≤12 | 软目标 `(~)` | `-IndexChars 30000`（`math.rs:535`） |
| **0d-2** | 数学骨架 *(数学)* | 协调器（`0 LLM`） | 每书 1 次 | 确定性 | `math-steps.ps1 -Step skeleton` |
| **0d-3** | 全书符号表 *(数学)* | `#math-notation`（Hydrogen High） | **1 本书[*]**（≤80 组有效符号-释义） | 单书例外 / 硬行数上限 | `MaxSymbols = 80`（`math.rs:709,2865`） |
| **1a-1** | 术语探索 | `#terms-explore`（Hydrogen High） | **1 个分段（~30k UTF-16 字符，整节打包）**；波次 ≤12 | 软目标 `(~)` | `-ExploreChars 30000`（`terms.rs:360`） |
| **1a-2** | 参考文献表读取 | `#cited-list`（Hydrogen High） | **1 条目 = 4 段 `then` × ~60 行 / 12k 字符**（单行超限可达 75 行/15k） | 软目标 `(~)` | `cited.rs:519` |
| **1b** | 术语合并 | `#terms-merge`（Hydrogen High） | **1 本书[*]**（全书候选词；全新上下文；波次 ≤12） | 单书例外 `[*]` | 每书 1 个合并任务 |
| **2a** | 核心阅读笔记 | `#digest`（Hydrogen High） | **1 组（~25k 字符，≤3 节）**，使用 `--slices-out`（`B2`） | 软目标 `(~)` | `prepare` + `_build_layer_slices_manifest` |
| **2b** | 组级离线卡检 | 协调器（`0 LLM`） | 按组离线校验 | 确定性 | `layer cards start` |
| **2.5** | `model-map` *(经济)* | `#model-map`（**Neon Medium**） | **1 本书[*]**（只读 JSON 映射） | 单书例外 `[*]` | 每书 1 个数据包 |
| **3a–3b** | 事件 / 发现 *(经济)* | `#events-findings`（Hydrogen High） | **3 组/任务**（发现每组 ≤16 候选，合计 ≤48/任务） | 硬上限 | `-GroupsPerJob 3`、`finding.rs:11` |
| **3c-1** | 模型/单元简报 | `#models-brief`（Hydrogen High） | **1 个模型 / 数学单元** | 硬上限 | `brief-job.md` |
| **3c-2** | 模型架构师 | `#models-architect`（Hydrogen High） | **1 本书的就绪批次[*]** *(按 `B1` 限制单包规模)* | 单书/批次例外 `[*]` | `cmd_models_architect_jobs:2781` |
| **3c-3..8** | 模型写手（填充/推导/拆分/收口/解释） | `#models-writer`（Hydrogen High） | **1 个模型 / 数学单元** | 硬上限 | 单单元 `ALLOW` / `explain` |
| **3c-5** | 独立审校 | `#models-reviewer`（Hydrogen High） | **经济：** ≤12 分卡/包 · **数学：** **1 单元全部 `推导` 目标**（全新上下文） | 单元级（目标数不封顶） | `compiler.rs:4144,2059` |
| **3c-9** | 模型完成提交 | 协调器（`0 LLM`） | 按书串行提交 | 确定性 | `models-finish --strict-head-r2` |
| **3d** | 证据链接 *(经济)* | 协调器（`0 LLM`） | 每书 1 次 | 确定性 | `evidence-link` |
| **3e** | 数学边界 *(数学)* | `#math-boundary` + `#math-boundary-review` | **写：** **≤4 单元/任务** · **审：** **同批次全部 `补` 分卡** | 单元/批次级 | `math.rs:1536,1698` |
| **3f** | 数学证明核对 *(数学)* | `#math-proof`（Hydrogen High） | **≤4 个正式结果/任务**（需要时 +1 轮修复波） | 单元级 | `math.rs:1962` |
| **3g** | 独立解释排空 *(数学)* | `#models-writer`（Hydrogen High） | **1 个 explain 单元** | 硬上限 | `models-explain-drain` |
| **4a** | 全书卡检周期 | `#card-cycle`（Hydrogen High） | **~40 张卡**分 **≤12 卡 `then` 段**（超大单组不拆）；孤立卡 **16**；修复 **8** | 软组/硬修复上限 | `card.rs:3502` |
| **4b-1a** | 链接补全 | `#step4b-link-cited`（Hydrogen High） | **≤3 组**或 **~30 个缺口**（单组超 30 缺口不拆） | 软目标 `(~)` | `Join-LinkJobs`（`layer-steps.ps1:165`） |
| **4b-1b** | 引用文献卡 | `#step4b-link-cited`（Hydrogen High） | **≤48 篇文献 = 4 `then` × ≤12 篇** | 硬上限 | `-PerJob 12, 4 msgs` |
| **4b-2** | 术语卡 | `#step4b-term-cards`（Hydrogen High） | **概念：** **≤48 条（4 × 12）** · **数学：** **≤2 条** + 自审 | 硬上限 | `-PerJob 12 -MathPerJob 2` |
| **5-pre** | 数学理论卡 *(数学)* | `#math-theory`（Hydrogen High） | **1–4 张理论卡**（`chunks(4)`），≤7 主要结果，含全章排序与定理/定义开头 | 硬卡数/可变体积 | `math.rs:2366-2395` |
| **5a** | 整理决策 | `#organize`（Hydrogen High） | **1 本书[*]**（主旨 ≤40 字，仅写审校意见） | 单书例外 `[*]` | `organize/survey.md` |
| **5b** | 骨架生成 | `#skeleton`（Hydrogen High） | **1 本书[*]**（摘要 ≤31 字；目录行 ≤40 字） | 单书例外 `[*]` | `skeleton.rs:204,315` |
| **5c** | 图表匹配 | `#figures`（Hydrogen High） | **≤80 张卡/任务** + **全书 `list.md`** | 硬卡数 + 全书表 | `figures.rs:615,656` |
| **5d-1** | 跨书桥接评审 | `#bridge`（Hydrogen High） | **≤12 个源卡/任务**（全书上限 60 源卡 × ≤5+2 候选） | 硬作业上限 / 60 源卡上限 | `bridge.rs:574,688,731` |
| **5d-2** | 术语链接 | 协调器（`0 LLM`） | 每书 1 次（等全批 Bridge 完成后） | 确定性 | `second_cards_changed == 0` |
| **6a–6d** | 审计、修复、定稿、核验 | `#card-cycle`（`6b` **≤8 卡/任务**）；余 `0 LLM` | 修复 **≤8 卡/任务**；`6c-2` `math-check`（`0 LLM`） | 硬修复上限 | `PerJob = 8`；`math_audit["blocking"] == 0` |
| **6.5** | 尾表放置 | 协调器（`0 LLM`） | 每书 1 次（双表任一 >1,000 或合计 >1,900 拆两批；单表 >2,000 上报） | 2,000 卡重命名硬限 | `zt_digest_swarm_core.py:4821,4854`、`batch.rs:47` |
| **7a–7d** | 模型后处理 *(经济)* | `#post-hygiene`/`#post-import`（**1 书[*]**）；`#post-dialogue`（**≤12 对/消息**） | `12` 对/消息 + 协调器强制复核 | 单书 `[*]` / 硬上限 | `pairs.slice(i, i + 12)` |

---

## 2. 《微观经济理论》（`mascolell1995microeconomic`）大书实跑经验

工作区与 Scholar Archive 中刚于 2026-11-30 – 2026-12-01 完成的大部头经济学教材为 Mas-Colell、Whinston 与 Green（1995）《**微观经济理论**》（`mascolell1995microeconomic`，`wid=26566`、`fid=83`，预处理后 `1,286,427` 字符、`264` 组、`65` 个模型、`1,266` 条术语、`380` 篇参考文献，初版 `5,406` 张卡，经外部 `zt-literature-organize` 重组为 `5,484` 张卡）。*（`Books/Macro (Kaplan)` `wid=30030`/`fid=2403` 尚未进行过消化。）*

该次运行留存的产物与协调器日志给出了 7 条直接经验：

1. **第 0 步原文规范化必不可少：** `prepare` 演练检出 4 处覆盖省略旗标（核对原文后判定忠实）、22 处误标 `# ` 的目录行，以及缺失/截断的节标题（`Preface`、`19.F` 等），均在正式启动前修复并重新关联到 Scholar Archive。
2. **第 2a 步与第 3c 步的分波实际表现：**
   - 第 2a 步对 `264` 组使用了 `55` 个 Digest 桶（约 4–5 组/节点），而非 1 组/节点；切回 `--slices-out` 后可稳定实现每组一片。
   - 第 3c 步用 `--take` 跑了 4 波（`17 + 16 + 16 + 16`）：第 1 波提交 `17` 个模型（但因整书尚余 `48` 个未完成模型，`models-finish` 返回 `exit 1`），四波合计提交 `64/65` 个，仅 `67|b` 因分面调整单独 `-Rebuild`。这证明了约 16 模型/波在调度上可行，但并未做不同规模下的质量对比实验。
3. **第 4a 步大波次中的静默停滞（`50` 个任务）：** 节点 `cb1-10` 完成 `fix-19` 后在 `waiting` 状态停滞，未继续 `fix-20`；`progress --jobs` 及时定位缺失输出，退休 `cb1-10` 并由替补 `cb2-1` 完成了 `fix-20` 与 `fix-21`。
4. **4 位数术语编号正则 Bug（`term-steps.ps1:270`）：** 当术语达 `1,266` 条（`>= 1,000`）时，`$stem -replace '^(.+-r\d{3}-).*$', '$1'` 无法匹配 `r1000+` 自审文件，导致 `234` 个已通过的 `{"ok":true}` 结论未能自动绑定，必须人工补绑并重开 `132` 个单元。
5. **第 5b 步目录行 R2 拦截（第 `177` 组）：** `verify-skeleton` 只检查 `models` 与 `events`，未覆盖原生 [`skeleton.rs:314-318`](file:///E:/zet/tools/zt-digest/src/skeleton.rs#L314-L318) 对每条组目录行（`- 第 N 组（<chapter>）：<says> → [[anchor]]`）的 40 字 R2 校验。MWG 第 `177` 组仅固定前缀就占 `42` 字，直接卡住了 `sk-1`。
6. **超过 `1,000` 张卡子树触发 `240s` MCP 超时（`place.rs` 与 `tail-lists`）：**
   - `term-cards -Step apply` 在 `1|b`（`1,266` 个子卡）调用 `reorder_side` 时超时（`>240s`），原因是 [`src/place.rs:528-531`](file:///E:/zet/src/place.rs#L528-L531) 对所有占位子槽位逐一调用 `shift`。后续尝试 `15` 对交换（移动 `30` 张卡）的分块 `reorder` 试验**同样在 `242.5s` 超时失败**，且 `reorder_side` 要求必须传入完整兄弟列表。最终通过直连 `zt` MCP 执行整子树原子 `reorder` 耗时 `548.6s` 成功。
   - `tail-lists` 移动 `1|b`（`1,278` 张卡、重写 `57,968` 条链接宏）触发同样 `240s` `zt-digest call` 超时；直连 `zt` MCP `move_span` 耗时 `254.6s` 完成。须严格区分三个独立阈值：尾表双移动拆批线（单表 `>1,000` 或两表之和 `>1,900`）、单次 `apply_batch` 重命名/删除硬上限（`2,000` 卡，`src/batch.rs:47`），以及随链接重写时间波动的 `240s` MCP 单次传输超时（`mcp.rs:89`）。
7. **账本全部结清 ≠ 质量核验通过（`gaps=2`）：** MWG 的 `2,170` 个账本单元全部结清、0 占位符、0 断链，但 [`verify_report.json`](file:///D:/zt-digest/mascolell1995microeconomic/swarm-artifacts/verify_report.json) 仍为 `ok=false, complete=false, quality_complete=false, gaps=2`——因为 `2` 张无编号装饰性分部插图被 [`figures.rs:332`](file:///E:/zet/tools/zt-digest/src/figures.rs#L332) 归为 `kind: "logo"` 而不分配引用，进而被 [`finalize.rs:1363`](file:///E:/zet/tools/zt-digest/src/finalize.rs#L1363) 判为 `unmatched`。仅在第 0b 步识别为 `logo` 并不能消除 `verify` 缺口。

---

## 3. Baby Rudin 在 Scholar Archive 中的就绪状态

核查 `E:\google_scholar_archive\data\archive.sqlite3`（`works` 与 `work_files`）确认：

- **尚未入库：** Scholar Archive 中目前**没有** Rudin / *Principles of Mathematical Analysis* 的任何著作或文件记录（无 `wid`/`fid`）。
- **磁盘现有文件：**
  - 全书 PDF：[`E:\Principles of Mathematical Analysis Third Edition.pdf`](file:///E:/Principles%20of%20Mathematical%20Analysis%20Third%20Edition.pdf)（`2,067,761` 字节，约 330 页）。
  - 第 1–3 章试点双语 OCR：[`Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3.aligned.zh-bilingual.md`](file:///E:/OCR_Bilingual/Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3/Rudin_1976_Principles_of_Mathematical_Analysis_ch1-3.aligned.zh-bilingual.md)（`300,067` 字节、`248,225` 字符、`5,823` 行、`80` 个标题、`28` 处相对图片引用）。

**执行顺序（`B6`）：**
1. **双目标彻底隔离：** 第 0b 步 `figure-explain` 会向 Scholar Archive 写入解释（`explain-save`），而 `pdf-ocr-archive` 默认指向生产档案且把整书列为手工特例。仅复制 ZT 测试盒（`D:\zt-test\...`）无法隔离 Scholar 写入；试点必须**同时隔离 ZT 测试盒与 Scholar Archive 目标/服务**，并明确将第 1–3 章文件标注为第 3 版的选章切片。
2. **先跑通第 1–3 章复制盒试点：** `/zt-math-digest-swarm` 目前仅通过单测（[`zt-math-digest-swarm-job-map.md`](file:///E:/zet/docs/agents/zt-math-digest-swarm-job-map.md#L10) 标注“试点待跑”）。须在隔离盒跑通第 0–6.5 步，对照 [`math-digest-p1a-design.md`](file:///E:/zet/docs/math-digest-p1a-design.md) 核对独立清单（140 个正文编号项、75 道习题、无编号项、定理 1.19 附录证明挂接、习题与提示回读），并显式记录哪些层启用或排除（若试点关闭 `figures`/`bridge`，不能拿它代表全书的图表/桥接已验收）。
3. **随后完成全书 OCR、入库与正式消化：** 对 330 页全书 PDF 执行 `mineru-windows-ocr` + `pdf-ocr-bilingual-swarm`，手工归档进 Scholar Archive，经 `preflight --dry-run` 清零源码旗标后，再启动全书 `/zt-math-digest-swarm`。

---

## 4. 风险评估与小步更新方案

### 4.1 已核实的大书风险

| 优先级 | 大书 / 全本 Rudin 风险 | 代码证据 |
|---|---|---|
| **高** | **第 3c 步 `#models-architect` 单包可能失控（`B1`）。** 恢复单元 + 新认领单元可能合并成整书级架构师包；直接修改 `models-start` 默认参数又会弄坏中间波次 `models-finish` 与经济学单测。 | [`zt_digest_swarm_core.py:2597-2792,3544`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L2597-L2792)、[`test_zt_econ_swarm.py:2088`](file:///C:/Users/chenx/.gemini/config/skills/zt-econ-digest-swarm/scripts/test_zt_econ_swarm.py#L2088) |
| **高** | **4 位数术语自审结论正则 Bug（`B3`）。** 术语达到 `>= 1,000` 时 `-r\d{3}-` 漏绑结论。 | [`term-steps.ps1:270`](file:///E:/zet/scripts/book-digest/term-steps.ps1#L270) |
| **高** | **第 2a 步漏传 `--workers` 会回退成 12 桶混包（`B2`）。** 改用已有的 `--slices-out --max-concurrent 12` 即可零风险解决。 | [`zt_digest_swarm_core.py:1562-1706,5168`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L1562-L1706) |
| **中** | **第 5b 步目录行 R2 拦截盲区（`B5`）。** `verify-skeleton` 漏检 `chapters` 目录行拼接前缀后的 40 字上限（MWG 第 177 组 `42 > 40`）。 | [`skeleton.rs:314-318`](file:///E:/zet/tools/zt-digest/src/skeleton.rs#L314-L318)、[`zt_digest_swarm_core.py:4003`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L4003) |
| **中** | **`math-notation` 早章截断（`B4`）。** `step_notation` 全局满 `200` 条即停（Rudin 第 1–3 章原文就已匹配 `56+93+71=220` 条，第 200 条在 5,379 行）。 | [`math.rs:1388-1407`](file:///E:/zet/tools/zt-digest/src/math.rs#L1388-L1407) |
| **中** | **单书/多单元大包体量与 7,200 秒租约窗口（`B5`、`B7`）。** `terms-merge`（MWG `272 KB`/`2,299` 行）、`skeleton`（MWG `387 KB`）、Figures 全书 `list.md`、Bridge（`60×5+2` = 每作业最多 `84` 对且截断超过 60 的源卡）、3c `all_targets` 审校、3e/3f 4 单元包、5-pre `chunks(4)`，以及第 4a/3g 步 7,200 秒租约上限、Boundary 写 `state.json` 前中断风险。 | [`figures.rs:615`](file:///E:/zet/tools/zt-digest/src/figures.rs#L615)、[`bridge.rs:574,688`](file:///E:/zet/tools/zt-digest/src/bridge.rs#L574)、[`math.rs:1680-1727,2374`](file:///E:/zet/tools/zt-digest/src/math.rs#L1680-L1727)、[`ledger.rs:6767`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L6767) |
| **中** | **整书校验内存/延迟与 `240s` MCP 超时。** `math-check` 汇总全书 `get_model` 与 `chunks(100)` 习题读取；超过千卡子树易撞 `240s` 超时。（注：`t-100.json` **无**两位数上限，[`ps.rs:439`](file:///E:/zet/tools/zt-digest/src/ps.rs#L439) 与 [`zt_math_swarm.py:456`](file:///C:/Users/chenx/.gemini/config/skills/zt-math-digest-swarm/scripts/zt_math_swarm.py#L456) 均原生兼容 ≥100。） | [`math.rs:2614,2656`](file:///E:/zet/tools/zt-digest/src/math.rs#L2614)、[`mcp.rs:89`](file:///E:/zet/tools/zt-check/src/mcp.rs#L89) |

### 4.2 小步更新清单

1. **修复 `term-steps.ps1:270`（`B3`）：** 单行把 `-r\d{3}-` 改为 `-r\d+-`，并在 `term-steps.tests.ps1` 补 `t1000-r999-self.json` / `t1000-r1000-self.json` 与轮次新鲜度测试（从仓库直接运行，无需重编 Rust）。
2. **修复 `zt_digest_swarm_core.py` 架构师发包边界（`B1`）：** 保留 `models-start` 默认参数与 `models-finish` 门禁契约，在 `cmd_models_architect_jobs` 侧对过滤后的 `todo` 单元（含恢复与新认领）切分/限制架构师包规模，或显式区分波次提交与整书完成状态；同步更新两份作业地图与测试。
3. **更新 `zt-math-digest-swarm` 文档与操作守则（`B2`、`B5`、`B6`、`B7`）：** 第 2a 步改用 `--slices-out --max-concurrent 12`；第 5b 步强制跑原生 `skeleton -Step apply` 演练；删去失败的分块 `reorder` 建议，写明超时对账、`state.json` 断点对账、7,200 秒租约提示及双目标隔离试点要求。
4. **试点实测后再决定是否改 Rust（`B4`）：** 先在第 1–3 章 Rudin 试点上实测 `notation/job.md` 分章分布、`math-check` 峰值内存与耗时、`list.md` 与 Bridge `omitted` 统计，再决定是否调整 `math.rs` 或 `place.rs`。

---

## 5. 验收与发布检查清单

1. **PowerShell 与编排框架测试（`B3`）：** 运行 `Invoke-Pester E:\zet\scripts\book-digest\tests\term-steps.tests.ps1`（含 `r999`/`r1000` 夹具）及 `node E:\zet\scripts\book-digest\tests\framework-harness.mjs`。
2. **蜂群核心与双变体单测（`B1` 及共享逻辑变动时）：** 运行 `python3 test_zt_math_swarm.py` 与 `python3 test_zt_econ_swarm.py`（覆盖恢复+新认领架构师封顶、`digest` 13 组 `12+1` 切片波次、以及经济学 `[64, 1]` 回归）。同步更新 `zt-math-digest-swarm-job-map.md` 与 `zt-econ-digest-swarm-job-map.md`。
3. **Wiki 与 Rust 发布规范（仅在改动对应代码时）：** 运行 `node ~/.claude/skills/project-wiki/scripts/wiki.mjs check` 确保 0 陈旧块；若后续确实修改 `math.rs`/`place.rs`，须按 [`workflow-principles.md`](file:///E:/zet/docs/agents/workflow-principles.md#L195-L207) 跑 `cargo test` 并重编部署。
4. **隔离副本盒 Rudin 第 1–3 章试点（`D:\zt-test\...` + 隔离 Scholar 目标）：** 核对 `preflight --backup --dry-run`、140 个正文项与 75 道习题独立清单、定理 `1.19` 附录证明挂接、第 2 章习题提示回读、`verify` 退出码 `0`、`math_audit["blocking"] == 0`、`tail-lists` 通过，并记录启用/排除层及体量/内存数据后再跑全书。

---

## 6. Astra 独立审计与裁决记录（`A1`–`A21`、`R1`–`R3`）

Astra（`gpt-6.2-astra`，`reasoning_effort="high"`，标准层级；会话 `01a236c7-939d-7722-b367-d49b01664c9a`）对初稿及相关源码、测试、MWG 产物/日志、Rudin 本地文件与 Scholar Archive 数据库进行了只读对抗审计，共提出 21 条发现（`#1`–`#21`）。经逐条对照源码与日志核实后全部裁决如下：

### 6.1 采纳项（`A1`–`A21`）

| Astra `#` | 严重级别 | 源码/日志核实 | 裁决与修改 |
|---|---|---|---|
| **#1–#3** | `BUG` | 属实（`zt_digest_swarm_core.py:2597,2636,2781,3544`；`test_zt_econ_swarm.py:2088`；MWG `L1469`） | **采纳（`A1`–`A3`）：** 重设计 `B1`，保留 `models-start` 默认参数与 `models-finish` 门禁，改为约束恢复+新认领后的架构师发包粒度。 |
| **#4** | `OVERDESIGN` | 属实（`zt_digest_swarm_core.py:1562-1706,5168`） | **采纳（`A4`）：** 撤回 `B2` 新增参数与 `workers=None`，直接复用现有 `layer digest start --slices-out --max-concurrent 12`。 |
| **#5** | `BUG` | 属实（`term-steps.ps1:212,267-271`；`term_cards.rs:3178`） | **采纳（`A5`）：** 保留单行正则修复 `B3`，并在 §5 使用带作业前缀的 `t1000-r999/1000-self.json`。 |
| **#6** | `INCONSISTENCY` | 属实（MWG `L446,L3200,L3335,L3347`） | **采纳（`A6`）：** 修正 §2 MWG 事实（55 Digest 桶、第 1 波 17 个、四波合计 64/65、`fix-19`/`fix-20` 属同节点不同作业），明确 16 仅为可行性基线而非质量对照实验。 |
| **#7** | `BUG` | 属实（`math.rs:69,709,1369,1388`；Rudin 1–3 原文 `56+93+71=220`，第 200 条在 L5379） | **采纳（`A7`）：** 撤销拍脑袋的“每节 20 × 全局 250”，改为先按印刷章实测后再决定按章分配预算。 |
| **#8–#9** | `BUG` / `INCONSISTENCY` | 属实（MWG `L4293,L4315,L4535`；`place.rs:512-531`；`batch.rs:47`；`mcp.rs:89`） | **采纳（`A8`–`A9`）：** 删除失败的分块 `reorder` 建议（实测 `242.5s` 超时），严格拆清 1,000/1,900/2,000 卡阈值与 240s MCP 超时。 |
| **#10** | `BUG` | 属实（`figures.rs:332`；`finalize.rs:1363`；`verify_report.json:14`） | **采纳（`A10`）：** 如实写明 MWG 因 2 个 `logo` 缺口导致 `verify` 报 `ok=false`、`gaps=2`，且第 0b 步标 `logo` 无法跳过 `verify`。 |
| **#11–#12** | `GAP` | 属实（`pdf-ocr-archive/SKILL.md:8,97`；`math.rs:593,2800`；`math-digest-p1a-design.md:165-169`） | **采纳（`A11`–`A12`）：** `B6`/§5 增加双目标隔离、Rudin 第 1–3 章独立清单门禁与启用/排除层显式记录。 |
| **#13** | `BUG` | 属实（`skeleton.rs:314-318`；`zt_digest_swarm_core.py:4003`；MWG `L4355`） | **采纳（`A13`）：** 补充 MWG 第 177 组目录行 R2 失败记录，并在 `B5` 要求原生 `skeleton -Step apply` 演练验收。 |
| **#14–#16** | `GAP` / `INCONSISTENCY` | 属实（MWG `merge.json`/`skeleton/job.md`/`organize/survey.md`；`cited.rs:519`；`card.rs:3502`；`finding.rs:11`；`math.rs:1536,1962,2374`；`compiler.rs:4144`） | **采纳（`A14`–`A16`）：** 在 §1.2 区分硬上限、软打包目标与单书例外，补齐 MWG 实际输入字节数及 4 单元/`all_targets` 说明。 |
| **#17–#20** | `GAP` | 属实（`zt_digest_swarm_core.py:3400,3598,3632`；`ledger.rs:6767`；`math.rs:1680-1727,2614,2656`；`figures.rs:615`；`bridge.rs:574,688`；`ps.rs:439`） | **采纳（`A17`–`A20`）：** 补充 7,200 秒租约窗口、Boundary `state.json` 中断对账、Figures `list.md` 与 Bridge `60×5+2` 放大行为、整书内存延迟测量，并确认 `t-100` 无两位数限制。 |
| **#21** | `INCONSISTENCY` | 属实（`workflow-principles.md:195-207`） | **采纳（`A21`）：** 补齐中文版文档链接、`framework-harness.mjs`、`term-steps.tests.ps1`、`wiki.mjs check` 与经济学地图同步要求。 |

### 6.2 驳回的过度设计 / 过度防御建议（`R1`–`R3`）

根据 [`workflow-principles.md`](file:///E:/zet/docs/agents/workflow-principles.md)（“保持简单 / 不要过度构建”），对上述部分发现所隐含的重型扩展予以驳回：

1. **驳回 `R1`（针对 `#17` 在 Python 中新增波次自动续租后台逻辑）：** 第 4a 步 `cards-book` 已自带 `lease_until <= now + 60` 显式检查（`zt_digest_swarm_core.py:3632`），超期后通过 `ledger reclaim` 即可干净恢复（MWG 已验证）。在协调器里额外堆叠自动续租机制属于过度构建，记录 7,200 秒窗口与 `reclaim` 恢复路径即可。
2. **驳回 `R2`（针对 `#10` 在本轮小步提案中改动 `figures.rs`/`finalize.rs` 豁免 `logo`）：** 保持 `verify` 的 `gaps == 0` 门禁严格性是正确的，且修改 Rust 图表与定稿契约超出本轮小步更新范围；如实记录 MWG 行为即可，除非负责人明确要求另案修改。
3. **驳回 `R3`（针对 `#18` 在 Python 中编写专门的 Boundary 存档反推重建器）：** 沿用现有 `quality-and-recovery.md:44` 的回执与实卡对账流程并补一条恢复测试已足够；在尚未发生实际试点故障前编写复杂自动反推逻辑属于过度防御。
