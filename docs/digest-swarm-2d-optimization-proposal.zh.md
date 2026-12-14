# 提案：ZT 精读双群集（Math / Econ）二维优化（纵向合并 × 横向扩容）

Owner: Xingtong Chen

| 字段 | 内容 |
|---|---|
| **状态** | **已批准——修订版组合 B 定稿锁定**（Release 1 + 2；负责人已于 2026-12-12 批准组合 B 并授权由工程侧定夺 `LE5` 形态；**按负责人要求暂不实施**——未修改任何代码、技能、任务地图或 `D:\zt`）。已经 **Astra**（`gpt-6.3-astra`，`high` 推理强度，标准档；会话 `01a26c5e-c664-7681-a67e-88e332baa56f`）只读审计、源码核实（`A1`–`A9`）与过度设计驳回（`R1`–`R7`） |
| **日期** | 2026-12-12 |
| **适用范围** | `/zt-math-digest-swarm` 与 `/zt-econ-digest-swarm`（[`_shared/zt_digest_swarm_core.py`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py)，`E:\zet` 提交 `969f753b`） |
| **目标执行模型** | `gemini-4-hydrogen-high`（Gemini 4 Hydrogen, High）；经济学 Step `2.5` `model-map` 保持 `gemini-4-neon-medium` |
| **实证基线** | 4 次已完成实盘群集：`stein2005real`（`2,555` 名 Hydrogen）、`rudin1976principles`（`1,997` 名）、`mascolell1995microeconomic`（`589` 名 Hydrogen + `1` 名 Neon）、17 篇经济学论文批 `21b743bc`（`348` 名 Hydrogen + `17` 名 Neon） |
| **英文版** | [`docs/digest-swarm-2d-optimization-proposal.md`](digest-swarm-2d-optimization-proposal.md)（共用决策编号 `P0`、`VM1`–`VM5`、`LE1`–`LE5`，审计编号 `A1`–`A9`，驳回编号 `R1`–`R7` 与章节编号 `§0`–`§6`） |
| **关联文档** | [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md)、[`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md)、[`docs/agents/digest-job-map.md`](agents/digest-job-map.md)、[`docs/agents/workflow-principles.md`](agents/workflow-principles.md)、[`docs/digest-cost-experience.md`](digest-cost-experience.md)、[`docs/math-digest-swarm-4x-job-range-proposal.zh.md`](math-digest-swarm-4x-job-range-proposal.zh.md)、[`docs/swarm-term-discovery-proposal.zh.md`](swarm-term-discovery-proposal.zh.md)、[`docs/econ-digest-efficiency-proposal.zh.md`](econ-digest-efficiency-proposal.zh.md) |

---

## 0. 执行摘要

> [!IMPORTANT]
> **降本前必先堵住的 P0 正确性漏洞：** Astra 在实盘审计中发现——且我们已在 [`ledger.rs:16417-16434`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L16417-L16434) 与 [`zt_digest_swarm_core.py:4351-4371`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L4351-L4371) 中直接核实——已完成模型可能在 `state.json` 仍存在未执行 `rereview`（复核重检）条目时直接通过 `models-finish`（路径：`review → fix → split → 作者修改 → pending_reviews 清空 → close → finish`）。在 4 批实盘 `1,000` 个已标记 `done` 的模型中，共有 **`33` 个模型留存 `56` 条未执行的 `rereview` 记录**（Rudin `17`、Mas-Colell `20`、17 篇经济学论文批 `19`）。必须先把这道门禁补严，再调整派发经济学。

**核心问题：** 在 4 次已完成实盘中，`stein2005real`（`480` 个数学单元）因数学 `4×` 捆绑仍停留在影子模式而以 `1×` 跑完全书，派生高达 **`2,555` 名 Hydrogen 子智能体**（看板 `5,110` 条消息，Step `3c` 独占 `72.7%`）；同时 `/zt-econ-digest-swarm` 仍显式拒绝 `--bundles-out`（`mascolell1995microeconomic` 派生 `589` 名 Hydrogen；17 篇论文批 `21b743bc` 派生 `348` 名 Hydrogen，为 17 篇小论文分别开了 `17` 名 `org`、`17` 名 `sk` 与 `17` 名 `ma`）。

**核心战略结论（Gemini 4 Hydrogen High 的二维成本物理规律）：**
对两套任务地图、Rust/PowerShell/Python 源码以及实盘 `PLANNER_RESPONSE` 累加 Token 遥测的审计，揭示了两个维度之间的显著不对称：

1. **横向扩容（Landscape Expand，`LE`）贡献了绝大部分已验证、低风险的智能体数与真实 Token 节省。**
   - Rudin 实盘 `4×` 对照 `1×` 证明，Hydrogen 上按阶段做分轮捆绑**同时**省智能体数与真实 Token：
     - 形式复核 `mr`（按每 4 个任务包归一化）：智能体数 **-75%**，未命中输入 **-61%～-64%**（`437k → 156k–172k`），缓存读 **-26%～-51%**（`3,341k → 1,631k–2,489k`），输出 **-62%～-63%**（`104k → 38k–40k`）。
     - 术语卡 `tc`（Rudin `4×` 214 单元 vs. Stein `1×` 173 单元）：智能体数 **-55.0%**（`120 → 54`），未命中输入 **-39.2%**（`25.15M → 15.30M`），缓存读 **-10.5%**（`360.75M → 323.03M`），输出 **-35.1%**（`7.26M → 4.71M`），且 Rudin 的术语单元数还比 Stein 多 24%。
   - 将 `pack_job_bundles` 正式转正并推广到 `/zt-econ-digest-swarm`（同步修复 Astra 抓出的两个 Econ 缺陷：`chapter="unknown"` 退化单例、实证复核 `ALLOW` 计数漏算），开启数学 `2a` 同章 `4×` 捆绑，试跑单轮 `≤12` 目标数学 `mr` 与 `6×` 概念 `mw`，将轻量 `bdr` 提到 `6×`，并在多篇小论文批中跨书捆绑 `org`/`sk`/`ma`/`tm`，即可在不破坏任何原生任务包、`ALLOW` 围栏与 `SELF-CHECK` 的前提下释放最大收益。
2. **纵向合并（Vertical Merge，`VM`）在消除冗余环节时收益极高（`VM2` 数学 Brief 并入 Architect、`VM4` Organize→Skeleton、`VM5` 压缩多轮复核级联），但盲目把重型 `4×` 写作会话一直保活反而亏钱（`VM1`）。**
   - **`VM2` 零 Rust 改动突破：** 经 [`ledger.rs:16386-16415`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L16386-L16415) 与 [`zt_digest_swarm_core.py:3404-3406`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3404-L3406) 核实，Rust 原生完成校验只锁 `steps.brief` 与 `context.md` 哈希，**从不要求或哈希 `brief.md`**；唯一拦路的是 Python 的 20 字节检查。将数学 `3c-1 Brief` 直接并入 `3c-2 Architect` **零 Rust 改动即可落地**，直接消掉 Stein `480` 次 / Rudin `374` 次 `mb` 任务。
   - **`VM1 × LE1` 的 Token 陷阱：** 对 Rudin Batch 6 全部 10 个 `4×` `mw → md` 捆绑对做历史重读测算，保活写作会话将新增 **`+40.21M`** 缓存读，仅换回 **`273k`** 初始启动输入（盈亏平衡点要求缓存单价 `p_c / p_u ≈ 0.68%`），峰值上下文冲至 **`469k`**，且 `fill`/`derive` 实际下发的文件清单完全未缩短（`480/480` 与 `187/187` 均为全量 `files`）。因此**放弃**对 `4×` 捆绑做无限制纵向保活。

**已批准架构（定稿锁定——修订版组合 B，分两个精简版本）：**
- **Release 1（零 Rust 改动）：** `P0`（Python `rereview` 门禁 + `-Need` 严格校验）+ 数学 `4×` 转正 + 数学 `2a` 同章 `4×` 捆绑 + `VM2`（数学 `concept` 先行、随后 `formal` 跳过 `mb` 直进 `ma`）+ `VM4`（`org → sk` 热续接 + 小论文跨书捆绑）+ `VM5`（6 条作者自检清单 + `Round ≥ 3` 仅改实质数学错误）+ `LE1`/`LE2`/`LE3`/`LE4`（Econ 启用共享捆绑器并修复键与目标计数、单轮 `≤12` 目标数学 `mr`、`6×` 概念 `mw`、`6×` `bdr`、小论文 `ma`/`tm` 跨书捆绑）。
- **Release 2（3 处外科手术式 Rust 升级）：** `ledger.rs` 原生 `rereview` 闭合 + 定稿 `LE5`（`context.rs:667` 对 `math_unit` 仅内嵌同章 + 已引用前提模型头；`0` 新增文件、`0` 账本/审阅协议改动，`R1`）+ `terms.rs:141` 数值小节排序与独立 `45k` `-ExploreChars` 试点。

---

## 1. 实证基线：四次实盘群集与 Hydrogen 真实遥测

### 1.1 已完成实盘的智能体分布

| 实盘批次 | 群集类型 | 子智能体总数（Hydrogen / Neon） | Step `3c` 占比 | 主要消耗热点 |
|---|---|---:|---:|---|
| **`stein2005real`**（2026-12-07） | 数学（`1×`） | **`2,555`** / `0` | **`1,857`（`72.7%`）** | `480 mb`、`480 mw`（`266` 概念型中 `204` 个 0 子卡！）、`187 md`、`187 mr`、`228 ms/mr2..9`、`120 bd + 120 bdr`、`120 tc`、`109 di`、`54 mp`、`41+20 mi/mir`、`36 lk` |
| **`rudin1976principles`**（2026-12-04） | 数学（B1–B5 `1×`，B6 与 `3e`–`5d` `4×`） | **`1,997`** / `0` | **`~1,620`（`81%`）** | `374 mb`、`365 mw`、`196 md`、`196 mr`、`487` 份复核（高达 `mr7`）；启用 `4×` 后 `bd`→`19`、`bdr`→`19`、`mp`→`14`、`lc`→`9`、`tc`→`54`、`mt`→`1`、`br`→`2` |
| **`mascolell1995microeconomic`**（2026-12-01） | 经济学教材（`1×`） | **`589`** / `1` | **`311`（`52.8%`）** | `66 mw`、`46 mr`、`35 ms`、`35 mc`、`33 mb`、`30 md`、`30 mr2`、`24 ma`；`55 dg`、`49 te`、`28 fig`、`26+8 cb`、`16 lk`、`12 ef`、`10 fg` |
| **`batch_21b743bc`**（2026-11-29） | 17 篇经济学论文（`1×`/临时合包） | **`348`** / `17` | **`120`（`34.5%`）** | `17 ma`、`17 org`、`17 sk`、`25 br`、`25 mw`、`19 mc`、`36 dg`、`32 cb`、`20 tc`、`15 ef`、`13 fg`；其中 `survey.md` 仅 `0.8–1.4 KB`，`skeleton/job.md` 仅 `3.2–39.3 KB` |

### 1.2 Hydrogen 实盘余量与真实 Token 账本（`PLANNER_RESPONSE` 累加）

直接汇总自留存的 `transcript.jsonl`（全部为 `gemini-4-hydrogen-high`）：

| 对照 / 智能体池 | 智能体数 | 未命中输入 | 缓存输入 | 输出 | 峰值上下文 | 中位耗时 | 余量判定 |
|---|---:|---:|---:|---:|---:|---:|---|
| **术语卡 `tc`：** Stein `1×`（`173` 单元）vs. Rudin `4×`（`214` 单元） | `120 → 54`（**-55.0%**） | `25.15M → 15.30M`（**-39.2%**） | `360.75M → 323.03M`（**-10.5%**） | `7.26M → 4.71M`（**-35.1%**） | `298k` | `452s` | **`4×` 已处甜点位**（勿扩至 `8×`） |
| **形式复核 `mr`（按每 4 包归一化）：** Rudin B5 `mr2`（`1×` 样本）vs. B6 `mr1`/`mr2`（`4×`） | `4 → 1`（**-75%**） | `437k → 156k / 172k`（**-64% / -61%**） | `3,341k → 1,631k / 2,489k`（**-51% / -26%**） | `104k → 40k / 38k`（**-62% / -63%**） | `126k–170k` | `382s–430s` | **余量充足**（极适合 `4–6` 单元 `≤12` 目标单轮试跑） |
| **边界写作 `bd`（Rudin `4×`）** | `19` | — | — | `78.6k` 中位 | `311.5k` | `643s` | **`4×` 已近上限**（保持 `4×`） |
| **边界复核 `bdr`（Rudin `4×`）** | `19` | — | — | `24.5k` 中位 | `149.2k` | `294s` | **有余量**（可扩 `6×`；检出 `1.5–1.8%` `wrong`，不可删） |
| **证明审查 `mp`（Rudin `4×`）** | `14` | — | — | `56.0k` 中位 | `217.9k` | `451s` | **`4×` 已处甜点位**（`0` 返修；保持 `4×`） |
| **补链 `lc`（Rudin `4×`）** | `9` | — | — | `40.4k` 中位 | `247.6k` | `443s` | **`4×` 已处甜点位**（保持 `4×`） |
| **配图 `fr`（Stein `1×`）** | `7` | `96.7k` 中位 | `248.5k` 中位 | `20.4k` 中位 | `100.4k` | `81s` | **余量极大**（适合 `4×`） |
| **整理 `org`（Stein `1×`）** | `1` | `105.4k` | `887.7k` | `8.8k` | `103.3k` | `61s` | **极轻载荷**（`survey.md` 仅 `1.1 KB`） |

**两套群集的结构差异：**
- **数学教材（`stein2005real`、`rudin1976principles`）：** 数百个微型单元（`418–480` 单元，`47–55%` 为 `0–4` 张卡的 `concept` 定义，`formal` 平均仅 `1.21–2.37` 张 `推导` 卡），且每个 `context.md` 重复嵌入 **`45.0–49.1 KB`** 同书模型目录（Stein 累计重复 **`23.56 MB`**，Rudin 累计重复 **`18.62 MB`**）。
- **经济学论文（启用 `S1` `-ModelMap` 后）：** 每篇论文仅 `1–6` 个大型规范模型（`22–96` 张卡/模型），外围是极轻的按书单包阶段（`organize/survey.md` `0.8–1.4 KB`、`skeleton/job.md` `3.2–39.3 KB`、`terms.json` `2.7–8.5 KB`）。经济学大教材（MWG）介于两者之间（`65` 个中型形式模型、中位 `29` 张卡、`264` 组、`1,266` 术语）。

---

## 2. 经核实的二维优化提案：纵向合并（`VM`）× 横向扩容（`LE`）

### 2.1 纵向合并提案（`P0`、`VM1`–`VM5`）

| 编号 | 提案 | 适用群集 | 判定与具体机制 | 质量与代码不变量 |
|---|---|---|---|---|
| **`P0`** | **堵住 `rereview` 完成漏洞 + `-Need` 严格校验** | 双群集 | 在 [`zt_digest_swarm_core.py:4351-4371`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L4351-L4371)（Release 1）与 [`ledger.rs:16431`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L16431)（Release 2）中强制要求 `rereview == []` 且 `pending_reviews == []` 且 `needs_split == false` 方可放行完成；在 [`zt_digest_swarm_core.py:3752`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3752) 为 `-Need` 拆卡补上 `-StrictAudit` 并拒绝未匹配/非法元组。 | 堵住实盘中 `33` 个模型的 `56` 条未复核缺口；杜绝 `-Need` 静默丢单。 |
| **`VM1`** | **Step `3c` 写作会话热续接**（`fill → derive → split → close → explain`） | 仅限 Econ 窄场景 / **数学 `4×` 放弃** | **严禁对 `4×` 捆绑做无限制纵向保活**（测算新增 `+40.21M` 缓存读仅省 `273k` 启动输入，峰值冲到 `469k`，且 `fill`/`derive` 仍传全量 `files`）。仅在单模型 Econ 写作出现即时 `split`/`close` 返修（`compiler.rs` 真正缩短 `continuation_files` 的场景）时才可考虑局部复用，其余统一采用干净的按阶段捆绑（`R4`）。 | 每轮严格只认新下发的 `ALLOW`，拆卡后严禁沿用旧地址。 |
| **`VM2`** | **将 `3c-1 Brief` 直接并入 `3c-2 Architect`** | 数学（**高优先级**）、Econ `concept` | **零 Rust 改动即可实现！** 保留原生 `zt-digest model -Step brief`（照常生成 `context.md`、`steps.brief`、哈希以及恢复出来的补写任务）；对数学 `concept`（首批）和数学 `formal`（经小样本试跑后）跳过派生 `#models-brief` 子智能体，放宽 [`zt_digest_swarm_core.py:3405`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3405) 的 `brief.md` 20 字节检查并传 `brief: null`，让 `#models-architect` 直接读取 `context.md`（已含 `本单元的原文`）编排 `plan.json`。大型 Econ 形式/实证模型（含 `inventory.json`/`tables.json`）保留 `mb`。 | 必须保留 `model -Step brief` 可能吐出的恢复内容任务（`compiler.rs:4022-4031`）；架构师包容量保持 `16`（`concept`）与 `12–16`（`formal`），**不砍半到 `8`**（`R3`）。 |
| **`VM3`** | **合并 `3a Events` + `3b Findings`** | Econ | **降级 / 取消专用配对器。** `event.rs` 与 `finding.rs` 各自独立筛组（MWG `0/35` 组列表一致，Akcigit `0/12`，17 篇论文批仅 `11/92`）。直接交给 `LE1` 共享捆绑器各自打包即可。 | 避免为了极低命中率写额外配对逻辑。 |
| **`VM4`** | **`5a Organize → 5b Skeleton` 热续接** | 双群集（Econ 多论文批收益最高） | 保留 `org` 子智能体在确定性 `step5a-finish` 期间待命；仅当 `organize` 发布成功 **且** `skeleton-start` 成功 **且** 该书产出骨架任务时直接向同一 `org` 续发 `skeleton/job.md`（空结果时写出 `[]` 到 `step5a_notes_jobs.json` 防止脏文件复用）。与 `LE4` 跨书捆绑结合后，17 篇论文从 `34 → ~5` 名智能体。 | 完整保留 `verify-skeleton`（31 字红线 + 原生干跑）与 `cards-notes` 分支。 |
| **`VM5`** | **压缩多轮形式复核级联（Stein 9 轮 / Rudin 7 轮）** | 双群集（数学收益最高） | 1. 落地 `P0` `rereview` 闭合门禁。<br>2. 在 `#models-writer` 末尾加入 6 条强制自检清单，精准覆盖前两轮最高频错误（假设标签 `(H1)`：Stein `144` / Rudin `240`；`起点` 依赖：`166` / `239`；步骤推演：`101` / `197`；拆卡后 `思路`/`解读` 一致性：`83` / `124`）。<br>3. 第 `3` 轮起（`--changed`）限定新复核员**仅对数学、逻辑、条件、依赖或记号错误发 `fix`**，禁止对已准确的 `思路`/`解读` 做文风改写（`R7`）；达到轮次上限（数学 `5` / Econ `3`）时触发人工恢复升级，绝不自动放行未闭合的 `rereview`。 | 从根因压低返修轮次，同时保持 100% 独立数学验证。*（注：`compiler.rs:608` 并无 `close -Explain` 参数，`close` 与 `explain` 保持独立命令。）* |

### 2.2 横向扩容提案（`LE1`–`LE5`）

| 编号 | 提案 | 适用群集 | 具体机制与核实后的代码修复点 | 预期收益 |
|---|---|---|---|---|
| **`LE1`** | **数学 `4×` 转正 + Econ 接入共享捆绑器** | 双群集 | 将数学既有 `4×` 捆绑（`0b`、`0d-1`、`3c`、`3e`、`3f`、`3g`、`4a-fix`、`4b-1a`、`4b-2` 数学、`5-pre`、`5c`、`5d-1`、`6b`）从影子模式转正。将 `pack_job_bundles` 开放给 Econ（`zt_digest_swarm_core.py:637,1861,2273,3222,4647,5294` + `zt_econ_swarm_commands.py:1154,1576`），**并先修掉 Astra 抓出的两个必现缺陷**：(a) 从编译器 `state.json`/`plan.json` 解析 Econ 模型分组键，不再走 `_load_math_book_meta`（否则一律落为 `chapter="unknown"` 退化回单例）；(b) 按 `_review_kind` 隔离形式与实证复核，并从 `ALLOW` 读取实证目标数（避免按默认 `1` 误把 `48` 张实证卡塞进同一名复核员）。 | Stein `3c`：`1,857 → 568`（**-69.4%**）；Stein 下游 `3e`–`5d` 降 **65–75%**；Econ 教材与论文批统一到一套确定性捆绑器。 |
| **`LE2`** | **自适应认知单元封顶与单轮 `mr`** | 双群集 | 1. **数学 `mr`（`3c-5/6`）：** 试跑**单轮**独立复核，1 次调用处理 `4`（后续 `6`）个相容单元且总 `推导` 目标 **`≤12`**（仍逐包写独立 `review-*.json` 并跑完整 `review-audit`；Stein `415 → 130` @`4×` / `103` @`6×`，省去多轮波次屏障；`-Changed` 必须实时 `get_card` 重读）。<br>2. **数学 `concept` `mw`：** 扩至 **`6×`**（限总子卡 `≤16` + 头卡/字节上限；Stein `266 → 50` vs. `4×` 的 `72`）。Econ `mw`：**`1–2×`** 且总卡数 **`≤60`**（`75–96` 卡超大实证模型自动 `1×` 单跑；MWG `66 → ~45`）。<br>3. **数学 `2a` 精读笔记：** 开启现有分组的 **`4×` 同章捆绑**（叠加总源字符 `≤25k` 上限，Stein `109 → 30–33`、Rudin `108 → 32–35`，**零 Rust/锚点漂移**；暂缓 `-GroupBy chapter`，因其在 Stein 上会切出 `~52` 组且存在 `math.rs:1456` 双章同组拒收风险）。<br>4. **`1a-1` 术语探索：** 坚持 `1` 切片 = `1` 隔离智能体（防止跨轮心理预去重）；Release 2 修 `terms.rs:141` 数值排序并透传 `-ExploreChars` 试跑 `45k`（Stein `21 → 13`，MWG `49 → 31`）。 | 在严守注意力上限的前提下大幅压低 `2a`、`concept mw` 与 `mr` 的开销与波次延迟。 |
| **`LE3`** | **按实盘余量选择性调高 `K`** | 数学 | 仅将 **`bdr`（`3e` 边界复核）** 从 `4×` 提到 **`6×`**（Rudin `4×` 峰值仅 `149k` / 输出 `24.5k`；Stein `119 → 20` vs. `30`，止步于 `6×`，因 `8×` 仅多省 5 名）。**`bd`（`311k`）、`tc` 数学（`298k`）、`lc`（`248k`）、`mp`（`218k`）** 固定在 `4×`。**`4a` 主循环、`4b-1b`、`4b-2` 概念、`1a-2`** 保持原生 4 轮不嵌套。 | 依据真实上下文与耗时峰值精准加码，不挤压已饱和池。 |
| **`LE4`** | **多篇经济学小论文跨书捆绑** | Econ 多论文批 | 面向多论文批对轻载单书阶段做带容量上限的跨书分轮捆绑（每轮 1 本书；大书自动 `1×` 独跑）：<br>- **`org → sk`（`VM4 + LE4`）：** `≤4` 本且 `skeleton/job.md` 合计 `≤80 KB`（17 篇论文 `34 → ~5` 名）。<br>- **小论文 `ma`（`3c-2`）：** `≤4` 本且合计 `≤12` 模型（形式与实证分开，**同一 staging 目录并发 `validate` 严格 `≤1`** 防 `faults.rs:418` `source-faults.json` 写覆盖；`17 → ~5` 名）。<br>- **小论文 `tm`（`1b`）：** 严守全新上下文（绝不复用 `te`），`≤4` 篇小论文且合计候选行 `≤300`（每轮 1 本；`>150` 行大书独跑；`17 → ~5` 名，`R5`）。<br>- **`7b pi` / `7c pd`：** `pi` 跨小书 `≤8` 模型；`pd` `4 × 12` 对并保留 `_head`/`survey_id`/`output_part` 与协调者逐条核查。 | 消除多论文批中“1 KB 文件也起独立 Hydrogen”的固定开销。 |
| **`LE5`** | **瘦身 `context.md` 中重复 `45–49 KB` 的同书模型目录** | 数学（高收益） | 当前 [`context.rs:667-678`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L667-L678) 将 `49.1 KB`（Stein）/ `45.0 KB`（Rudin）的 `## 本书的其他模型` 重复塞进每个单元的 `context.md`（合计冗余 `23.56 MB` / `18.62 MB`）。**定稿方案（`D2`、`R1`）：** 在 `context.rs:667` 中对 `math_unit` 将内嵌 `## 本书的其他模型` 限定为**同章 + 已引用前提模型头**（保留自排除；Econ 因全书目录仅 `≤7.1 KB` 保持原样）。实现 **`0` 新增文件**、**`0` 额外 `read_file` 工具调用**，以及 **`0` `ledger.rs` / `source-review.json` 协议改动**（由既有 `context_hash` 全权覆盖）。 | 数学 `context.md` 瘦身 **~80%**（`59.8 KB → ~11–14 KB`），直接放大 `VM2` 直编架构师的容量与 Token 收益。 |

### 2.3 明确否决的反模式（被拒的组合 C）

- **绝不把独立对抗复核并入作者会话：** `#models-reviewer`（`mr`）、`#math-boundary-review`（`bdr`）、`#math-proof`（`mp`）必须保持全新上下文。
- **绝不在 Rust 中强行融合 `step_fill` + `step_derive`：** 事务与拆卡状态机改动面过大，收益不及零 Rust 调度方案。
- **绝不把 4 个重型任务包硬塞进 1 条提示词，也不对已是多轮的阶段（`4a`、`4b-1b`、`4b-2` 概念、`1a-2`）做二次 `4×` 嵌套。**
- **绝不混跑 `terms-explore` 与 `cited`，也不把多段 `terms-explore` 放进同一多轮会话**（防止重演 [`swarm-term-discovery-proposal.zh.md`](swarm-term-discovery-proposal.zh.md) 中 `2.63×` 术语漏检坍塌）。

---

## 3. 设计组合对比

| 维度 | 组合 A（零 Rust 子集——仅 Release 1） | 组合 B —— **已批准（Release 1 + 2）** | 组合 C（**驳回**） |
|---|---|---|---|
| **包含提案** | `P0`（Python `rereview` + 严格 `-Need`）+ `VM2`（数学直编 `ma`）+ `VM4`（`org→sk`）+ `VM5`（自检清单 + R3+ 实质复核）+ `LE1`（数学 `4×` + Econ 捆绑器）+ `LE2`（单轮 `mr`、`6×` 概念 `mw`、`4×` 数学 `2a`）+ `LE3`（`6×` `bdr`）+ `LE4`（小论文 `org/sk/ma/tm`） | **组合 A 全部** + Release 2 Rust：`ledger.rs` 原生 `rereview` 门禁 + 极简 `LE5`（`context.rs:667` 目录瘦身）+ `terms.rs:141` 数值排序与 `-ExploreChars 45000` 试跑 | Rust 融合 `fill+derive`、删除 `bdr`、`bd`/`mp`/`tc` 扩 `8×`、无限制 `4×` 保活 `VM1` |
| **Stein（基线 `2,555`）** | 固定返修率下 **`~640–700` 名（-73%～-75%）**；若 `VM5` 清单压减一半 Round 2–9 级联则降至 **`~540–620` 名（-76%～-79%）** | 同等智能体下界（**-76%～-80%**）**叠加** `context.md` 瘦身 `~80%`（`59.8→11 KB`）及 `te` `21→13` —— **真实 Token 费用更低** | 上下文/缓存读反弹且质量下滑 |
| **Rudin（基线 `1,997`）** | **`~520–600` 名（-70%～-74%）** | **`~500–580` 名（-71%～-75%）** + `context.md` 瘦身 `~80%` | 同样存在质量与缓存反弹风险 |
| **MWG（基线 `589` Hydrogen）** | **`~240–290` 名（-51%～-59%）** | **`~220–270` 名（-54%～-63%）**（`te` `49→31`，上下文更干净） | 30–55 卡大型经济学模型易超负荷 |
| **17 篇经济学论文（基线 `348` Hydrogen）** | **`~240–275` 名（较历史临时合包降 `21%–31%`，较严格 `1×` 降 `55%+`）**（`VM4`+`LE4`+`LE1`） | 同上 + 更干净的 `te` 与原生 `rereview` 闭合 | 跨论文隔离风险 |
| **代码改动面** | 仅 Python、Worker Brief 与任务地图（**0 Rust**） | Python + 3 处小而隔离的 Rust 修改（`ledger.rs`、`context.rs`、`terms.rs`） | `compiler.rs` 深度重写 |

*（口径说明：Stein 的 `-73%` 回放基于原 `1×` 返修率不变；真实 API 费用按 $\text{Cost} = p_u U + p_c C + p_o O$ 核算，需以 `PLANNER_RESPONSE` 累加遥测实测为准。）*

---

## 4. Astra（`gpt-6.3-astra`，High）独立审计与工程裁决

Astra（`ASTRA_SESSION=01a26c5e-c664-7681-a67e-88e332baa56f`）对 `E:\zet`（`969f753b`）、`_shared/zt_digest_swarm_core.py`、两套技能、4 次实盘成员表及留存的 `state.json`/`review-*.json`/`transcript.jsonl` 完成了只读审计。

### 4.1 采纳的 Astra 实证发现（`A1`–`A9`，均经我方源码二次核实）

| 编号 | Astra 发现（归属 Astra） | 我方源码核实 | 落地处理 |
|---|---|---|---|
| **A1** | 已完成模型可在 `rereview` 非空时通过 `models-finish`（4 批实盘共 `33` 个模型留存 `56` 条：Rudin `17`、MWG `20`、17 篇 Econ `19`）。 | 已在 [`ledger.rs:16431`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L16431) 与 [`zt_digest_swarm_core.py:4358`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L4358) 核实。 | 列为 **P0**（Release 1 Python + Release 2 Rust）。 |
| **A2** | `VM2` **无需改 Rust**：Rust 只校验 `steps.brief` 与 `context.md` 哈希，从不检查 `brief.md`；仅 Python `cmd_models_architect_jobs:3405` 校验 `brief.md >= 20` 字节；同时需保留 `model -Step brief` 吐出的恢复内容任务。 | 已在 [`ledger.rs:16386-16415`](file:///E:/zet/tools/zt-digest/src/ledger.rs#L16386-L16415) 与 [`zt_digest_swarm_core.py:3405`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3405) 核实。 | 将 `VM2` 提前至 **Release 1**（零 Rust）。 |
| **A3** | 无限制 `VM1 × LE1`（`4×` 热续接 `mw→md`）预计增加 **`+40.21M`** 缓存读仅省 `273k` 启动输入（盈亏平衡 `0.68%`），峰值达 `469k`，且 `fill`/`derive` 全部 `continuation_files == files`（`480/480`、`187/187`）。 | 已核实 `zt_digest_swarm_core.py:1722` 与 Rudin B6 遥测。 | **放弃** `4×` 热续接 `fill→derive`。 |
| **A4** | `cmd_models_derive` 执行 `-Need` 拆卡未传 `-StrictAudit`，且可能忽略未匹配的 work 键。 | 已在 [`zt_digest_swarm_core.py:3752`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3752) 核实。 | 并入 **P0** Release 1 修复。 |
| **A5** | Econ 直接开启捆绑会撞上两个 Bug：`_model_job_bundle_key_fn` 返回 `chapter="unknown"` 导致全部退化为单例；实证复核无 `addresses` 导致 `_job_target_count` 返回 `1`（可能把 `48` 张实证卡打进同一复核员）。 | 已在 [`zt_digest_swarm_core.py:3231-3244`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3231-L3244) 与 `1771` 核实。 | 纳入 `LE1` 规格（状态/计划元数据键 + `ALLOW` 目标计数 + `_review_kind` 隔离）。 |
| **A6** | `VM3`（`Events + Findings`）精确同组率极低（MWG `0/35`、Akcigit `0/12`、17 篇论文批仅 `11/92`）。 | 已核实 `event.rs` / `finding.rs` 与实盘清单。 | 取消 `VM3` 专用配对，统一走 `LE1`。 |
| **A7** | `VM4` 续接条件须为 `organize` 发布成功 + `skeleton-start` 成功 + 存在骨架任务（不能只看 `notes == 0`）；需修复 `step5a_notes_jobs.json` 脏文件隐患；`compiler.rs:608` 无 `close -Explain`。 | 已核实 `zt_digest_swarm_core.py:4864` 与 `compiler.rs`。 | 收紧 `VM4` 触发条件，移除 `close -Explain`。 |
| **A8** | 数学 `2a` `-GroupBy chapter` 在 Stein 上会切出 `~52` 组（非 `28`），且可能触发 `math.rs:1456` 双章同组拒收；保留原分组做同章 `4×` 捆绑即可将 Stein 压到 `30–33`、Rudin 压到 `32–35`，零锚点漂移。 | 已核实 `prepare.rs:425` 与 `math.rs:1456`。 | 采用同章 `4×` `2a` 捆绑，暂缓 `-GroupBy chapter`。 |
| **A9** | Stein/Rudin 前两轮复核主因集中在 `(H1)` 假设标签与 `起点` 依赖；`faults.rs:418` 要求同一 staging 目录最多 1 个并发 `validate`；跨书捆绑需 `(book, id)` 复合标识（17 篇批 `176` 个精读任务仅有 `28` 个不重复裸 ID）。 | 已核实 `context.rs` 与 `zt_digest_swarm_core.py`。 | 纳入 `VM5`、`LE4` 与捆绑子项标识。 |

### 4.2 驳回 Astra 的过度设计与过度防御建议（`R1`–`R7`）

依据 [`docs/agents/workflow-principles.md`](agents/workflow-principles.md)（“保持简单……单一结构、不要留后备……不要过度建设”），我方明确**驳回** Astra 报告中的七项过度设计或过度防御建议：

| 编号 | Astra 建议 | 工程驳回理由（为何过度设计 / 过度防御） | 我方保留的精简替代方案 |
|---|---|---|---|
| **`R1`** | **新建内容寻址目录库 `models/catalogs/<sha256>.md`，并同步改造 `steps.brief`、`source-review.json` 与 `ledger.rs` 校验目录哈希（`Astra §12`）** | `## 本书的其他模型`（`context.rs:667`）只是**建议性的跨模型链接提示表**，不是一手原文依据（`source-review.json` 校验的是原文行段，而非兄弟模型标题）。况且数学 `math-skeleton-apply`（`0d-2`）与经济学 `model-map-apply`（`2.5`）在 Step `3c` 启动前就已一次性分配完所有模型头——该清单在整个 Step `3c` 期间本来就是静态的。为一份静态提示表新建内容寻址目录并跨 crate 改写 `source-review.json` 与 `ledger.rs` 完成协议，属于重度过度建设。 | **已定稿（`D2`）：** 在 `context.rs:667` 对 `math_unit` 仅内嵌**同章 + 已引用前提模型头**（`49 KB → ~4 KB`，零新文件、零额外工具调用、零 `ledger.rs`/`source-review.json` 协议改动；Econ 保留全目录）。 |
| **`R2`** | **要求先跑完 8 组多臂付费副本实验 + 12 套强制回归夹具，才允许放行已验证的捆绑池（`Astra §15`）** | Rudin 实盘已经在 `b6` 与 `3e`/`3f`/`4b`/`5-pre`/`5d` 上完整跑过 `4×`，并通过全书 `verify`（`ok=true, blocking=0`），且实测节省 `-35%～-64%` 真实 Token。把已验证收益锁在 8 组多臂付费实验后面，实验官僚成本比整本书精读还高。 | 全部确定性不变量（`rereview`、严格 `-Need`、`(book, id)`、`ALLOW` 目标数、`VM4`、`VM2` 恢复任务）用**零 LLM 单元测试**锁死；仅对真正全新的认知形态跑 **2 组精简副本试跑**：(1) 单轮数学 `mr` + `6×` 概念 `mw`；(2) `VM2` 数学 `formal` 直编 `ma`（16 单元切片）。已实盘验证的 `4×` 池在 `P0` 修完后立即转正。 |
| **`R3`** | **为 `VM2` 数学直编把 `#models-architect` 容量砍半（`16 → 8`）（`Astra §5.3`）** | `#models-architect` 本来就要同时读 `context.md`（`59.8 KB × 16`）与 `16` 份 `brief.md`（`worker-briefs.md:86`）。取消 `brief.md` 反而**减少**了 `ma` 的读取量；而且 Stein `266` 个 `concept` 单元里有 `204` 个是 `0` 子卡定义。硬砍到 `8` 会白白在 Stein 上多花 `+30` 名 `ma`，尤其在 `LE5` 把 `context.md` 从 `59.8 KB` 压到 `~11 KB` 后更无必要。 | 数学 `concept` 直编保持 `16` 单元/包，`formal` 直接按 `12–16` 单元试跑，不默认砍半到 `8`。 |
| **`R4`** | **为 `VM1` 建一套 11 状态热写入生命周期机（`NEW → … → RETIRED`）+ `300k`/`350k` 上下文预测器 + 8 套子池策略（`Astra §4.5`）** | Astra 自己的账本（`+40.21M` 缓存读 vs. `273k` 启动节省，`0.68%` 盈亏平衡）已经证伪了 `4×` 热续接 `fill→derive` 的经济性。为一个大概率亏钱的实验分支在调度器里维护 11 状态会话跟踪器和 8 套子池规则，直接违背「单一结构、不要过度建设」。 | **对数学 `4×` 彻底取消 `VM1`**，以按阶段捆绑作为唯一简洁结构；仅在确有需要时，对单模型 Econ `split`/`close` 返修做零状态机的轻量续接。 |
| **`R5`** | **无限期搁置小论文 `1b Terms Merge` 跨书捆绑，并回避给出 Econ `LE1` 落地承诺（`Astra §9.2.C, §11`）** | `swarm-term-discovery-proposal.zh.md` 证伪的是*复用 `te` 智能体*或*把多本书塞进同一轮*，而非用**全新** `tm` 智能体按**每轮 1 本书**处理 `≤4` 篇极小经济学论文（单篇 `3–9 KB`、合计候选行 `≤300`，`>150` 行大书仍 `1×` 独跑）。同理，21b743bc 历史上的 25 名 `mw` 属于协调者手工临时合包，缺乏确定性约束；把 Econ 迁到统一的 `pack_job_bundles` 引擎更安全、可复现。 | 在 `LE4` 中纳入带行上限的全新 `tm` 跨小书分轮捆绑（`≤4` 篇、`≤300` 行、每轮 1 篇），并在 Release 1 正式将 Econ 迁入共享捆绑器。 |
| **`R6`** | **新增手动 `--round` / `--explore-chars` CLI 参数，并把捆绑清单破坏性升级为 `schema_version: 2`（`children` 改为对象数组）（`Astra §13.1–13.2`）** | 让协调者手动传 `--round 3` 极易传错，程序直接扫描 `_work` 中现有 `review-*.json` 即可自动判定轮次。把 `children: list[str]` 改成 `list[dict]` 会破坏大量既有单测，新增向后兼容的 `child_keys`（配 `packet["book"]`/`packet["id"]`）即可解决重名。暴露 `--explore-chars` 为用户开关也与“收拢进小型策略表”自相矛盾。 | 轮次自动识别；保持 `children` 向后兼容并附 `(book, id)` 键；`ExploreChars` 经验证后写入变体配置表。 |
| **`R7`** | **仅在复核轮次上限处停机升级，未约束第 3 轮起新复核员的文风往复拉扯（`Astra §2.3, §8`）** | 堵住 `rereview`（`P0`）确保零未复核放行——完全正确；但若不约束 `Round ≥ 3` 新复核员停止对已准确 `思路`/`解读` 做文风改写（如 Stein `review-50` 仅调整措辞），书籍仍会反复撞上限并被迫人工介入。 | 从 `Round ≥ 3`（`--changed`）起，明确要求新复核员**仅针对数学、逻辑、条件、依赖或记号错误发 `fix`**，禁止纯文风改写；同时严守 `rereview == []` 方可完成。 |

---

## 5. 定稿两阶段蓝图（组合 B —— 暂缓实施）

### Release 1 —— 零 Rust 调度升级、`P0` 门禁与 `VM2` 数学直编架构师
1. **P0 正确性修复（`_shared/zt_digest_swarm_core.py`）：**
   - `cmd_models_finish`（`:4351-4371`）：读取每个待完成模型在 `state.json` 中的状态，只要 `rereview` 非空即阻断完成（与既有 `pending_reviews`、`needs_split` 校验并列）。
   - `cmd_models_derive`（`:3752`）：`-Need` 拆卡补传 `-StrictAudit`；将每条 `(work, address, need)` 元组精确匹配到唯一规范活跃工作目录，拒绝 `need < 2`、重复目标与未匹配元组。
2. **统一共享捆绑器（`LE1`–`LE4`，`_shared/zt_digest_swarm_core.py` 与 `zt_econ_swarm_commands.py`）：**
   - 数学既有 `4×`（`0b`、`0d-1`、`3c`、`3e`、`3f`、`3g`、`4a-fix`、`4b-1a`、`4b-2` 数学、`5-pre`、`5c`、`5d-1`、`6b`）从影子模式转正。
   - 启用数学 `2a` 同章 `4×` 捆绑（总源字符 `≤25k`），并将 `bdr`（`3e` 复核）由 `4×` 提至 `6×`。
   - 向 Econ 开放 `pack_job_bundles`（`:637,1861,2273,3222,4647,5294` + `zt_econ_swarm_commands.py:1154,1576`）：从 `state.json`/`plan.json` 解析 Econ 模型分组键（不再误走 `_load_math_book_meta` → `"unknown"`），按 `_review_kind` 隔离形式与实证复核，从 `ALLOW` 读取实证目标数（严守 `≤12` 卡/束），Econ `mw` 限 `1–2×` 且总卡数 `≤60`（超 `60` 卡独跑），补充向后兼容的 `(book, id)` `child_keys`，从 `_work` 自动识别复核轮次，并接入 `LE4` 小论文跨书捆绑（`org/sk` `≤4` 本/`≤80 KB`；`ma` `≤4` 本/`≤12` 模型且同目录并发 `validate ≤ 1`；全新 `tm` `≤4` 篇/`≤300` 候选行、每轮 1 篇；`pi` `≤8` 模型；`pd` `4 × 12` 对）。
   - 支持 `mode: "single_turn"`（`turn_count: 1`、`len(packets) ≤ 6` 且 `target_count ≤ 12`）用于 Pilot 1 数学 `mr`，并支持 `6×`（`≤16` 子卡）用于 Pilot 1 数学 `concept` `mw`。
3. **高收益纵向合并（`VM2`、`VM4`、`VM5`，`_shared/zt_digest_swarm_core.py`、`SKILL.md`、`references/worker-briefs.md`）：**
   - `VM2`：保留原生 `zt-digest model -Step brief`（确保不丢 `compiler.rs:4022-4031` 吐出的恢复内容任务）；对合资格数学单元屏蔽 LLM `#models-brief` 任务（`concept` 直接默认，`formal` 经 Pilot 2 验证后转正）；放宽 `cmd_models_architect_jobs:3405` 对 `direct_source_planning` 输出 `brief: null`，架构师容量保持 `16`（`concept`）与 `12–16`（`formal`）（`R3`）。
   - `VM4`：仅当 `organize` 发布成功 + `skeleton-start` 成功 + 存在骨架任务时，向待命 `org` 续发 `skeleton`；空笔记时写出 `[]` 到 `step5a_notes_jobs.json` 杜绝脏文件复用。
   - `VM5`：在 `#models-writer` 加入 6 条自检清单，在 `#models-reviewer` 加入 `Round ≥ 3` 仅改实质数学错误规则（`R7`）。
4. **单元测试、文档同步与 2 组精简试跑（待正式下令实施时执行）：**
   - 扩充 `test_zt_math_swarm.py` 与 `test_zt_econ_swarm.py` 覆盖全部 `P0`/捆绑器/`VM2`/`VM4` 不变量。
   - 在代码提交同一 commit 内同步更新 `docs/agents/zt-econ-digest-swarm-job-map.md`、`docs/agents/zt-math-digest-swarm-job-map.md` 及两套技能镜像。
   - 在 Stein/Rudin 单章副本切片上跑 Pilot 1（单轮数学 `mr` + `6×` 概念 `mw`）与 Pilot 2（`VM2` 数学 `formal` `12–16` 单元直编 `ma`），通过后再切为默认。

### Release 2 —— 极简 Rust 效率升级
1. **原生 `rereview` 闭合门禁（`tools/zt-digest/src/ledger.rs:16431`）：** 在 `model_finish` 中镜像落地 `P0` `rereview == []` 校验并补单测。
2. **定稿 `LE5` 目录收窄（`tools/zt-digest/src/model/context.rs:667`）：** 对 `math_unit` 将内嵌 `## 本书的其他模型` 过滤为**同章 + 已引用前提模型头**（保留自排除；Econ 保持全目录）。零新文件、零额外读取、零 `ledger.rs`/`source-review.json` 协议改动即可消掉 `20+ MB` 重复冗余（`D2`、`R1`）。
3. **术语探索优化（`tools/zt-digest/src/terms.rs:141` + `scripts/book-digest/layer-steps.ps1:212`）：** 修复新建认领的数值小节排序（恢复旧认领时保原序），并做 1 次 `30k` vs. `45k` 独立探索质量对比。

---

## 6. 定稿决策记录（`D1`–`D3`）

| 编号 | 决策项 | 裁决方 | 锁定结论（2026-12-12） |
|---|---|---|---|
| **`D1`** | **目标设计组合** | 负责人批准 | 批准**修订版组合 B（Release 1 + Release 2）**；组合 C 维持驳回。 |
| **`D2`** | **`LE5` 目录形态（`context.rs:667`）** | 负责人授权定夺 | 定稿为 **`math_unit` 在 `context.md` 内仅内嵌「同章 + 已引用前提模型头」**（Econ 保持全书目录不变；`0` 新增文件、`0` 额外工具调用、`0` `ledger.rs`/`source-review.json` 协议改动）。 |
| **`D3`** | **实施节奏** | 负责人指令 | **仅完成提案与设计组合定稿，暂不实施。** 生产代码、技能、任务地图（`docs/agents/zt-*-digest-swarm-job-map.md`）与 `D:\zt` 均保持不动，待后续明确下令再启动。 |
