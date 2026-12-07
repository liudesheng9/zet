# 提案：`/zt-math-digest-swarm` 四倍任务范围扩容与重编任务地图（Job Map）

Owner: Xingtong Chen

| 字段 | 内容 |
|---|---|
| **状态** | 提案——已经 **Astra**（`gpt-6.2-astra`，`high` 推理强度，标准档；会话 `01a23deb-33fd-73c3-84e5-2ca8c91ce018`）只读代码与日志审计，并完成过度设计/过度防御甄别（`R1`–`R9`）；待负责人拍板（未修改任何生产代码、暂停中的 staging 或 `D:\zt`） |
| **日期** | 2026-12-03 |
| **实证基线** | 暂停的 `rudin1976principles` 群集记录（[`backups/swarm-records/rudin1976principles-2e94d215/`](backups/swarm-records/rudin1976principles-2e94d215/README.md)）与 staging [`D:\zt-digest\rudin1976principles`](file:///D:/zt-digest/rudin1976principles)（推进至 Step 3c 第 5 批 / 全书 `418` 个单元中的 `344` 个，已派生 **`1,652` 名子智能体**、从 `C:` 迁出 `~3.49 GiB`、看板 `2,213` 条消息） |
| **代码基线** | `E:\zet` 工作区 + `C:\Users\chenx\.gemini\config\skills\{_shared\zt_digest_swarm_core.py, zt-math-digest-swarm\}` |
| **英文版** | [`docs/math-digest-swarm-4x-job-range-proposal.md`](math-digest-swarm-4x-job-range-proposal.md)（共用决策编号 `X1`–`X6`、驳回编号 `R1`–`R9` 与章节编号 `§0`–`§6`） |
| **关联文档** | [`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md)、[`docs/math-digest-swarm-proposal.zh.md`](math-digest-swarm-proposal.zh.md)、[`docs/math-digest-swarm-large-book-proposal.zh.md`](math-digest-swarm-large-book-proposal.zh.md)、[`docs/digest-cost-experience.md`](digest-cost-experience.md)、[`docs/digest-group-boundary-proposal.md`](digest-group-boundary-proposal.md)、[`docs/agents/workflow-principles.md`](agents/workflow-principles.md) |

---

## 0. 执行摘要

**问题根因：** 在 Walter Rudin《数学分析原理》（`rudin1976principles`，制备后 `499,596` 字符、`11` 个印刷章、`108` 个准备组、`418` 个数学单元）上，当前 `/zt-math-digest-swarm` 在 **Step 3c 尚未跑完** 时就已派生 **`1,652` 名子智能体**（`C:` 盘会话数据库与日志约 `3.49 GiB`，看板 `2,213` 条消息；当时仅完成 `264` 个单元、第 5 批 `80` 个停在 r2 复核中段、第 6 批 `74` 个未领，后续 `3e`–`6.5` 均未启动；按原口径全书预计 **`~2,200–2,300` 名**）。其中 **`90.7%`（`1,499 / 1,652`）** 来自 Step `3c` 对每个单元、每一轮都单独启动一名子智能体（`mb` `344`、`mw` `344`、`md` `186`、`mr` `186`、`ms`/`ms1` `156`、`mr2` `146`、`ms2..mr5` `70`、`mc` `41`，另有 `23` `ma` 与 `4` `mx`），而 Step `2a`（`#digest`）也因 MinerU 将每个小节标成 H1 而切出 `108` 个极小组（中位 `3,532` 字符，`47/108` ≤ `3,000` 字符）。

**核心方案（方案 X：在保留原生任务原子不变的前提下做调度层 4× 捆绑派发）：**
1. **在群集调度层（`zt_digest_swarm_core.py` / `zt_math_swarm.py`）将小智能体的任务范围扩大约 `4×`，原生 Rust 任务包、`ledger.sqlite3` 认领/令牌/回执、`ALLOW` 写入围栏与 `SELF-CHECK` 全部保持不变。**
2. **遵守 `digest-cost-experience.md`（「一条消息只认真思考它装得下的东西」）：** 严禁把 4 倍文本塞进同一条提示词。改为让一名子智能体通过**分轮独立用户消息（`4 × P`，每轮只处理 1 个原生任务包）**连续完成最多 `4` 个相容任务包；每轮仅附当前包的路径、`ALLOW`、输出文件与检查命令，并采用**波次级广播发下一轮（wave-level broadcast）**，避免协调者 1 对 1 往返唤醒。
3. **贴合数学书结构（`章/附录 → 层级 concept/formal → 轮次`）做自然边界捆绑，同时不给跨章阶段强加硬墙：**
   - **Step `3c`（`mb`、`mw`、`md`、`ms`、`mc`、`me`）**：每名子智能体最多处理 **`4` 个单元**，按 `(外层就绪批, 章, 角色, 层级, 轮次)` 分组——使无证明的 `concept` 定义/公理与有严格证明的 `formal` 定理/命题各自同类相聚；并在稀疏收尾轮（剩余 `≤8` 个任务）放宽「同章」约束，防止尾部退化回单单元。`#models-architect`（`ma`）维持 `≤16` 单元（已是 16×，中位耗时 `531 s`、记录 `304 KiB`）。
   - **Step `3c-5/6`（独立复核 `#models-reviewer`）**：保持全新上下文独立复核，每名复核员捆绑 **`≤4` 个单元且总 `推导` 目标 `≤12` 张**（Rudin 形式单元平均仅 `2.39` 张推导卡）。
   - **Steps `0d-1`（`mi`）、`1a-1`（`te`）、`2a`（`di`）**：分别扩为最多 **`4 × ~30k` 切片**（软偏好同章相邻）与 **`4 × 1` 个同章/同附录组**（Rudin 暂停 run 继续使用已冻结的 `108` 组：`108 → 32`；`-GroupBy chapter` 另在独立副本验证）。
   - **Steps `3e`、`3f`、`3g`、`4b-1a`、`4b-2`（数学术语）、`5-pre`、`5c`、`5d-1`、`6b`**：同样采用 **`4 × P` 调度捆绑**（Boundary/Proof `4 × 4`、数学术语 `4 × 2`、Links `4 × (≤3组/≤30缺口)`、Theory `4 × 4`、Figures `4 × 80`、Bridge `4 × 12`、最终修正 `4 × 8`）。已本身是 4 轮约 48 项的阶段（`4a` `≤40` 卡、`4b-1b` `4×12` 引文、`4b-2` 概念术语 `4×12`）及全书单包阶段（`0d-3`、`1a-2`、`1b`、`5a`、`5b`）保持不变。
4. **回放测算与诚实权衡：** 对已观察到的 `1,652` 次 Rudin 派发按方案 X 回放，Step `3c` 从 **`1,499` → `~440–454` 名**（降幅 **`~70%`**），总计从 **`1,652` → `~487–501` 名**（含不可压缩的 `ma` 与全书单包阶段，总体约降 **`3.3×`**；全书跑完情景为 **`~665–825` 名** vs. 原 `2,200–2,300` 名）。必须坦诚说明：**智能体数量降 4× ≠ Token 费用降 4×**——归档转录显示多轮对话的保留历史增长 `D` 达 `33.3k–59.9k` tokens，四轮叠加产生 `(1+2+3)kD` 历史重读；因此正式切换前必须在副本箱上做 `mr` 与 `mw` 配对实测。

### 决策摘要（`X1`–`X6`）

| 编号 | 决策 | 涉及范围 | 建议结论 |
|---|---|---|---|
| **`X1`** | **方案 X：保持原生任务原子，只在调度层做 `4 × P` 捆绑** | `zt_digest_swarm_core.py`、`zt_math_swarm.py`、`worker-briefs.md` | 将最多 `4` 条相容原生任务记录编成一束派给同一子智能体（每轮 1 包）；保留 `ledger.sqlite3`、扁平 `progress --jobs`、`check-bom` 与逐单元 `ALLOW`/`SELF-CHECK`。不新建复合账本单元，暂不做 `Option Y` 编译器大改。 |
| **`X2`** | **贴合数学书结构的分组键与稀疏尾部放宽** | `3c-1..8`、`2a`、`0d-1`、`1a-1` | `3c` 按 `(外层批, 章, 角色, 层级, 轮次)` 捆绑（`brief` 按索引层级，`fill`/`derive` 按已接受 `plan.level`）；复核严格限 `≤4 单元且 ≤12 目标`；当修复/收尾/讲解轮剩余 `≤8` 个任务时放宽「同章」限制，消除尾部单卡派发。 |
| **`X3`** | **波次级广播发下一轮（拒绝 1 对 1 往返）** | 协调者波次循环（`SKILL.md`） | 先向整波并发派发第 1 包，等整波完成后再向待命子智能体广播第 2（..4）包，每波最多 `3` 次广播，避免协调者产生 `~1,500` 次单对单往返唤醒。 |
| **`X4`** | **暂停中的 Rudin 沿用原 `108` 组；`-GroupBy chapter` 另案验证** | `0c`、`2a`、`terms.rs:141` | Rudin 本次 run 将同章/同附录 `≤4` 个原组捆成 1 个 `#digest` 智能体（`108 → 32`），零地址漂移。`prepare -GroupBy chapter`（`108 → 28`）与修复 `terms.rs:141` 字典序（`s100` 排在 `s11` 前）在独立副本上另行验证。 |
| **`X5`** | **保护注意力上限与已批处理阶段** | `3c-2`、`4a`、`4b-1b`、`4b-2`、`3e`、`3f`、`5d-1` | 保持 `#models-architect`（`≤16`）、`4a`（`≤40` 卡 / 12 卡一轮）、`4b-1b`（`4×12`）、`4b-2` 概念（`4×12`）、原生 `-UnitsPerJob 4` / `-MathPerJob 2` 与 Bridge `12` 源不变；仅通过调度捆绑扩展 `3e`/`3f`/数学术语/`5-pre`/`5c`/`5d-1`/`6b`。 |
| **`X6`** | **副本箱 `mr` / `mw` 配对实测 + 消除「至多两轮复核」文档矛盾** | `D:\zt-test\...`、`job-map.md`、`SKILL.md` | 正式落地前，在副本箱做 `mr`（同时对照「≤12 目标单轮合并」vs.「分轮」）与 `mw` 四联包对比单例的配对实测，核对第 1–4 顺位查错率与真实 Token/耗时；同步修正既有文档「至多两轮复核」与实测 `5` 轮的矛盾。 |

---

## 1. `rudin1976principles` 实证审计与数学书结构特征

### 1.1 暂停点实测数据（`rudin1976principles-2e94d215`）

经直接核查 [`members.json`](file:///E:/zet/backups/swarm-records/rudin1976principles-2e94d215/members.json)、[`swarm/board.jsonl`](file:///E:/zet/backups/swarm-records/rudin1976principles-2e94d215/swarm/board.jsonl)（`2,213` 条消息）、`brain/*/transcript.jsonl` 与 [`D:\zt-digest\rudin1976principles`](file:///D:/zt-digest/rudin1976principles)：

- **全书体量与切分：** 制备文本 `499,596` 字符、`11` 个印刷章、`108` 个准备组（`最小 1,037`、`中位 3,532`、`P90 9,654`、`最大 18,609`；`47/108` ≤ `3,000` 字符、`77/108` ≤ `6,000` 字符）、`418` 个数学单元（`223` 定理、`157` 定义、`26` 推论、`12` 命题；索引层级 `230` `formal` + `188` `concept`）、`418` 个合并术语（`cited/plan.json` 含 `0` 行参考文献）。
- **暂停边界：** 第 1–4 批 `264` 个单元已完成；第 5 批 `80` 个单元已跑完 `brief`、`architect`、`fill`、`derive`、r1 复核与 r1 拆分，停在 r2 复核中段（`26/36`）；第 6 批 `74` 个单元未认领。已进入规划的基准分母为 **`344`** 个单元。

| 阶段 / 角色 | 前缀 | 已派生数量 | 中位模型响应 / 工具调用 | 中位耗时 | 中位 DB 体积 / 合计 | 中位转录大小 | 问题诊断 |
|---|---|---:|---:|---:|---:|---:|---|
| **0d-1** 数学索引 | `mi`, `mir` | `20 + 1` | `2` read, `3` cmd, `4` write | `143 s` | `1,664 KB` / `34.3 MB` | `43.7 KB` | 仅 `~25k` 字符/包 |
| **0d-3** 符号表 | `mn` | `1` | `2` read, `3` cmd, `3` write | `126 s` | `1,440 KB` / `1.4 MB` | `32.0 KB` | 全书 1 名（已最小） |
| **1a-1** 术语探索 | `te` | `21` | `3` read, `4` cmd, `2` write | `85 s` | `1,376 KB` / `28.2 MB` | `64.3 KB` | 仅 `~24k` 字符/包；`terms.rs` 按文件名排序把 `s100` 排在 `s11` 前 |
| **1a-2 / 1b** 引文 / 合并 | `cl`, `tm` | `1 + 1` | `1–10` read, `1–15` cmd | `42 s / 262 s` | `3.4 MB` | `22.3 / 121.8 KB` | 全书 1 名（已最小） |
| **2a** 读书笔记 | `di` | **`108`** | `4` read, `2` cmd, `2` write | `96 s` | `1,472 KB` / `158.2 MB` | `55.6 KB` | MinerU 把小节标成 H1，导致 `108` 个极小组（中位 `3,532` 字符） |
| **3c-1** 单元简报 | `mb` | **`344`** | `11` resp / `18` calls | `93 s` | `1,408 KB` / `488.5 MB` | `59.8 KB` | 1 单元/人；每人重复读 `55 KB` `context.md`（其中 `43.9 KB` 是全书目录） |
| **3c-2** 架构规划 | `ma` | `23` | `11` read, `10` cmd, `8` write | `531 s` | `4,032 KB` / `90.2 MB` | `303.8 KB` | 已达 `≤16` 单元/人（最长 `750 s`） |
| **3c-3** 单元填充 | `mw` | **`344`** | `12` resp / `17` calls | `187 s` | `1,792 KB` / `603.3 MB` | `58.6 KB` | 1 单元/人（`158` 个 `concept` 仅 1–4 张短卡） |
| **3c-4** 推导撰写 | `md` | **`186`** | `9` resp / `14` calls | `130 s` | `1,536 KB` / `280.7 MB` | `46.4 KB` | 1 单元/人（形式单元平均仅 `2.39` 张推导卡，共 `444` 张） |
| **3c-5** 一轮复核 | `mr` | **`186`** | `5` resp / `9` calls | `116 s` | `1,216 KB` / `220.0 MB` | `29.4 KB` | 1 单元/人（`compiler.rs:4144` 强制按整单元单包派发） |
| **3c-6** 拆分与 2–5 轮复核 | `ms`/`ms1`, `mr2..5`, `ms2..4` | **`372`** | `4–8` read, `6–12` cmd | `86–186 s` | `~663 MB` | `60.5–107.2 KB` | 1 单元/人（`156` r1 拆分、`146` r2 复核、`70` 后续轮次） |
| **3c-7 / 3c-8** 收尾 / 讲解 | `mc`, `mx`, `mds` | **`46`** | `3` read, `7` cmd | `94–163 s` | `61.4 MB` | `48.5–59.5 KB` | 1 单元/人 |
| **截至暂停点合计** | — | **`1,652`** | — | — | **DB `~2.52 GiB`（共 `~3.49 GiB`）** | — | **仅 Step 3c 占 `1,499` 名（`90.7%`）** |

### 1.2 决定任务范围的四个数学书结构特征

1. **章—节—条目层级 vs. 扁平 H1 切分：** MinerU 常将带标号定理（`# 3.4 定理。`）、短小节（`# 子序列`）与习题都标成一级标题。[`prepare.rs:412`](file:///E:/zet/tools/zt-digest/src/prepare.rs#L412) 在非 `chapter` 模式下遇到任何一级标题切换就切组，把 `11` 章拆成 `108` 组。按章视角合并相邻小组，`15k–98k` 字符/章恰好构成自然的工作上下文边界。
2. **`concept` 与 `formal` 的天然双峰分化：**
   - 在已规划的 `344` 个 Rudin 单元中，**`158` 个（`45.9%`）为 `concept` 计划**（`148` 个 1–3 张分卡、`10` 个 4 张，**`0` 张推导卡**、无需独立复核）；**`186` 个（`54.1%`）为 `formal` 计划**（共 `444` 张推导卡，平均 `2.39` 张/单元，单单元最多 `9` 张待复核目标）。
   - **代码审计发现的关键细节：** 有 **`9` 个在 `units.json` 索引为 `formal`（且原文带行内证明）的单元，在规划阶段被改为 `concept`**（如 `34|e` 定理 4.4、`34|g` 定理 4.6、`34|l` 定理 4.9、`34|q` 定理 4.15、`34|x` 定理 4.23、`41|h` 定理 5.10 等）。因此：`brief` 派发需按索引层级分组，`fill`/`derive` 需按已接受的 `plan.level` 分组；且 Step `3f` 会跳过 `concept` 模型（[`math.rs:135`](file:///E:/zet/tools/zt-digest/src/math.rs#L135)），因此需另行核查这 `9` 个转类定理的原书证明是否完整保留，不可盲目省略 `brief`。
3. **为什么 `361` 份复核文件给出了 `332` 个 `fix`（是真查错，不能靠弱化复核去省人）：**
   - 第 1 轮（`186` 份）：`161 ok, 265 fix, 19 split`（`156/186` 单元需修）；第 2 轮（`146`）：`225 ok, 63 fix, 4 split`；第 3 轮（`24`）：`34 ok, 3 fix, 1 split`；第 4 轮（`4`）：`8 ok, 1 fix`；第 5 轮（`1`）：`2 ok`。总计 **`430 ok, 332 fix, 24 split`**。
   - 抽查 `15|ab`（定理 3.25 `review-17.json` / `review-32.json`）与 `15|al`（`review-18.json`）可见，复核确实拦截了指标混写、遗漏发散前提 `(H4)` 导致蕴涵失效、必须拆卡的证明切点等实质数学错误。正确做法是**保持独立复核并按 `≤4 单元且 ≤12 目标` 捆绑**，而不是放松或跳过复核。
4. **全书唯一型 vs. 局部可捆绑型：** `0d-3` 符号表、`1b` 术语合并、`5a` 整理、`5b` 骨架索引本质上是 1 书 1 名；其余局部扫描/编写/复核阶段均可按 `4×` 扩展。

---

## 2. 逻辑一致性与代码审计（`X1`–`X6`）

### 2.1 方案 X（调度层捆绑）对比方案 Y（编译器大改 / L5）

| 维度 | 方案 X：调度层 `4 × P` 捆绑 | 方案 Y：Rust 编译器多单元包 + 跳过 `concept` 简报 | 结论 |
|---|---|---|---|
| **改动范围** | 仅改 `zt_digest_swarm_core.py`、`zt_math_swarm.py`、`worker-briefs.md`（零 Rust 改动） | 需改 `compiler.rs`、`model-steps.ps1`、`math.rs`、`ledger.rs` | **采用方案 X** |
| **Rudin 降幅** | **`1,652 → ~487–501`**（`3c`：`1,499 → ~440–454`，降 **`~70%`**） | 降幅相近，但状态机耦合风险高 | **采用方案 X** |
| **账本与恢复安全** | 账本认领、令牌、`ALLOW`、自查命令与扁平 `progress` 完全保留；半途中断只补派未完子包 | 需新建复合单元状态；跳过 `concept` 简报与上述 `9` 个转类定理冲突 | **采用方案 X** |
| **独立复核隔离** | 每轮保持全新 `#models-reviewer`（`≤4 单元且 ≤12 目标`），绝不与写手共享上下文 | 容易打破写/审分离 | **采用方案 X** |

### 2.2 代码级约束与关键核查结论

1. **必须保留扁平原生 `jobs` 数组，不得用合成复合对象替换（`X1`）：**
   - [`cmd_models_split`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L3141) 直接按顶层条目读取 `_review_kind`、`_work`、`output` 和 `addresses`；[`cmd_progress`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L1339) 仅看顶层输出文件存在性且无法验证写卡型修改。因此 `*_jobs.json` 必须保持扁平原生数组，另行生成只含引用 ID 的 `*_bundles.json` 供派发。
2. **逐轮切换实际写权限与收集 `(work, address, need)`（`X1`）：**
   - Rudin 的 `344` 个单元分布在 `111` 个 `models/m-*` 工作目录（其中 `70` 个目录只有 `2` 个单元——若禁止跨 `_work` 捆绑，`mb` 只能从 `344` 降到 `146` 而不是 `~95`）。因此允许同章/同批跨 `_work` 捆绑，但**每轮必须精确切换当前子包的 `ALLOW` 文件、输出路径和 `CHECK` 命令**，并将 `-Need` 拆分收集为 `(work, address, need)` 交给 [`cmd_models_derive`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L2987)（[`compiler.rs:4889`](file:///E:/zet/tools/zt-digest/src/model/compiler.rs#L4889)）。
3. **暂停中的 Rudin 沿用 `108` 组做 4× 捆绑（`108 → 32`），`-GroupBy chapter` 单独副本验证（`X4`）：**
   - 我们在内存中按 [`prepare.rs:71,396`](file:///E:/zet/tools/zt-digest/src/prepare.rs#L396) 复现了 Rudin 的 `-GroupBy chapter`（`--max-chars 25000`）：会生成 `28` 组，每组包含 `1`–`11` 节（`9` 组超过 `4` 节，`s15..s25` 达 `11` 节），且因 `math-index` 保持整组不拆，索引分片反而从 `20` 升到 `24`！同时 [`_prepare_argv`](file:///C:/Users/chenx/.gemini/config/skills/_shared/zt_digest_swarm_core.py#L853) 尚未透传 `-GroupBy` 也未在账本复用校验中比对分组模式。相反，保持原 `108` 组而在 Step `2a` 把同章/同附录最多 `4` 个原组捆成 1 个智能体，直接做到 **`108 → 32`**，且零地址改动。
4. **`terms.rs:141` 节文件字典序问题（`X4`）：**
   - [`terms.rs:141`](file:///E:/zet/tools/zt-digest/src/terms.rs#L141) 对 `s*.md` 做字典序排序，导致 Rudin 的 `explore-02` 同时包含 `s08, s09, s10, s100..s103`（横跨第 1、2、11 章）。对已发掘切片保持原文件清单不变（`21 → 6` 捆绑），新运行应改按 manifest 顺序切分后再谈同章对齐。
5. **`context.md` 重复目录体积（`X1`、§5）：**
   - `344` 份 `context.md` 中位大小为 `35,099` UTF-16 字符 / `55,457` UTF-8 字节，其中 [`context.rs:394`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L394) 生成的 `## 本书的其他模型` 独占 `28,302` UTF-16 / `43,893` 字节。因 [`compiler.rs:3302`](file:///E:/zet/tools/zt-digest/src/model/compiler.rs#L3302) 对每份 `context.md` 计算哈希，本方案暂不动 `context.rs`，将其列为后续降本独立候选。
6. **消除现有技能文档中的「至多两轮复核」自相矛盾（`X6`）：**
   - [`SKILL.md:65`](file:///C:/Users/chenx/.gemini/config/skills/zt-math-digest-swarm/SKILL.md#L65) 与 [`job-map.md:55`](file:///C:/Users/chenx/.gemini/config/skills/zt-math-digest-swarm/references/job-map.md#L55) 写着「至多两轮复核」，而 Rudin 归档实际跑到了第 5 轮（`mr`..`mr5`）。重编后的地图应明确：按配置轮数上限收敛，超限仍有未决项则显式停机走恢复流程，不得悄悄放行也不得文档与实践脱节。

---

## 3. 重编后的 `/zt-math-digest-swarm` 任务地图（4× 目标架构）

> **状态标注：** 下表为**待批复实施的 4× 目标任务地图（`PROPOSED`）**，需待负责人批准、Python 调度器实现与副本箱试跑验证后，方同步替换 [`docs/agents/zt-math-digest-swarm-job-map.md`](agents/zt-math-digest-swarm-job-map.md) 中的现行 `1×` 表。
>
> **记号说明：** **`4 × P`** 表示 **1 名子智能体按「波次级广播」分轮处理最多 `4` 个大小为 `P` 的原生任务包（每轮 1 包）**，原生输出路径、`ALLOW` 与 `SELF-CHECK` 均保持不变。`J` 为该阶段实际发出的合规原生任务包数量。

### 3.1 模型分工与推理强度

| 角色 | 模型与强度 | 职责范围 |
|---|---|---|
| **Coordinator（协调者）** | 当前会话模型 | 运行 `zt_math_swarm.py`（共享核心 `zt_digest_swarm_core.py`），生成 `*_bundles.json`，执行波次级 Turn `1..4` 广播，按**扁平** `jobs` 检查产物，并串行执行所有 `apply`/`publish`/`settle`/`finish-batch`。 |
| **Swarm Executors（并发执行者）** | `gemini-4-hydrogen-high` | 所有认知工作池；每名执行者领取 `1` 束（`≤4` 个相容原生包，每轮 1 包）或指定的全书/架构包。 |
| **Deterministic Steps（确定性步骤）** | `0 LLM` | `preflight`、`prepare`、`math-skeleton-apply`、`cards`、`models-finish`、`math-boundary-apply/settle`、`math-proof-repair/apply`、`term-link`、`step6-plan`、`step6-finish`、`verify`、`tail-lists`。 |

### 3.2 分阶段 4× 重编任务对照表（`0a`–`6.5`）

| 阶段 | 执行池 | 原 `1×` 范围 | 重编 `4×` 目标范围 | 捆绑键与机制 | 自查与门槛 | Rudin 数量变化（`实测 → 重编`） |
|---|---|---|---|---|---|---|
| **0a. 预检与备份** | `—` (`0 LLM`) | 全批 | **全批** *(不变)* | 确定性脚本 | `VACUUM INTO` + `integrity_check` + dry-run `prepare` | `0 → 0` |
| **0b. 读图说明** | `#figure-explain` (`fig-*`) | `8` 张图 | **最多 `4 × 8` 张图**（`8` 张/轮） | 捆绑 `≤4` 个连续 8 图原生包（`IMAGES_PER_JOB=8` 不变） | 每包 `explain-check` (`faults: 0`)；`explain-finish` | `0 → 0`（Rudin 无图；多图教材 `4×`） |
| **0c. 制备** | `—` (`0 LLM`) | 1 书（`~25k`, `≤3` 节） | **1 书** *(暂停 run 保留 `108` 组；`-GroupBy chapter` 另测)* | 确定性脚本 | `ok=true, groups > 0` | `0 → 0` |
| **0d-1. 数学索引** | `#math-index` (`mi-*`, `mir-*`) | `1` 个 ~30k 切片 | **最多 `4 × ~30k` 切片**（`~120k` 字符/人） | 捆绑 `≤4` 个相邻切片（软偏好同章）；修复波次同步 `4×` | 逐切片 `index-check` (`faults: 0`)；`math-index-join` | `20 → 5`（+ `1 → 1` 修复） |
| **0d-2. 建骨架与登记** | `—` (`0 LLM`) | 1 书 | **1 书** *(不变)* | 确定性脚本 | `skeleton_units > 0, settle_refused == 0` | `0 → 0` |
| **0d-3. 全书符号表** | `#math-notation` (`mn-*`) | 1 书（`≤80` 符号） | **1 书** *(不变)* | 全书单包 `[*]` | `notation/book@1` settled | `1 → 1` |
| **1a-1. 术语探索** | `#terms-explore` (`te-*`) | `1` 个 ~30k 范围 | **最多 `4 × ~30k` 范围**（`~120k` 字符/人） | 捆绑 `≤4` 个相邻范围（软偏好同章） | 逐片 `terms-check --kind explore` + `--batch-check` | `21 → 6` |
| **1a-2. 引文表读取** | `#cited-list` (`cl-*`) | 1 项（`4×60` 行） | **1 项（`4×60` 行）** *(不变，已是 4 轮)* | 独立并发池 `cl-*`（`R3`） | 每轮 `cited -Step precheck`；`unit == "done"` | `1 → 1` |
| **1b. 术语合并** | `#terms-merge` (`tm-*`) | 1 书（全新） | **1 书（全新）** *(不变)* | 全书单包 `[*]` | `terms-check --kind merge`；`gate_complete=true` | `1 → 1` |
| **2a. 读书笔记** | `#digest` (`di-*`) | `1` 组（`~25k`, `≤3` 节） | **原布局：`4 × 1` 组**（同章且同附录边界）；*(新按章制备：`1` 原生章组多轮)* | 捆绑 `≤4` 个同章/同附录连续组，每轮 1 组 | 每组跑完双检 `group-finish -CheckOnly` 与 `coverage` (`faults: 0`) | `108 → 32` *(若新按章制备则为 `28`)* |
| **2b. 离线卡检查** | `—` (`0 LLM`) | 逐组 | **逐组** *(不变)* | 确定性脚本 | `_finish_gate_ok`, `gate_complete=true` | `0 → 0` |
| **3c-1. 单元简报** | `#models-brief` (`mb-*`) | `1` 单元 | **最多 `4` 单元/人**（`4 × 1`，每轮 1 单元） | `(外层批, 章, 索引层级)` | 各自写出 `brief.md` | `344 → 95` |
| **3c-2. 架构规划** | `#models-architect` (`ma-*`) | `≤16` 待办单元 | **`≤16` 待办单元** *(不变——已是 16×)* | 同书包串行（`arch-<key>-01..NN`） | `validate` (`faults: 0`) | `23 → 23` |
| **3c-3. 单元填充** | `#models-writer` (`mw-*`) | `1` 单元 | **最多 `4` 单元/人**（`4 × 1`，每轮 1 单元） | `(外层批, 章, 计划层级)` | 逐轮切换 `ALLOW` 并运行 `CHECK`/`SELF-CHECK` | `344 → 96` |
| **3c-4. 推导撰写** | `#models-writer` (`md-*`) | `1` 单元 | **最多 `4` 单元/人**（`4 × 1`，每轮 1 单元） | `(外层批, 章, 计划层级)`；`-Need` 拆分单独先行 | 逐轮切换 `ALLOW`；按 `(work, addr, need)` 汇总拆分 | `186 → 52` (+ `1` `mds`) |
| **3c-5. 独立复核** | 全新 `#models-reviewer` (`mr-*`) | `1` 单元（全部目标） | **全新复核员：`≤4` 单元且总 `推导` 目标 `≤12` 张** | `(外层批, 章, 轮次)`；单单元超 `12` 张则独享 1 人 | 各自写平铺 `review-*.json`；覆盖全部分配目标 | `186 → 53` |
| **3c-6. 拆分、修正与再复核** | `#models-writer` (`ms-*`), 全新 `#models-reviewer` (`mr2-*`) | `1` 单元/轮 | **每轮最多 `4` 单元/人** *(复核仍限 `≤12` 目标；剩余 `≤8` 个任务时放宽「同章」约束)* | `(外层批, [>8则按章], 轮次)` | `review-audit` + `split -StrictAudit`；平铺 `review_jobs` 审计 | `370 → ~110–117` |
| **3c-7. 收尾修复** | `#models-writer` (`mc-*`) | `1` 单元 | **每轮最多 `4` 单元/人** *(剩余 `≤8` 时放宽同章)* | `(外层批, [>8则按章], 轮次)` | `models-close`（`faults: 0`，至多 3 轮） | `41 → ~11–13` |
| **3c-8. 行内讲解** | `#models-writer` (`me-*`/`mx-*`) | `1` 单元 | **最多 `4` 单元/人** *(剩余 `≤8` 时放宽同章)* | `(外层批, [>8则按章])` | `SELF-CHECK` + `models-explain-apply` (`refused==0`) | `4 → 1–4` *(放宽尾部则 `1`)* |
| **3c-9. 完成与排空** | `—` (`0 LLM`) | 有界批次 | **有界批次（`≤64`）** *(不变)* | 确定性脚本 | `models-finish --strict-head-r2` | `0 → 0` |
| **3e. 数学边界** | `#math-boundary` (`bd-*`), 全新 `#math-boundary-review` (`bdr-*`) | 写 `4` 单元；审 `1` 批 | **写：`4 × (4 单元)` = `≤16` 单元；审：`4 × (1 补写批)`** | 保留原生 `-UnitsPerJob 4`；调度层捆绑 ≤4 包/人 | 每 `v-*` 包跑 `boundary-review-check`；`settle` | 全书情景：`105 → ~27` 写 (+ 审 `4×`) |
| **3f. 证明复核** | 全新 `#math-proof` (`mp-*`, `mpr-*`) | `4` 条形式结果 | **最多 `4 × (4 结果)` = `≤16` 条形式结果** | 保留原生 `-UnitsPerJob 4`；捆绑 ≤4 包/人（修补波次同步 `4×`） | 逐包 `proof-check` (`faults: 0`)；`proof-apply` | 情景（`230` 结果）：`58 → ~15` |
| **3g. 遗留讲解** | `#models-writer` (`me-*`) | `1` 讲解单元 | **最多 `4` 讲解单元/人** | 同书捆绑（`4 × 1`） | `explain` 账本门控完成 | `J → ⌈J/4⌉` |
| **4a. 全书卡片复核** | `#card-cycle` (`cb-*`, `cbf-*`) | `≤40` 卡（`12`/轮）；`16` 孤儿；`8` 修正 | **`≤40` 卡（`12`/轮）；`16` 孤儿；`8` 修正** *(不变——已是 3–4 轮；修正必要时捆 `4 × 8`)* | 原生 `then` 分轮 | 末轮 `SELF-CHECK` (`faults: 0`), `quality_complete=true` | 保持不变 *(防 16 轮膨胀)* |
| **4b-1a. 链接** | `#step4b-link-cited` (`lc-*`) | `≤3` 组 / `≤30` 缺口 | **最多 `4 ×` 原生 Link 条目**（名义上限 `≤12` 组 / `≤120` 缺口） | 捆绑 ≤4 条 `Join-LinkJobs`；finish 前必须检查**全部**组草稿（`output` 只写首组） | 逐组 `SELF-CHECK`；`owned_paragraph` R22 + `gate_complete=true` | `~36 → ~9–11` |
| **4b-1b. 引文卡** | `#step4b-link-cited` (`lc-*`) | `48` 篇（`4 × 12`） | **`48` 篇（`4 × 12`）** *(不变——已是 4 轮)* | 原生 4 轮对话 | `SELF-CHECK` (`faults: 0`), `book == "done"` | `0–1`（Rudin `0` 行） |
| **4b-2. 术语卡** | `#step4b-term-cards` (`tc-*`) | 概念 `4×12`；数学 `2` | **数学：`4 × 2`（`≤8` 数学术语，每轮 2 个含自审）；概念：`4 × 12`** *(不变)* | 原生 `-MathPerJob 2` 不变，调度捆绑 ≤4 数学包/人；重试同步 `4 × 2` | `SELF-CHECK` + 逐条 `*-self.json` 结论；`book == "done"` | 情景（若全 `418` 数学）：`209 → ~53` |
| **5-pre. 数学理论卡** | `#math-theory` (`mt-*`) | `1–4` 理论卡（`chunks(4)`） | **最多 `4 × 4` = `≤16` 理论卡**（`4`/轮） | 捆绑 ≤4 个原生 `t-*.json` 包 | 严格覆盖 `t-*.json` + `theory-apply`；`theory/book@N` | `3 → 1`（`11` 张理论卡） |
| **5a. 全书整理** | `#organize` (`org-*`) | 1 书 | **1 书** *(不变)* | 全书单包 `[*]` | `organize-apply` + `publish organize` | `1 → 1` |
| **5b. 全书骨架** | `#skeleton` (`sk-*`) | 1 书 | **1 书** *(不变)* | 全书单包 `[*]` | `skeleton -Step apply` dry-run + `≤31` 字 | `1 → 1` |
| **5c. 图表匹配** | `#figures` (`fr-*`) | `≤80` 卡 | **最多 `4 × 80` = `≤320` 卡**（`≤80`/轮） | 读一次 `list.md`，分轮处理 ≤4 个 `jNNN.md` | 逐包 `SELF-CHECK` (`faults: 0`)；`publish figures` | Rudin `0 → 0`；多图教材 `4×` |
| **5d-1. 跨书桥接** | `#bridge` (`br-*`) | `≤12` 源（`≤84` 对） | **最多 `4 × 12` = `≤48` 源**（`12`/轮） | 捆绑 ≤4 个 `br-NNN.md`；保留全书 `60` 源筛选上限 | 逐包 `SELF-CHECK`；`bridge-apply` + publish | `5 → 2`（`60` 源上限） |
| **5d-2..6.5** | `—` (`0 LLM`)，仅 `6b`（`4 × ≤8` 修卡） | `0 LLM` / `6b` `8` 卡 | **`0 LLM` / `6b` `4 × ≤8` 修正卡** | 确定性脚本（`6b` 捆绑 ≤4 修复包） | `verify` (`math_audit["blocking"]==0`) + `tail-lists` | `0 → 0`（触发 `6b` 时 `4×`） |

### 3.3 Rudin 子智能体数量预测汇总

- **截至暂停点已观察部分（Steps `0d`–`2a` + `3c` 第 1–5 批）：**
  - 原基线：`153`（`0d`–`2a`）+ `1,499`（`3c`）= **`1,652` 名**。
  - 4× 重编任务地图：**`~47`（`0d`–`2a`）+ `~440–454`（`3c`）= `~487–501` 名**（总降幅 **`~3.3×`**，`3c` 降幅 **`69.7%`**；所有被扩容的小型任务池均实现 **`3.8–4.0×`** 缩减！）。
- **全书跑完估算（`418` 单元 + `3e`–`6.5`）：**
  - 原基线：`~2,200–2,300` 名。
  - 4× 重编任务地图：**`~665–825` 名**（中心情景 `~700` 名，取决于第 6 批复核轮数、`4a` 卡片密度以及 `418` 个术语中数学类占比）。

---

## 4. 驳回的过度设计与过度防御设计（`R1`–`R9`）

遵循 [`docs/agents/workflow-principles.md`](agents/workflow-principles.md)（「保持简单、不做过度建设」），我们明确驳回九项过度设计或过度防御规则——其中 **`R1`–`R7` 经 Astra 审计共同确认**，**`R8`–`R9` 为我们对 Astra 自身方案中过度防御条款的直接反驳**：

| 编号 | 被驳回的设计 / 规则 | 为什么属于过度设计或过度防御 | 正确替代方案 |
|---|---|---|---|
| **`R1`** | **新建第二套调度器、四单元复合账本单元或复合回执格式** | `ledger.sqlite3` 已完备管理原子认领、令牌、产物、重试与结算；再造「四合一完成态」只会在崩溃恢复时产生两套互相打架的真相。 | 保持 `jobs` 与 `ledger.sqlite3` 的单包粒度，仅新增无状态派发索引 `*_bundles.json`。 |
| **`R2`** | **把 4 个任务包拼进同一条提示词，或在 `4a` / `4b-1b` / `4b-2` 概念术语上再套 4×** | [`digest-cost-experience.md:184`](digest-cost-experience.md#L184) 已实证单条巨型消息会严重失焦（查错从 `9/12` 跌到 `1/12`）；对本就 4 轮的 `4×12` 任务再套 4× 会变成 `16` 轮（`192` 项）超长对话。 | 扩容池严格保持「1 轮 1 原生包」；`4a`（`40`）、`4b-1b`（`4×12`）、`4b-2` 概念（`4×12`）维持现状。 |
| **`R3`** | **在暂停的 Rudin 上原地按章重分组，或宣称 `4a` 自动从 `108` 降到 `28`** | 原地重分组会推翻全部已冻结地址、`units.json` 锚点与 `108` 份已完成笔记回执；`108 → 28` 相比 `108 → 32` 仅少 `4` 个 `2a` 代理，却会让 `math-index` 分片从 `20` 涨到 `24`。 | Rudin 原地沿用 `108` 组做 4× 捆绑（`108 → 32`）；`-GroupBy chapter` 在独立副本箱单独验证。 |
| **`R4`** | **给 `math-index`、`terms-explore`、`math-theory`、`organize` 强加硬性「同章切分墙」** | 跨章检索正是为了把跨节延迟证明与理论脉络合在一起；`terms.rs:141` 本身就会把 `s100` 排在 `s11` 前。 | 仅将同章作为 `0d-1` / `1a-1` 的软性捆绑偏好，不设硬边界。 |
| **`R5`** | **机械把 `ma` 扩到 `64`、`-UnitsPerJob` 扩到 `16`、`-MathPerJob` 扩到 `8` 或放大 Bridge 候选上限** | `ma` 在 `16` 单元时中位耗时已达 `531 s`（`max 750 s`，`304 KB` 转录）；把原生 `-UnitsPerJob` 调到 `16` 只会放大边界复核与证明修复的爆炸半径，却不比调度捆绑少派任何人。 | 保持 `ma ≤ 16` 及原生 `-UnitsPerJob 4` / `-MathPerJob 2`，由调度捆绑实现 `4×`。 |
| **`R6`** | **用 `Option Y` 删除 `concept` 简报、合并 `fill`+`derive` 或因修正率高而削弱独立复核** | Rudin 已有 `9` 个索引 `formal` 定理在规划后转为 `concept`；`derive` 依赖 `fill` 与 `-Need` 拆分；`mr` 拦截了大量真实数学逻辑错误（`332` 条修正）。 | 保留 `Option X` 全角色隔离与独立复核。 |
| **`R7`** | **把「子智能体少 4 倍」等价宣传为「Token 费和总耗时降 4 倍」** | 四合一能省下 3 次启动开销和大量 `C:` 盘 DB 体积（`~3.49 → ~1.1 GiB`），但会增加 `(1+2+3)kD` 的对话历史重读并使组内 4 包串行。 | 将子智能体数、磁盘占用、Token 消耗、耗时、查错率五项指标分开汇报。 |
| **`R8`** | **反驳 Astra 规则 2 的「逐个智能体 1 对 1 协调者往返发下一包」** | 若协调者对 `501` 名子智能体的每一包都逐一收信、再逐一点对点发下一包，协调者自身将被 **`~1,500` 次额外唤醒** 和看板刷屏拖垮成单线程瓶颈。 | 改用**波次级广播（Wave-level Turn `t` Broadcast）**：先整波发第 1 包，等波次完成再统一向待命成员广播第 2（..4）包（每波至多 3 次广播）！并对 **`mr` 单轮直审 `≤12` 目标**（Rudin 4 单元平均仅 `9.6` 个目标，低于 `12` 上限）做直接 A/B 实测。 |
| **`R9`** | **反驳在稀疏修复/收尾/讲解尾部（`ms2..4`、`mr2..5`、`mc`、`mx`）仍死守同章约束** | 当收尾或修复轮只剩跨 `4` 个章节的 `4` 个散落单元时（如实测 `mx` `4 → 4`），硬性要求同章会把本来能合并成 `1` 人的任务退化回 `4` 个单兵，毫无数学收益。 | 主波次（`mb`、`mw`、`md`、`mr1`、`ms1`）按 `(批, 章, 角色, 层级)` 捆绑；当修复/收尾/讲解轮剩余 **`≤8` 个任务**时自动放宽「同章」约束。 |

---

## 5. Token 经济学与成本/质量实测方案

对归档转录（`brain/*/transcript.jsonl`）的实测揭示了落地前必须盯紧的 Token 权衡：

| 角色 | 实测人数 | 中位模型响应 / 工具调用 | 中位首轮输入 | 中位单包历史增长 (`D`) | 四合一理论额外历史重读 `(1+2+3)kD` |
|---|---:|---:|---:|---:|---:|
| `mb`（简报） | `344` | `11` / `18` | `27.1k` | `59.9k` tokens | `~3.96M` tokens（相对节省 `~81k` 首轮输入） |
| `mw`（填充） | `344` | `12` / `17` | `27.2k` | `59.2k` tokens | `~4.26M` tokens |
| `md`（推导） | `186` | `9` / `14` | `27.3k` | `52.5k` tokens | `~2.84M` tokens |
| `mr`（一轮复核） | `186` | `5` / `9` | `27.3k` | `33.3k` tokens | `~1.00M` tokens |

由于同一会话第 `2..4` 轮的每次工具调用都会重读前几轮保留历史（虽主要命中缓存，但按 `k ≈ 5–12` 次调用仍会放大 `1M–4.3M` cached tokens），**正式推向全书前必须在副本箱（`D:\zt-test\...`）完成两项配对实测**：
1. **`mr`（独立复核）配对试跑：** 在完全相同的 Rudin 复核包（含定理 `3.25` / `15|ab` 与 `15|ak`）上对比 `4` 个单例 `mr` vs. `1` 个分 4 轮波次广播 `mr` 四联包 vs. `1` 个**单轮直审 `≤12` 目标合并包**，记录第 1–4 顺位真实缺陷检出率、`input_tokens`、`cache_read_tokens`、`output_tokens` 与耗时。
2. **`mw`（单元填充）配对试跑：** 在 `concept` 与 `formal` 单元上对比 `4` 个单例 `mw` vs. `1` 个 4 轮 `mw` 四联包，检验第 4 轮的格式/R2/数学忠实度与真实缓存计费对比。
3. *（后续独立优化）* 将 [`context.rs:394`](file:///E:/zet/tools/zt-digest/src/model/context.rs#L394) 在每份 `context.md` 中重复的 `43.9 KB` 全书目录抽成同批只读一次的共享目录文件，消除 `mb` 四联包的 `3 × 43.9 KB` 重复读取。

---

## 6. 最小实施路线与验收清单

1. **阶段 1 — 调度层捆绑实现（`zt_digest_swarm_core.py`、`zt_math_swarm.py`、`SKILL.md`、`worker-briefs.md`）：**
   - 新增无状态 `_pack_job_bundles(jobs, max_bundle=4, ...)` 生成 `*_bundles.json`，同时保持全部 `*_jobs.json` 扁平不变，确保 `progress`、`check-bom`、`models-split --review-jobs` 与恢复逻辑零回归。
   - 更新 `worker-briefs.md` 通用指令，支持按波次轮次接收 `1..N`（`N ≤ 4`）原生包、逐轮切换 `ALLOW` / `output` / `CHECK` 并按 `(work, address, need)` 上报拆分需求。
   - 仅在代码与副本箱验收**同一提交**内同步更新 `docs/agents/zt-math-digest-swarm-job-map.md` 与技能 `references/job-map.md`，并一并修正「至多两轮复核」文档口径（`X6`）。
2. **阶段 2 — 单测与 Rudin 副本箱验收：**
   - 扩充 `test_zt_math_swarm.py` 与 `test_zt_econ_swarm.py`：覆盖 `4` 包分组键（`outer_batch`, `chapter`, `role`, `level`, `round`）、`mr` `≤12` 目标硬上限与超 `12` 目标单兵回退、稀疏尾部（`≤8`）放宽同章、扁平 `progress` / `review-audit` 兼容，以及 `/zt-econ-digest-swarm` 零回归。
   - 在 `D:\zt-test\...` 副本箱跑完 `mr`、`mw` 配对试跑与 Ch. 1–3 Rudin 全流程验收（`math_audit["blocking"] == 0`），公开汇报代理数、Token、磁盘与查错率。
3. **阶段 3 — 独立后续项（不与本次 4× 捆绑耦合）：**
   - 在新副本箱单独评测 `-GroupBy chapter`，并配套修复 `terms.rs:141` 节序与 `context.rs:394` 目录去重。
