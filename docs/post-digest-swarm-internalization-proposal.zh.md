# 提案：将后处理技能（`zt-post-digest`）内化进经济学精读蜂群（`zt-econ-digest-swarm`，Gemini 4 Hydrogen High）

Owner: Xingtong Chen

| 字段 | 内容 |
|---|---|
| **状态** | 已锁定并实施（第一、二阶段）——所有者决策 `S1`–`S8` 全部拍板（2026-11-28）；第三阶段第 3 波 Rust 移植按路线图延后 |
| **日期** | 2026-11-28 |
| **代码基线** | `zt-check 0.24.0`、`zt-digest 0.66.0`、`zt-econ-digest 6.12.13`（Level 2 `formal-v2` + Level 3 `empirical` + 后处理二进制内化第 1–2 波 + `S1`/`S7` 闭环） |
| **实证基线** | **887 次真实 `gemini-4-hydrogen-high` 工作智能体会话记录**（2026-11-18–27）、Astra 对 Hydrogen 蜂群与 Claude Code 模型阶段的质量对照审计（`9479fbf8`）、41 个 Level 2 `formal-v2` 模型的 Hydrogen 重建记录（`0a3e79f3`）、**17 个未经重构的新建 `formal-v2` 模型与新建实证模型（`bell2019tax/4\|a`）的线上只读 `zt-check` 实测**、103 篇论文的 Hydrogen 视觉 OCR 质检报告（`feb7543d`），以及 2026-11-27 10 篇 IOF 论文的 `zt-post-digest` 实测记录（`docs/model-passes/*.md`） |
| **英文版** | [`docs/post-digest-swarm-internalization-proposal.md`](post-digest-swarm-internalization-proposal.md)（共用决策编号 `S1`–`S8` 与章节编号 `§0`–`§8`） |
| **关联文档** | [`docs/econ-digest-efficiency-proposal.zh.md`](econ-digest-efficiency-proposal.zh.md)（`O1`–`O6`）、[`docs/formal-models-proposal.zh.md`](formal-models-proposal.zh.md)（`F1`–`F8`，§9）、[`docs/post-digest-binary-internalization.md`](post-digest-binary-internalization.md)（第 1–3 波）、[`docs/agents/digest-job-map.md`](agents/digest-job-map.md)、[`docs/agents/workflow-principles.md`](agents/workflow-principles.md) |

---

## 0. 执行摘要

**核心判断：** 当前 `zt-post-digest` 中绝大多数低层次重复劳动——以及为何高级模型（Neon / Opus）必须先介入第 1–3 阶段、才能让第 4 阶段（`zt-model-import`）与第 5 阶段（`zt-evidence-dialogue`）启动——源于**两项历史包袱**：
1. **上游模型过拆：** 第 2 步（`digest`）按章节分组把同一模型拆成 5–11 张模型头卡，第 3c 步（`models`）又对碎片头卡分别编译出大量重复分卡。
2. **面向旧版平铺主线设计的 `zt-model-restructure`（第 3 阶段）：** 线上只读 `zt-check` 实测 **17 个刚出精读、从未跑过重构的新建 Level 2 `formal-v2` 模型** 显示，**17/17（100%）已原生通过 `--stage restructure` 与 `--network`**。一旦编译前 `model-map`（`S1`）消除上游过拆，并在 `models-close` 内补齐三处小模板/门禁缺口（`S7`），**第 1 阶段（`fold`）、第 2 阶段（`settings`）与第 3 阶段（`restructure`）对新书而言将全部退出独立后处理序列**。

与此同时，**三项下游技能明确保持在精读工作流之外独立演进**——**`zt-literature-organize`**（仅把纯机械的“术语表与参考文献列表尾置”抽出来内化）、**`zt-model-illustrate`** 与 **`zt-term-sync`**——原因有二：一是后续将专门针对这三项技能进行升级迭代，需要保持模块解耦；二是不同书稿需要创造性的文献树编排以及参数化示意图设计，均应交由更强模型（Neon / Opus）主导。

### 最终锁定的内外边界划分

| 类别 | 技能 / 子任务 | 执行主体 | 状态 |
|---|---|---|---|
| **内化——核心编译前模型统一** | **编译前 `model-map`**（位于第 2 步与第 3c 步之间，按 `O1` 方案 A 替代事后 `zt-model-fold`） | **每篇 1 次 Gemini 4 Neon (Medium) (`gemini-4-neon-medium`) 架构调用** + 确定性分配 + **Hydrogen (High)** 规范编译 | **已达成共识（`S1`）** |
| **退出新书后处理 → 收归第 3c 步编译器** | **对新建 `formal-v2` + `empirical` + `model-map` 文献正式退役 `zt-model-restructure`（第 3 阶段）***（仅保留为旧模型按需修复技能）*；在编译器内补齐实证 `**直觉**` 导语 / `**起点**` / `局限` 锚定，并将 `zt-check --settings`、`--network`、`--skip-shared` 直接接入第 3c 步 `models-close` | **精读编译器（`zt-digest`）+ Hydrogen 第 3c 步***（新书不再需要独立的第 1–3 阶段）* | **已达成共识（`S7`）** |
| **内化——确定性机械尾置** | **术语表（`术语表`）与参考文献表（`参考文献`）尾置放置**（从第 6 阶段剥离：将术语表与参考文献按序置入顶层末尾，0 次 LLM 调用） | 精读工作流内**确定性脚本 / `zt-digest`** | **已达成共识（`S4`）** |
| **内化——Hydrogen 模型后处理尾段（第 7 步）** | **1. 第 4 阶段（限定范围）：`zt-model-import`**（假说/数据连线 + `imports.mjs`，复杂 `manual: copy` 重写升级交接）<br>**2. 第 5 阶段：`zt-evidence-dialogue`**（实证对话；基于当前已同步/书内术语增量评审）<br>*（过渡期在 `S1`/`S7` 上线前保留零搬卡 Settings/Style 轻量兜底；第 4b 阶段 `model-explain` 已彻底移除且不保留备用路径，因第 3c-8 步已完整写出所有推导解释）* | **Hydrogen (High)** 只读 / JSON 草案工作节点 + 确定性协调引擎（`zt_econ_swarm.py`） | **已达成共识（`S2`、`S3`）** |
| **明确保留在精读工作流之外（独立演进）** | **1. `zt-literature-organize`（其余创造性文献树整理）：** 原文分部层级、跨节归并、下级嵌套、总述卡改写/降级<br>**2. `zt-model-illustrate`（第 7 阶段）：** 参数化 SVG/HTML 经济结构图绘制 + 明暗双主题视觉检验<br>**3. `zt-term-sync`：** 跨书等义术语同步*（独立完成后可按需触发增量跨书实证对话）* | **更强模型（Neon / Opus）**——独立保留以承接后续技能更新 | **已达成共识（`S4`、`S5`、`S6`）** |
| **独立双轨总控（`zt-post-digest`）** | **轨道 A（规范新书，`S1`+`S7`）：** 先跑只读 `post-triage` 全绿 → 跳过第 1–3 阶段；核验/补完第 6.5 步 `tail-lists` 与第 4/5 阶段（并处理 `post_digest_handoff.json` 升级项）；执行外部创造性第 6 阶段（`zt-literature-organize`）与形式模型第 7 阶段（`zt-model-illustrate`）。<br>**轨道 B（历史/升级文献）：** 按固定顺序执行完整 7 阶段（`1. 折叠` → `2. 设定` → `3. 重构` → `4–7`），Neon/Opus 完成第 1–3 阶段后可将第 5 阶段（及限定第 4 阶段）交由 `S3` 独立 Hydrogen 子命令接力。 | **更强模型（Neon / Opus）** + 可选 `S3` Hydrogen 接力 | **已达成共识（`S8`）** |

---

## 1. Gemini 4 Hydrogen (High) 真实能力画像（887 次实测会话统计）

### 1.1 近 10 日 887 个 Hydrogen 工作智能体的定量遥测（2026-11-18 至 2026-11-27）

直接从 Antigravity 蜂群环境的 `transcript.jsonl` 统计所有 `gemini-4-hydrogen-high` 工作节点表现：

| 工作角色 | 会话数（`N`） | 平均轮次 | 平均工具调用 | `faults: 0` 次数 | `faults > 0` 重试 | 非零退出命令 | 静默停泊会话数 | 平均输出 Token | 实测评级 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `Step 3c-8: 模型推导解释` | 15 | 8.5 | 14.7 | 36 | **0** | 9 | **0** | 13.8k | **A+（极佳）**——有界任务 + 硬性 `explain-check` |
| `Step 5c: 配图阅读` | 12 | 6.7 | 15.9 | 39 | **0** | 2 | **0** | 17.4k | **A+（极佳）**——有界输入包、复制编号 |
| `Step 1: 术语探索 / 文献表` | 44 | 14.3 | 36.8 | 161 | 2 | 64 | **0** | 23.3k | **A+（极佳）**——结构化抽取与匹配 |
| `Step 5a: 整理决策` | 15 | 9.7 | 19.3 | 6 | **0** | 65 | **0** | 6.9k | **A**——只读 JSON 决策 |
| `Step 5d: 跨书桥接评审` | 16 | 23.8 | 85.3 | 86 | 24 | 34 | **0** | 79.2k | **A**——只读 12 对评审包 |
| `Step 0: 图表视觉解读` | 16 | 90.6 | 176.4 | 127 | 9 | 62 | 3 (19%) | 39.5k | **A**——视觉强，需控制单包大小 |
| `视觉 / OCR 质检审计` | 11 | 81.2 | 253.0 | — | — | 63 | 1 (9%) | 147.2k | **A**——精准抓出表格错位/单数字/箭头反指 |
| `Step 3c-5: 独立复核` | 147 | 12.7 | 31.2 | 418 | 26 | 367 | 3 (2%) | 38.9k | **A-**——仅在**全新上下文**下强 |
| `Step 4b-1/2: 补链/文献/术语卡` | 32 | 31.6 | 128.0 | 411 | 141 | 122 | 2 (6%) | 111.4k | **B+**——依托 `SELF-CHECK` 稳定收敛 |
| `Step 3c-2: 模型架构师` | 46 | 20.8 | 52.7 | 233 | 132 | 71 | **0** | 63.0k | **B+**——有 `validate` + `inventory.json` 时可靠 |
| `Step 2: 精读笔记写作` | 57 | 43.2 | 171.0 | 482 | 86 | 110 | 12 (21%) | 119.8k | **B**——质量稳，但长会话易出现静默停泊 |
| `Step 4a/4c: 卡片与链接质检` | 43 | 24.6 | 46.6 | 157 | 154 | 2 | 2 (5%) | 80.8k | **B**——R2/R4/公式守恒触发重试较多 |
| `Step 3c-3/4/6/7: 模型写卡/修复` | 286 | 21.2 | 39.5 | 1,086 | 171 | **1,336** | **154 (54%)** | 39.9k | **B-**——高命令/JSON 报错率与高静默停泊率 |

### 1.2 决定内化边界的五条 Hydrogen 行为规律

1. **在“封闭分包 + 硬性自检”循环中表现极佳：**
   - `Bridge Judge`（16 次、0 静默停泊）、`Model Explain`（15 次、36/36 零错、0 静默停泊）、`Figure Reader`（12 次、39/39 零错、0 静默停泊）与 `Terms/Cited`（44 次、161/163 一次通过）证明 Hydrogen 非常擅长高并发、有界结构的评审、匹配与受限写作。
   - 在 2026-11-26 的 `formal-v2` 重建（`0a3e79f3`）中，一旦强制实施角色拆分、`inventory.json`、`FM1`–`FM6` 与 `blocking_head_r2`，Hydrogen 稳定完成了 9 篇论文共 **41/41 个 Level 2 形式模型（656 张分卡）**，实现 **Layer 1 故障 0、`zt-check --level formal` 故障 0、断链 0**。
2. **多模态“视觉挑错”很强，但创造性空间绘图与因书制宜的树编排应归更强模型：**
   - 在 103 篇论文质检（`feb7543d`）中，8 个 Hydrogen 工作节点直接看图审查了 **3,224 页 PDF 渲染图与 497 张插图**，准确抓出 `0.435` vs `0.439`、显著性符号 `†` 误作 `*`、`colspan` 错列与流程图箭头反向。
   - 反观 `zt-model-illustrate` 的 `draw.mjs` SVG 坐标排布与 `zt-literature-organize` 的跨节、浮动表、评论附录与总述卡降级/改写，均依赖全局创造性判断，更适合由更强模型（Neon / Opus）执笔。
3. **长链路有状态改树会急剧放大“静默停泊（不发工具调用）”与命令报错风险：**
   - `Model Writer` 有 **54%（154/286）** 的会话出现过静默停泊回合（13 次需协调器人工唤醒），且累计出现 **1,336 次非零退出命令**（含 105 次 JSON 解析报错、13 次 UTF-8 BOM 报错）。
   - **架构铁律：** 绝不让 Hydrogen 直接写临时脚本执行多批次有状态搬树（`apply_batch`、停放子树、屏蔽链接、改型、追踪重命名映射、`delete_card into`）。Hydrogen 始终只用 `write_file` 输出**无 BOM 的声明式 JSON/JSONL 草案**，全部入库修改由确定性协调器（`zt_econ_swarm.py` + `zt-digest`/`zt-check`）串行提交。
4. **角色混杂会导致对抗性审查失效（Astra 审计 `9479fbf8`）：**
   - 早期单会话 Hydrogen 兼任简报、规划、写卡与复核时，形式复核纠错率跌至 **0.0%（57 项全部放行 `ok`，而 Claude/DeepSeek 为 31.6%）**，且漏检了科学计数法 `-3.4e-3` 被截断为 `-3.4` 的严重错误。
   - **架构铁律：** 所有内化的后处理判断任务必须在**全新上下文、单一角色、固定有界分包**（如每包 `<= 12` 对候选或 `1` 份紧凑的整书引入/规范化任务包）内运行，严格遵守 `zt-econ-digest-swarm` 的“单执行者任务范围不变（Invariant Executor Task Range）”原则。
5. **中文学术长句惯性容易引发 R2/R3/R22 漂移，必须机检前置拦截：**
   - Astra 实测 Hydrogen 生成的中文学术句密度更高（未硬拦截 R2 时 93.2% 的模型头卡超出 40 字限制；即便 Neon Medium 在 `c8a68ef6` 第 5 阶段也写出了 12 条触发终检清理的 `**对应**` 理由句）。
   - **架构铁律：** Hydrogen 产出的所有入库文本（包括对话 `reason`、`**引入**` 说明、`**起点**`、`**直觉**` 导语）入库前必须经过确定性 lint（`zt-check` R2/R3/R22 与 `zt-check --draft-diff`）。

---

## 2. 为何不能把事后 `zt-model-fold` 塞给 Hydrogen——以及为何“编译前 `model-map`”才是核心解法（`S1`）

### 2.1 真实论文暴露的多米诺效应

结合 2026-11-27 10 篇 IOF 论文记录（`docs/model-passes/*.md`）与 7 篇效率审计（`docs/econ-digest-efficiency-proposal.zh.md`）：

- **未发生错误拆分的论文，第 1–4 阶段几乎零负担：** `anton1995startups`（1 个 `formal-v2` 模型）第 1、2、3、4 阶段全部 **0 写入** 直接通过；`muendler2012employee`（1 个实证模型）**0 搬卡**，仅补了少量 `**起点**` 与 `**直觉**` 导语。
- **被第 2 步拆碎的论文，引发连锁低层次返工：**
  - 效率提案 7 篇论文：**96 个编译头卡 → 25 个留存头卡**，第 2–3 阶段被迫删除 **>390 张重复分卡**（`bergin2026exchange` 删 127 张、`furceri2026divide` 删 154 张、`riboni2026presidential` 删 72 张）。
  - 2026-11-27 IOF10 批次：**50 个头卡 → 31 个留存头卡**（`chatterjee2012spinoffs` 7→2、`gottlieb2022career` 11→6、`levine2017smart` 7→4、`shaw2019productivity` 6→3、`babina2024entrepreneurial` 5→4）。

### 2.2 事后 `zt-model-fold`（第 7 步）不适合交由 Hydrogen 执行的三项硬原因

1. **事后折叠不但不能消除低层次劳动，反而会制造全流程最脏的第 2–3 阶段删重手术：** 把 5 个已经编译好的 30 卡模型硬折到同一头卡下，会立刻得到一张 130–165 卡的拼接模型，内部塞满 5 套重复的 `数据`/`变量表`/`设计`/`规格：基准`（或 5 套 `符号表与读法`）、7 个撞号的 `假设 1`/`假设 2` 和 6–11 张嵌套子章壳卡。在有人完成高风险的 `apply_batch` + `delete_card into` 删重并抢救被删卡中的独有数字与公式之前，第 4、5 阶段根本无法启动。
2. **对无链接孤立头卡缺乏确定性语义防线：** `model-survey.mjs` 在大量论文里找不到结构链接（`babina2024entrepreneurial` 5 个孤立头卡、`riboni2026presidential` 11 个孤立头卡）。一旦 Hydrogen 错折（如把不同数据集/估计对象强合，或漏折附录 B 证明头卡），**`zt-check --stage fold` 依然返回退出码 0**，错误会静默污染第 2–5 阶段。
3. **第 3 波二进制内化前的改型步骤极其脆弱：** 事后折叠已编译模型需要依次删 `**结构**`、迁 `**引入**`、剥离普通笔记链回锚点、停放子树、屏蔽*所有其他关联模型头*的入链、逐卡改型并按重命名映射恢复——这正好撞在 Hydrogen 54% 静默停泊与 1,336 次命令报错的短板上。

### 2.3 核心解法：在第 2 步与第 3c 步之间内化“编译前 `model-map` + 每篇 1 次 Neon 架构守门员”（`S1`）

把模型身份统一放进精读工作流内部、**移到第 3c 步（`models`）编译任何分卡之前**（即 `econ-digest-efficiency-proposal.zh.md` 的 `O1` 方案 A）：

| 对比维度 | 事后 `zt-model-fold`（第 7 步） | 编译前 `model-map`（第 2 步与第 3c 步之间） |
|---|---|---|
| **模型边界何时决定** | 第 3c 步分别编译完 5–11 个碎片模型之后 | **第 3c 步建任何分卡之前**（仅基于紧凑的 `model_fragments` 与原文目录） |
| **产生并需删除的重复分卡** | 每篇 18–154 张重复分卡 | **零张**——每个规范模型只编译一次 |
| **高级模型（Neon）的工作内容** | 耗时多轮执行第 1–3 阶段折叠、删重与改写 | **每篇仅 1 次轻量架构调用（约 10 秒）** 给出规范模型映射表，**零低层次改卡** |
| **Hydrogen 蜂群的解锁效果** | 在约 70% 论文上被第 2–3 阶段删重卡死 | **直接打通 Hydrogen 对第 3c 步及第 4–5 阶段的全程托管** |

- **混合蜂群分工：** 每篇由 1 个只读 **Gemini 4 Neon (Medium)**（`gemini-4-neon-medium`）节点读取全书紧凑的 `model_fragments` 与章节目录，一次性产出 `model-map.json`（并对零片段章节显式声明无模型或补漏，解决 Goldsmith-Pinkham §VI 这类跨组漏识问题）；确定性脚本做 100% 覆盖校验并原子分配规范模型头。其余 99% 的重体力算力（第 2 步精读、第 3c 步编译/复核/解释、第 7 步后处理尾段）全部由 **Hydrogen (High)** 承担。

---

## 3. 为何可以对新模型直接去掉 `zt-model-restructure`（第 3 阶段，`S7`）

### 3.1 线上只读实测数据（`D:\zt`，2026-11-28）

`zt-model-restructure` 最初是为了修补旧版“平铺主线”形式模型编译器（`设定 → 推导 → 命题`）而生的。升级到 **Level 2 `formal-v2`** 与 **Level 3 `empirical`** 后，精读编译器已原生构建直觉主线、旁支证明链与实证证据主线。

对 **17 个刚由精读生成、从未跑过重构的新建 Level 2 `formal-v2` 模型**（抽样覆盖 `0a3e79f3` 全部 9 篇形式论文：`klette2004innovating`、`haltiwanger2013creates`、`acemoglu2018innovation`、`garciamacia2019destructive`、`akcigit2023happened`、`akcigit2025transformative`、`aghion2026nobel`、`jones2009burden`、`bell2019tax`）以及未经后处理的新建 **Level 3 `empirical`** 模型（`bell2019tax/4|a` 与 IOF10 未折叠实证模型）做只读 `zt-check` 实测，结果如下：

| 线上只读检查 | 新建 `formal-v2`（17 个，从未重构） | 新建 `empirical`（`bell2019tax/4\|a` + IOF10 未折叠模型） | 根因与处置 |
|---|---|---|---|
| `zt-check --stage restructure` | **17 / 17 通过（100%）** | **通过（100%）** | 精读编译器已原生满足 |
| `zt-check --network` | **17 / 17 通过（100%）** *（0 前向依赖、0 悬空章、0 缺导语、0 分部错）* | **0 结构故障**——仅报 `数据`/`假说`/`设计`/`规格：基准` 缺 `**直觉**` 导语（`lead`） | 主线骨架已干净；补 `empirical.rs` 骨架模板即可 |
| `zt-check --skip-shared` | 8 / 17 通过 *（仅 `R22` 裸 LaTeX 与 4 处 `FM5`）* | 偶发 `R22` 裸 LaTeX + 旁注 `局限` `loose: 1` | 纯卡片格式与锚定问题，**非**搬树重构 |
| `zt-check --settings` | **仅 2 / 17 通过** *（漏 `记` 符号、符号表 `first` 首次出现卡偏位、`repeat`、1 张误放 `<head>\|a` 下的 `校准`）* | 仅报 `样本`/`测量`/`描述` 缺 `**起点**`（`start`） | **属于第 2 阶段设定检查**——将 `--settings` 接入 `models-close` |

同时，2026-11-27 10 篇 IOF 论文记录（`docs/model-passes/*.md`）印证：
- 所有**未折叠**模型在第 3 阶段均为 **0 搬卡**（`anton1995startups/2|a` 第 1–4 阶段全部 **0 写入**）。
- 第 3 阶段出现的全部搬树手术（解散 6–11 张嵌套章壳卡、把折入的旧模型头改写成 `第 k 章`、清 `unanchored`），**全部源于第 1 阶段事后折叠的遗留拼接结构**。

### 3.2 安全退役 `zt-model-restructure` 的三处编译器小补丁与保留门禁（`S7`）

在**零质量回退**的前提下从新书标准流程中去掉 `zt-model-restructure`，只需在第 3c 步（`zt-digest`）内部闭环三处轻量缺口：

1. **对齐实证骨架模板（`tools/zt-digest/src/model/empirical.rs` + `dsh-fill-instructions.zh.md`）：**
   - 在 `数据`、`假说`、`设计`、`规格：基准` 的填卡骨架中加入 `**直觉**` 节，使新建实证模型原生 100% 通过 `--network`（与 `formal-v2` 的 17/17 持平）。
   - 在数据树子卡（`样本`、`测量`、`描述`）骨架中加入 `**起点**` 节，消除实证 `--settings` 的 `start` 故障。
2. **旁注 `局限` 卡自带锚定（`loose: 0`）：** 在形式与实证模型的 `局限` 骨架中预置普通引用行（`见设定 [[...]]` / `见设计 [[...]]`）。
3. **把 `zt-check --settings`、`--network` 与 `--skip-shared`（`R22`、`FM1`–`FM6`、`EM1`–`EM5`）直接接入 `models-close`：**
   - 裸 LaTeX（`R22`）、符号表 `first`/`notation` 漂移、缺失 `**起点**`/`**直觉**` 等卡身级设定/网络/格式故障，全部在第 3c 步模型写卡会话关闭前就地修清（涉及搬卡的归位故障如误放 `<head>|a` 的 `校准` 卡由 `--settings` 检出并升级交接，不在 `close` 内强行搬卡）——**一并消除新书的独立第 2 阶段（`settings`）与第 3 阶段（`restructure`）**。
   - **保留只读校验门禁：** 去掉的是*人工重构阶段*，绝不去掉校验本身——在第 7a 步保留零 LLM 的 `--network`、`--settings`、`--premises`、`--stage restructure`、`--skip-shared` 断言。
4. **历史兼容边界：** 将 `skills/zt-model-restructure` 保留为**历史模型按需修复技能**，仅用于 `D:\zt` 中存量的 166 个旧版平铺形式模型，或在 `model-map` 上线前仍需事后折叠的过渡期文献。

---

## 4. `zt-post-digest` 全 7 阶段（含 `zt-term-sync`）逐项内化与分离评估

### 4.1 全量评估矩阵（基于线上实测、2026-11-27 IOF10 遥测与所有者决策）

| 阶段 | 技能 | 实测依据（IOF10 + 17 个新建 `formal-v2` 审计） | 现有确定性工具（`zt-check 0.24.0` / `zt-digest 0.66.0`） | 最终归属与执行模型 |
|---|---|---|---|---|
| **3c 前 / 第 1 阶段** | **模型统一**（`model-map` 替代事后 `zt-model-fold`） | IOF10 为 50 → 31 头卡（7 篇需折） | `model-survey.mjs` + `zt-check --stage fold`；`O1` 方案 A 已提案 | **内化（`S1`，已共识）：** 用**编译前 `model-map`**（每篇 1 次 Neon 调用）从源头替代事后折叠；第 7a 步保留只读 `model-survey` 分流，遗留多头仍交 Neon。 |
| **第 2 阶段** | `zt-model-settings` | 新建 `formal-v2`：2/17 过 `--settings`（符号表 `first`/`notation`、`repeat`、1 张 `校准`）。新建实证仅缺 `**起点**` | `zt-check --settings --format json`（100% Rust） | **并入第 3c 步 `models-close`（`S7`，已共识）：** `--settings` 接入 `models-close` + 补实证 `**起点**` 模板；上线前由过渡期零搬卡轻量修复兜底。 |
| **第 3 阶段** | `zt-model-restructure` | 新建 `formal-v2`：**17/17 过 `--stage restructure` 与 `--network`**。新建实证 0 结构故障，仅缺 `**直觉**` 导语与 `loose: 1` | `zt-check --network`、`--premises`、`--stage restructure`、`--skip-shared`、`--draft-diff`（100% Rust） | **对新书正式取消（`S7`，已共识）：** 补实证 `**直觉**`/`局限` 模板并将 `--network`/`--skip-shared` 接入 `models-close`；仅保留作旧版模型按需修复技能。 |
| **第 4 阶段** | `zt-model-import`（步骤 1–7、9） | 3 篇 0 引入；7 篇连线 `假说 → 结果`（`单卡`）及共享 `数据`/`测量`（`整块`），清 0–3 处伪共用 | `imports.mjs plan/apply/check` 覆盖约 80% 确定性逻辑（第 3 波 `zt-digest model-import` 规划中） | **内化（限定范围 Hydrogen）：** Hydrogen 产出声明式前提连线/伪共用/描述 JSON；协调器过公式守卫并跑 `imports.mjs apply/check`；`manual: copy` 删卡改写升级交接。 |
| **第 4b 阶段（已彻底移除）** | `zt-model-import` 第 8 步（`model-explain`） | IOF10 中 9/10 篇 `nothing to explain`；第 3c-8 步已完整写出所有推导解释 | `zt-digest model-explain` 仅作为第 2 波底层二进制能力留存 | **已从蜂群与后处理序列彻底移除（不留备用路径，2026-11-28）：** `S1`+`S7` 消除事后证明链搬动后不再需要；已从 `zt_econ_swarm.py`、`worker-briefs.md`、`SKILL.md` 与 `S3` 彻底删除。 |
| **第 5 阶段** | `zt-evidence-dialogue` | 24 个实证模型共评 1,496 对 → **12 对 `same: true`**（1 `印证`、11 `对照`），DeepSeek 零费用 | `dialogue.mjs survey/apply/check`（第 3 波 `zt-digest evidence-dialogue` 规划中） | **内化（首选立即接入 Hydrogen）：** 与第 5d 步 `#bridge` 完全同构（12 对只读 JSONL + 入库前 R2/R3/R22 校验 + 协调器复核 `same: true`）。固定报告 `synced_terms / total_terms`，独立 `zt-term-sync` 后可增量重跑。 |
| **第 6 阶段（A：机械部分）** | **术语表与参考文献表尾置放置** | **10/10** 篇论文均将 `术语表`（`1\|b`）与 `参考文献`（`1\|a`）倒序挂在顶层卡 `1` 下 | 原子 `apply_batch` / `batch.mjs` 预览+提交（0 断链） | **内化（`S4`，已共识——纯确定性、0 LLM）：** 在精读工作流内自动将 `术语表` 与 `参考文献` 按序置于顶层末尾并更新根卡索引。 |
| **第 6 阶段（B：创造性部分）** | **`zt-literature-organize`**（章节层级、跨节归并、嵌套、总述卡） | 8/10 篇需处理跨节归属、浮动表位、评论附录与总述卡改写/降级 | `zt-check --tree --snapshot` 在 Rust；`batch.mjs`/`leads.mjs` 在 Node | **保持独立（`S4`，已共识——交由更强模型）：** 不同书稿需要因书制宜的创造性编排，且后续有针对该技能的专项更新；保留给 Neon / Opus 独立执行。 |
| **第 7 阶段** | **`zt-model-illustrate`** | 8/10 篇不适用；2 个形式模型（`anton` 5 图/16 PNG、`chatterjee` 17 图/40 PNG）均需 4–11 处视觉微调 | `zt-check --charts` 在 Rust；`draw.mjs`/`apply.mjs`/`verify.mjs` 留在 Node | **保持独立（`S5`，已共识——交由更强模型）：** 后续有针对该技能的专项更新；排在第 6 阶段之后（`O3`）由 Neon / Opus 执行，Hydrogen 仅可选作 PNG 只读视觉挑错员。 |
| **后处理配套** | **`zt-term-sync`** | 跨书等义术语同步 | **100% Rust**（`zt-digest term-sync -Step status\|start\|review\|apply`） | **保持独立（`S6`，已共识——独立技能）：** 因后续有针对 `zt-term-sync` 的专项更新，不耦合进精读工作流；独立运行后可低成本增量触发跨书实证对话。 |

---

## 5. 各内化组件的详细护栏设计

### 5.1 确定性“术语表与参考文献表尾置”（从第 6 阶段抽离，`S4`）
- **消除的痛点：** 当前每篇精读后的论文都会把 `参考文献`（`1|a`）和 `术语表`（`1|b`）倒序挂在顶层卡 `1` 下，迫使 100% 的论文在 `zt-literature-organize` 中单为移动两张参考列表就重写 500–800 条链接。
- **内化机制（0 次 LLM 调用）：**
  - 在第 6 步 `verify` 结束时（交接第 6 阶段前），协调器以确定性步骤定位该书的术语表（`term_role == "list"`）与参考文献表（`cited_role == "list"` 或角色识别），检查二者是否已按 `[术语表, 参考文献]` 顺序位于顶层末尾。
  - 若尚未就位，则执行**原子 `apply_batch`**（预览必须满足 `complete: true`、`refusals: []`、`links_that_will_break: []`；若单个列表超过 1,000 卡，自动拆成两批以遵守 2,000 卡重命名上限），同步更新根卡尾行索引，并用 `zt-check --tree <key>`（列表尾置无故障、0 断链）与 `term-link -Step relink -PlanOnly`（`cards_changed == 0`；若术语地址变化导致链接漂移则跑 `term-link -Step relink` 收敛）验证。
  - **严格边界：** 仅移动术语表与参考文献表（并更新根卡尾行与术语重链收敛），绝不做章节拆分、跨节判定、子节嵌套或总述卡改写——把所有因书制宜的创造性文献树编排完整留给更强模型的独立 `zt-literature-organize`。

### 5.2 第 5 阶段：`zt-evidence-dialogue`（立即可接入 Hydrogen）
- **任务形态：** `dialogue.mjs survey <head>` 生成只读 12 对 `judge-k.md`；Hydrogen 零写入，仅按 `references/judge.zh.md` 输出严格 JSONL（`{"pair","same","verdict","kind","reason"}`）。
- **必须加装的护栏：**
  1. **入库前 `reason` 句机检（`zt_econ_swarm.py`）：** 检查 R2 句长（`<= 40` 中文字符）、禁用分号（`R3`）、禁裸 LaTeX（`R22`）及 `kind` 合法性（`same: true` 仅允许 `印证`/`反驳`/`对照`），直接杜绝 `c8a68ef6` 终检返修 12 张 `**对应**` 卡的问题。
  2. **协调器复核全部 `same: true` 命中项：** 命中率不到 1%（IOF10 为 12/1,496），协调器可在 1 轮内把全部 `same: true` 逐条复核后再 `apply`，消除 Hydrogen 偶发的宽松误判。
  3. **与独立 `zt-term-sync` 的协作（`O4` / `S6`）：** 针对**书内 + 已有跨书同步术语**运行对话，过滤仅凭全书高频头术语配出的书内噪音，并固定汇报 `synced_terms / total_terms`。由于所有结论均按 `statementKey` 持久化于 `judged-*.jsonl`，日后独立跑完 `zt-term-sync` 再运行增量 `post-dialogue` 时，**只评审新解锁的跨书候选对**，绝不重复计费。

### 5.3 第 4 阶段：限定范围 `zt-model-import`（Hydrogen + 确定性 `imports.mjs`）
- 协调器按借出者优先顺序执行 `imports.mjs check --json` 与 `imports.mjs plan --json`。
- 若无待引入项且书内无跨模型引用，0 次 LLM 调用即过（约占 30% 论文）。
- 其余情形由每书 1 个只读 Hydrogen 节点读取留存模型卡与 `plan --json`，输出声明式 JSON：`wire_premises`（`假说` 改 `依赖` 理论结果、`数据`/`测量` 改 `依赖` 上游共享数据块）、`clear_false_shares`、`polish_descriptions`（`<= 35` 字）与 `escalate`（凡涉及 `manual: copy` 删卡改写或 `mixed singleton` 冲突一律上交）。
- 协调器先跑 `zt-check --draft-diff` 保公式，再跑 `imports.mjs apply`（至多 2 轮直至 `nothing to import`）、`zt-digest term-link -Step relink`，并以 `imports.mjs check` + `zt-check --model <head> --stage final` + `--skip-shared` 验收。
- *（注：原第 4b 阶段 `model-explain` 刷新已从 `/zt-econ-digest-swarm` 彻底删除且不留任何备用路径——第 3c-8 步已完整写出所有推导解释。）*

### 5.4 过渡期零搬卡规范化兜底（面向历史 / `S7` 前文献）
- 针对历史或过渡期文献在第 7a 步分流出的**严格零搬卡**故障（`start`、`equation`、`unused`、`cite`、`notation`/`first`、`lead`、`loose`、`R2`/`R3`/`R22`），Hydrogen 通过声明式 `edits.json`（过 `zt-check --draft-diff`）就地修复；凡遇搬卡故障立即交 `post_digest_handoff.json`。对于已启用 `S1`+`S7` 的规范新书，第 7a 步直接判定 `clean`（零 LLM 规范化开销）。

### 5.5 独立 `zt-post-digest` 技能双轨对齐（`S8`）
- **将 `skills/zt-post-digest/SKILL.md` 升级为双轨总控技能**，使独立后处理会话与 `zt-econ-digest-swarm`（`S1`–`S7`）保持 100% 一致，且不放松任何门禁：
  1. **强制只读分流门禁：** 进入前先执行只读 `post-triage`（`model-survey.mjs` + 每个留存模型头的 `zt-check --settings`、`--network`、`--premises`、`--stage restructure`、`--skip-shared`），并读取 `post_digest_handoff.json` 与已有阶段产物（`tail_lists.json`、`import_result.json`、`dialogue_result.json`）。
  2. **轨道 A——规范新书（`S1` + `S7`，或干净的单模型书；`post-triage == clean`）：**
     - **仅当只读 `post-triage` 证实零折叠候选且全部阻断性设定/网络/重构/格式门禁全绿（且 `--premises` 执行成功；`--premises` 命中项为提示级）时，才跳过第 1–3 阶段**（严禁盲跳）。
     - **第 4（`zt-model-import`）、第 5（`zt-evidence-dialogue`）与第 6 阶段 A 部分（`tail-lists`）：** 先核验精读蜂群是否已完成并过门禁；只补跑缺失阶段或处理 `post_digest_handoff.json` 中的升级项（如 `manual: copy` 删改）。
     - **外部强模型尾段（`S4`–`S6`）：** 按序执行**第 6 阶段 B 部分（创造性 `zt-literature-organize`）**与**第 7 阶段（形式模型 `zt-model-illustrate`）**；`zt-term-sync` 继续保持完全独立（若日后单独运行，可随后调用独立 `post-dialogue` 增量重跑新增跨书对）。
  3. **轨道 B——历史 / 未经 `model-map` / 升级交接文献（`post-triage == escalate` 或旧版文献）：**
     - 完整保留既有 **7 阶段固定顺序**（`1. 折叠` → `2. 设定` → `3. 重构` → `4. 引入` → `5. 实证对话` → `6. 文献树整理` → `7. 绘图`）。
     - 若 `post-triage` 返回 `zero_move_hygiene`（无折叠候选且仅含零搬卡故障），可先走 `post-hygiene-apply`（受 `zt-check --draft-diff` 保护）并复检至 `clean` 后转入轨道 A。
     - Neon/Opus 完成轨道 B 的第 1–3 阶段后，可将第 5 阶段（及限定第 4 阶段）交由 `S3` 独立 Hydrogen 子命令（`zt_econ_swarm.py`）接力执行。
  4. **双轨共享不变量：** 仅在所有者明确要求时操作线上盒；每个写入阶段前执行 `zt-digest backup`；遇 `card_locked` 立即停机；每个改卡阶段后与结束时运行 `zt-digest term-link -Step relink -CitationKey <key>` 并以 `-PlanOnly` 验证（`cards_changed == 0`、`complete == true`、`cards_refused == 0`）；如实写入 `docs/model-passes/<key>.md`（`Owner: Xingtong Chen`）。只读规划模式（只汇报计划不写库）先运行只读分流，明确判定轨道 A 或轨道 B 后再列出适用阶段。

---

## 6. 目标混合蜂群端到端架构

```mermaid
flowchart TD
    S2["第 2 步：分组精读笔记（Hydrogen）<br/>产出笔记 + model_fragments 与 note_bindings 草稿<br/>（不再新建临时种子模型头卡）"] --> MM["第 2.5 步：编译前 model-map（每篇 1 次 Neon Medium 调用，S1）<br/>纯高层架构归属判定 + 零片段章节防漏<br/>确定性脚本校验 100% 覆盖并原子分配规范模型头"]
    MM --> S3["第 3c 步：规范模型一次性编译（Hydrogen，S7）<br/>原生 formal-v2 与实证主线；实证 起点/直觉/局限 模板内生；<br/>models-close 直接闭环 --settings + --network + --skip-shared<br/>（新书不再需要独立的第 1、2、3 阶段！）"]
    S3 --> S46["第 4–6 步：卡片质检、补链、术语/文献卡、配图、桥接与验收（Hydrogen）"]
    S46 --> TL["第 6.5 步：确定性术语表/参考文献尾置（0 LLM，S4）<br/>将术语表与参考文献按序移至顶层末尾<br/>（原子预览批次 + 同步更新根卡索引）"]
    TL --> T["第 7a 步：确定性后处理门禁检验（0 LLM）<br/>model-survey + zt-check --settings/--network/--premises/--skip-shared"]
    T -->|"历史遗留多头需折叠<br/>或罕见搬卡结构故障"| ESC["输出 post_digest_handoff.json<br/>历史修复交接给 Neon/Opus"]
    T -->|"规范模型全绿<br/>（S1 + S7 后的标准路径）"| S4A["第 7b 步：第 4 阶段限定范围引入（Hydrogen + imports.mjs）<br/>假说/数据连线 + apply/check（manual: copy 升级交接）"]
    S4A --> S5["第 7c 步：第 5 阶段实证对话（Hydrogen + dialogue.mjs）<br/>12 对只读 JSONL + R2 校验 + 协调器复核 same=true<br/>（显式汇报 synced_terms / total_terms）"]
    S5 --> REL["第 7d 步：终轮术语重链（PlanOnly=0）+ 写入 docs/model-passes/<key>.md"]
    REL --> SEP["明确独立保留（更强模型主导 / 承接后续技能更新，S4–S6）：<br/>1. zt-literature-organize（因书制宜的章节/跨节/总述卡编排）<br/>2. zt-model-illustrate（终址锁定后的形式模型 SVG 绘图）<br/>3. zt-term-sync（独立跨书术语同步 + 可选增量跨书对话重跑）"]
```

### 核心架构保障
1. **安全退役第 1–3 阶段且门禁零降级：** 接入 `S1` + `S7` 的新建 `formal-v2` 与实证模型在第 3c 步 `models-close` 内强制校验 `--network`、`--settings` 与 `--skip-shared`，并在第 7a 步 `post-triage` 复验 `--stage restructure`——任何存在结构或格式故障的模型都不会进入第 4、5 阶段。
2. **三项独立技能的更新隔离：** `zt-literature-organize`、`zt-model-illustrate` 与 `zt-term-sync` 与精读蜂群状态机完全解耦，后续更新互不干扰。
3. **第 7 步后处理 Hydrogen 工作节点零临时写库：** 第 7 步工作节点只写声明式 JSON/JSONL 草案（第 3c 步模型写卡节点仍受 `ALLOW` 清单严格限定）；协调器统一负责 `VACUUM INTO` 备份（`zt-digest backup`）、`zt-check --draft-diff` 公式校验、术语/文献表原子尾置、第 7 步串行写库与 `term-link -Step relink` 收敛。
4. **支持独立接力运行：** 第 7b–7c 步（`post-import`、`post-dialogue`）既可随精读自动跑，也可在 Neon 完成历史论文修复或独立跑完 `zt-term-sync` 后单独触发增量执行。

---

## 7. 分阶段实施路线图

| 阶段 | 范围 | 核心交付物 | 前置依赖 |
|---|---|---|---|
| **第一阶段（立即可行、低风险）** | 内化**确定性术语表/参考文献尾置（`S4`）**与**第 5 阶段（`zt-evidence-dialogue`）**（同时支持第 6.5/7 步尾段与独立接力命令） | `zt_econ_swarm.py` 新增子命令（`tail-lists`、`post-dialogue`）+ `worker-briefs.md` 只读简报 + 入库前 R2/R3/R22 理由校验 + `same: true` 协调器复核 | 无——现有 `zt-digest 0.65.0` 与 `dialogue.mjs` 已完备 |
| **第二阶段（对新书正式退役第 1–3 阶段）** | **（a）`S7` 编译器闭环：** 补齐实证 `**起点**`/`**直觉**`/`局限` 骨架模板，并将 `zt-check --settings`、`--network`、`--skip-shared` 直接接入 `models-close`（新书退役 `zt-model-restructure`）；**（b）`S1` 编译前 `model-map`（`O1` 方案 A）+ 每篇 1 次 Neon Medium（`gemini-4-neon-medium`）守门员**；**（c）** 上线 **第 7a 步门禁检查 + 第 4 阶段限定范围引入** | `empirical.rs` + `dsh-fill-instructions.zh.md` + `compiler.rs`（`models-close` 门禁）+ `zt-digest model-map` + 第 2 步 `model_fragments` + `imports.mjs` 蜂群驱动 | 在复制库完成 Bergin 与 Goldsmith-Pinkham §VI 试点（`econ-digest-efficiency-proposal.zh.md` Q1） |
| **第三阶段（第 3 波二进制加固）** | 将剩余 Node 辅助脚本（`imports.mjs`、`dialogue.mjs`、尾置辅助）切换为 `zt-digest` 原生 Rust 命令；同时继续保持 **`zt-literature-organize`**、**`zt-model-illustrate`** 与 **`zt-term-sync`** 独立在外 | 第 3 波 Rust 命令（`zt-digest model-import`、`evidence-dialogue`、列表尾置辅助） | [`docs/post-digest-binary-internalization.md`](post-digest-binary-internalization.md) 第 3 波 |

---

## 8. 决策清单（`S1`–`S8`）

| 编号 | 决策事项 | 状态 | 契约说明 |
|---|---|---|---|
| **S1** | **模型统一的边界位置：** 不在第 7 步让 Hydrogen 跑事后 `zt-model-fold`；改为在第 2 步与第 3c 步之间内化**编译前 `model-map`（`O1` 方案 A）**，由**每篇 1 次 Gemini 4 Neon (Medium)（`gemini-4-neon-medium`）架构守门员**定夺归属 | **已达成共识（2026-11-28）** | 从源头消除重复编译与折后第 2–3 阶段删重；Hydrogen 一次性编译规范模型。 |
| **S2** | **实施范围：** 完整落地**第一阶段与第二阶段**（确定性术语/文献表尾置 + `evidence-dialogue` + 过渡期零搬卡规范化 + 第 4 阶段限定引入 + `S1` `model-map` + `S7` `models-close`；第 4b 阶段 `model-explain` 已彻底移除且不留备用） | **已达成共识（2026-11-28）** | 第一、二阶段均已完成实施与测试；第三阶段第 3 波 Rust 移植按路线图独立推进。 |
| **S3** | **独立接力命令：** 将 `post-import` 与 `post-dialogue` 暴露为独立 Hydrogen 蜂群子命令，供 Neon 完成历史论文修复后、或独立跑完 `zt-term-sync` 后增量接力 | **已达成共识（2026-11-28）** | 避免 Neon 为 300–800+ 对实证对话消耗昂贵上下文，并使独立 `zt-term-sync` 后的跨书对话重跑成本接近于零。 |
| **S4** | **第 6 阶段（`zt-literature-organize`）拆分：** **内化**确定性的术语表（`术语表`）与参考文献表（`参考文献`）尾置放置；**其余全部文献树整理保持独立**，交由更强模型（Neon / Opus）执行 | **已达成共识（2026-11-28）** | 自动化 100% 机械的列表尾置，同时保留因书制宜的创造性编排给更强模型，并隔离后续 `zt-literature-organize` 技能更新。 |
| **S5** | **第 7 阶段（`zt-model-illustrate`）：** 参数化 SVG 绘图**保持独立**于精读工作流之外，由更强模型（**Neon / Opus**）在第 6 阶段之后（`O3`）完成 | **已达成共识（2026-11-28）** | 保住出版级示意图排版质量，并隔离后续 `zt-model-illustrate` 技能更新。 |
| **S6** | **`zt-term-sync`：** 将 **`zt-term-sync` 完全保持在精读工作流之外**（不在 `zt-econ-digest-swarm` 内耦合 `--with-term-sync`） | **已达成共识（2026-11-28）** | 保持 `zt-term-sync` 独立演进以承接后续更新；精读内第 5 阶段显式汇报 `synced_terms / total_terms`，支持独立同步后的增量跨书重跑。 |
| **S7** | **对新书取消 `zt-model-restructure`（第 3 阶段）并收紧第 3c 步 `models-close`：** 将 `zt-model-restructure` 从新书标准流程中退役（仅保留为旧版模型按需修复技能）；补齐实证 `**起点**`/`**直觉**`/`局限` 骨架模板，并将 `zt-check --settings`、`--network`、`--skip-shared` 直接接入第 3c 步 `models-close` | **已达成共识（2026-11-28）** | 基于 17/17（100%）新建 `formal-v2` 模型原生通过 `--stage restructure` 与 `--network` 的线上实测；在保留全部 `zt-check` 门禁的前提下，一并消除新书的独立第 1、2、3 阶段。 |
| **S8** | **将独立 `skills/zt-post-digest/SKILL.md` 升级为双轨总控（轨道 A 规范新书快速路径 + 轨道 B 历史 7 阶段路径）：** 通过强制只读 `post-triage` 判定轨道，对蜂群已完成的内化阶段做核验而非重复施工，承接 `post_digest_handoff.json` 升级项，并明确外部第 6 阶段 B 部分、第 7 阶段与独立 `zt-term-sync` 边界 | **已达成共识（2026-11-28）** | 保持独立 `zt-post-digest` 与 `zt-econ-digest-swarm` 契约完全统一，同时完整保留历史与升级文献的 7 阶段修复路径与全部门禁。 |
