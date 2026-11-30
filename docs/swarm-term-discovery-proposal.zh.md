# 提案与设计方案：为 `/zt-econ-digest-swarm` 建立固定范围隔离术语探索与独立合并机制

Owner: Xingtong Chen

| 字段 | 内容 |
|---|---|
| **状态** | 原则上已达成共识——可进入第一阶段实施（`T1`–`T5`）；第二阶段 Rust 校验器上收顺延至下一次 `zt-digest` 常规发布 |
| **日期** | 2026-11-29 |
| **代码基线** | `E:\zet`（`0ddf3b71`）、`zt-digest`、`zt-econ-digest 6.12.13`、`zt-econ-digest-swarm`（`zt_econ_swarm.py`） |
| **实证基线** | 两个已归档真实蜂群批次全部 **27 篇文献**（`21b743bc` 17 篇，2026-11-28；`545cbca8` 10 篇，2026-11-25）对照 `D:\zt-digest` 中 **6 篇 Claude Code 经济学论文基线**，以及线上蜂群公告板与工作节点会话日志（`s1-3`、`s1-4`、`tm-1`） |
| **独立对抗评审** | Astra（`gpt-6.2-astra`，高推理强度，标准档；会话 `01a22a53-1668-7eb3-9436-6f5c4cfec584`）——全部结论已核对源码，并在 §5 逐项裁决（采纳 `A1`–`A9`，驳回过度设计 `R1`–`R4`） |
| **英文版** | [`docs/swarm-term-discovery-proposal.md`](swarm-term-discovery-proposal.md)（共用决策编号 `T1`–`T5`、裁决编号 `A1`–`A9`/`R1`–`R4` 与章节编号 `§0`–`§7`） |
| **关联文档** | [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md)、[`docs/agents/digest-job-map.md`](agents/digest-job-map.md)、[`docs/agents/workflow-principles.md`](agents/workflow-principles.md)、[`docs/post-digest-swarm-internalization-proposal.zh.md`](post-digest-swarm-internalization-proposal.zh.md) |

---

## 0. 执行摘要

**核心判断：** 当前 `/zt-econ-digest-swarm` 第 1 步（术语发现）存在结构性设计缺陷。按完整批次统计，其最终术语密度比 Claude Code 的 `zt-econ-digest` 工作流低 **2.63 倍**；在较长的多段论文上更是低 **3 至 5 倍**。

底层 Rust 引擎（`tools/zt-digest/src/terms.rs` 与 `ledger.rs`）**本来就已经**把每本书按约 30,000 个 UTF-16 字符的连续小节范围切分为探索分段（`explore-01..PP`），并把所有探索结果汇总到独立的合并任务（`merge.md`）。Claude Code 之所以术语发现充分、稳定，是因为它严格做到：**每个发出的探索分段由 1 个独立 DeepSeek 对话单独处理**（与 `cited` 完全隔离），随后由**每书 1 个全新独立对话负责合并**。

而 `/zt-econ-digest-swarm` 在蜂群调度层把这套结构破坏掉了：

1. **按书打包 + 跨阶段混绑：** 协调者把一整本书的全部 `explore-01..0K` 分段（甚至把 2 篇论文绑在一起）**连同** `cited list` 任务全部塞进同一个 `s1-*` 工作节点。真实日志显示，单个节点在一轮内同时读完 4 份 `explore-*.md` 与 `cited` 说明，随后在**单次响应内一次性写出全部 4 份 `explore-*.json`**；另一个节点甚至在一轮内同时写出 2 篇论文的 `terms` 与 2 篇论文的 `cited`。
2. **合并阶段名存实亡（`24/27` 净合并缩减为 0）：** 因为同一个工作节点在单一上下文里读完了一本书的所有分段，它在脑内提前做了去重且对后续分段草率带过，导致跨段零重叠（20 篇多段论文中有 **17 篇** `merged = 0`），把合并阶段变成走过场；同时协调者还把 2–3 本书打包进同一个 `tm-*` 合并节点。
3. **仅看正则线索的漏词陷阱 + 第 1 步门禁漏洞：** `explore-NN.md` 只列出正则提取的候选线索（翻译后的经济学论文往往 0 个加粗词、0–1 条定义句），而共享说明 `dsh-terms-instructions.zh.md` 仍保留着拆分前的旧指令“不要通读全书 / 少查原文”。与此同时，`worker-briefs.md#step1` 要求节点运行 `zt-digest terms` 根本没有生成的 `SELF-CHECK:` 命令；`layer-steps.ps1:730-747` 在 `terms finish` 失败时仍返回 `ok: true` 且将瞬时故障强行归为永久性 `check_failed`；`check-bom --stage all --fix` 可能破坏已冻结的 `terms/out/*.json` 哈希；`cmd_cited` 会把已结清书目返回的 `unit: "unclaimed"` 误判为成功。

### 锁定的重构范围（`T1`–`T5`）

| 编号 | 设计支柱 | 核心内容 | 实施阶段 |
|---|---|---|---|
| **`T1`** | **固定范围隔离探索 + 参考文献解耦** | 将 `#step1` 拆分为三类严格分离的角色：**`#terms-explore`**（**每 1 个发出的约 30k 字符分段 = 1 个独立工作节点**，按每波 ≤`W` 并发滚动调度）、**`#cited-list`**（每节点 1 条 `cited` 任务，绝不与 `terms` 混跑）和 **`#terms-merge`**（**每 1 本书 = 1 个全新上下文合并节点**）。 | 第一阶段 |
| **`T2`** | **发出分段内的扎根通读机制** | 保持 `terms.rs` / `ledger.rs` 切分逻辑不变（零 `plan_data_hash` 破坏）。在 `#terms-explore` 中显式声明“蜂群分段通读覆盖规则”，要求通读所分配的 `sections/sXX..sYY.md`（超大附录分页通读），同时收紧选词与 `avoid` 别名标准以防噪声和 R6 误报。 | 第一阶段 |
| **`T3`** | **独立全新上下文合并与清晰修复边界** | 所有书目（含单段短文）统一走 1 书 1 节点 `#terms-merge`。明确定义“合并规划前”与“合并规划后”的修复边界，杜绝篡改已冻结探索文件哈希。 | 第一阶段 |
| **`T4`** | **按消费者对齐的只读校验器、BOM 冻结保护与准确门禁** | 在 `zt_econ_swarm.py` 新增只读 `terms-check --kind explore\|merge`；保护已冻结的 `terms/out/*.json` 不被 `check-bom --fix` 改写；修复 `layer-steps.ps1:730-747`（`terms` 结束故障分类、故障后再读 gate、`ok: false` 上报）、`cmd_layer`（`gate_complete` 校验）与 `cmd_cited`（`settled`/`unclaimed` 及 `cited precheck` 退出码 0 陷阱）。 | 第一阶段*（第二阶段可选：上收至 Rust + 修复 `terms.rs:440` `\|` 字符显示）* |
| **`T5`** | **确定性波次切片清单、文档同步与双臂对照试点** | `zt_econ_swarm.py` 新增 `--slices-out` 切片清单；同步更新 `SKILL.md`、`worker-briefs.md` 与两份作业地图；在独立副本盒上对 2 篇论文执行双臂对照试点。 | 第一阶段 |

---

## 1. 问题陈述与线上实证证据

### 1.1 全批次定量对照：Claude Code vs. `/zt-econ-digest-swarm`

直接读取各书 `terms/completion.json` 的最终术语数，并汇总 `sections/s*.md` 解码后的 UTF-16 字符总长度，覆盖两个已保存蜂群批次全部 **27 篇文献**（`21b743bc` 与 `545cbca8`）以及 `D:\zt-digest` 中 **6 篇 Claude Code 经济学论文基线**：

| 样本组 | 文献数 | 最终术语总数 | 正文 UTF-16 字符总数 | 每千字最终术语数 |
|---|---:|---:|---:|---:|
| **6 篇 Claude Code 经济学基线**（`liu2026managing`、`haeckl2026dont`、`goldsmithpinkham2020bartik-empirical-vi`、`dell2010persistent`、`acemoglu2001colonial`、`brandimarti2026reorganizing`） | 6 | 608 | 394,376 | **1.542** |
| **蜂群批次 `21b743bc`**（全部 17 篇，2026-11-28） | 17 | 387 | 764,379 | **0.506** |
| **蜂群批次 `545cbca8`**（全部 10 篇，2026-11-25） | 10 | 390 | 558,610 | **0.698** |
| **两批蜂群合计** | 27 | 777 | 1,322,989 | **0.587**（**低 2.63 倍**） |

代表性单篇对照（另行注明 `levine2017smart` 与 `chatterjee2012spinoffs` 属于独立 IOF10 批次，不在 `21b743bc`/`545cbca8` 内）：

| 文献 | 引擎 / 批次 | UTF-16 字符数 | 探索分段数 | 各段提议行数（`explore-01..K`） | 探索总行数 | 最终术语数 | 每千字术语数 | 合并净缩减行数 |
|---|---|---:|---:|---|---:|---:|---:|---:|
| `liu2026managing` | Claude Code | 144,683 | 6 | — | 196 | **158** | 1.09 | 38 |
| `haeckl2026dont` | Claude Code | 72,560 | 4 | `51, 35, 51, 19` | 156 | **135** | 1.86 | 21 |
| `goldsmithpinkham2020bartik-empirical-vi` | Claude Code | 59,101 | 3 | `59, 64, 15` | 138 | **105** | 1.78 | 33 |
| `acemoglu2001colonial` | Claude Code | 34,837 | 2 | `48, 30` | 78 | **75** | 2.15 | 3 |
| `brandimarti2026reorganizing` | Claude Code | 29,580 | 1 | `60` | 60 | **59** | 1.99 | 1 |
| `akcigit2010growth` | 蜂群 `21b743bc` | 142,420 | 4 | `13, 9, 8, 4` *（段长 28.4k, 24.5k, 28.6k, 60.8k）* | 34 | **34** | **0.24** | **0** |
| `bell2019inventor` | 蜂群 `21b743bc` | 90,736 | 4 | `14, 9, 4, 1` *（段长 25.6k, 10.6k, 49.1k, 5.4k）* | 28 | **28** | **0.31** | **0** |
| `gompers2005entrepreneurial` | 蜂群 `21b743bc` | 57,424 | 3 | `18, 6, 3` *（段长 26.2k, 29.9k, 1.4k）* | 27 | **27** | **0.47** | **0** |
| `fallick2006jobhopping` | 蜂群 `21b743bc` | 25,340 | 1 | `13` | 13 | **13** | **0.51** | **0** |
| `evans1989estimated` | 蜂群 `21b743bc` | 21,554 | 1 | `8` | 8 | **8** | **0.37** | **0** |
| `levine2017smart` | 蜂群（IOF10） | 66,212 | 3 | — | 27 | **26** | **0.39** | 1 |
| `chatterjee2012spinoffs` | 蜂群（IOF10） | 61,770 | 3 | — | 21 | **21** | **0.34** | **0** |

> **实证口径说明：** 每千字术语密度比较的是不同论文与不同执行模型，不直接等同于标准召回率；分段原始行数也受段长影响（例如 `gompers2005entrepreneurial` 第 3 段仅有 1,367 字符，但第 2 段在*更长*的 29,858 字符上却从 18 行跌到 6 行）。最具决定性的结构证据是：**27 篇蜂群文献中有 24 篇（20 篇多段文献中有 17 篇）出现合并“净缩减为 0”**，而其直接成因由下述真实会话日志完全证实。

### 1.2 真实蜂群会话日志中的调度塌缩证据

取自 `21b743bc/.system_generated/swarm/board.jsonl` 与对应工作节点 `transcript.jsonl`：

1. **按书打包 + 跨阶段混绑（`board.jsonl:11`）：**
   - `@s1-2`：`bell2019inventor (4 terms + 1 cited)`
   - `@s1-3`：`akcigit2010growth (4 terms + 2 cited)`
   - `@s1-4`：`chesbrough2002role, evans1989estimated (2 terms + 2 cited)`
   - `@tm-1..6`（`board.jsonl:24`）：每个合并节点都被打包了 2–3 篇不相关论文（如 `@tm-1` 同时合并 `aghion1990creative`、`bell2019inventor`、`akcigit2010growth`）。
2. **多段探索在单一轮次内被压缩倾倒：**
   - `s1-3`（`f788a0c4`，`akcigit2010growth`，14.2 万字）在**同一轮**内用 `read_file` 同时打开 `instructions.md`、`dsh-cited-read-instructions.zh.md` 及**全部 4 份 `explore-01..04.md`**，随后在**同一轮**内并发写入**全部 4 份 `explore-01..04.json`** 并直接开始读取 `part-r01-1.md`（参考文献）。
   - `s1-4`（`27f1fdff`）在一轮内同时读入 2 篇论文的 `explore-01.md` 与 2 篇论文的 `part-r01-1.md`，并在一轮内一次性写出全部 4 份 JSON 文件。
3. **直接违背“执行器任务范围不变”核心原则（`SKILL.md:31-40`）：**
   - 单节点任务量随文献长度线性膨胀（`akcigit2010growth` 为 4 倍；若遇到 `atkinson2015lectures` 61.5 万字则膨胀为 22 倍、`kennedy2025land` 83 万字则膨胀为 33 倍），还同时混杂不同阶段（`terms` + `cited`）与不同书目。

---

## 2. 参考架构：Claude Code（`zt-econ-digest`）如何执行术语发现

直接审计自 `tools/zt-digest/src/terms.rs`、`tools/zt-digest/src/ledger.rs:16117-16915`、`scripts/book-digest/layer-steps.ps1`、`scripts/book-digest/workflow/modules/zt-book-terms.js` 及 `scripts/book-digest/workflow/modules/zt-digest-lib.js`：

1. **阶段彻底隔离：** `zt-book-terms`（v9）与 `zt-cited-cards`（v9）是 DAG 中完全独立的模块，`terms` 任务从不与 `cited` 共享 DeepSeek 会话。
2. **确定性分段规划（`terms.rs:357-409`、`ledger.rs:16205-16313`）：**
   - `layer-steps.ps1 -Layer terms -Step start` 认领 `terms/book@1` 并运行 `zt-digest terms -Step plan -Staging <out> -Token <token>`。
   - `terms::split_parts` 按阅读顺序将完整的 `sections/s*.md` 文件打包为目标约 `-ExploreChars 30000` 个 UTF-16 字符的分段（软目标：若单个小节超过 30,000 字符，则保持整节独立成段而不拦腰截断）。
   - `ledger::terms_job_parts`（`ledger.rs:16125`）对每个 `candidate_count > 0` 的分段发出 1 条探索作业（`terms-explore-NN`），生成冻结提示 `terms/claim-<token>/explore-NN.md`（全书小节标题、本段范围、本段候选线索：括号原文 `glossed`、段内出现 ≥4 次的高频词组 Top 80、加粗词 `bold`、定义句 `defs`，以及指向 `terms/out/explore-NN.json` 的 JSON 绑定模板）。
3. **严格 1 发出分段 = 1 独立对话（`zt-book-terms.js:34`、`zt-digest-lib.js:551`）：**
   - Haiku 管理员虽然每批领取最多 8 条作业，但会对每条作业**分别调用一次 `deepseek_run`**。探索代理 `k` 永远看不到兄弟分段或其他书目，每个约 30k 字符的范围都享有完整的独立推理配额。
4. **确定性汇总 + 全新独立合并（`ledger.rs:16324-16447`）：**
   - `layer-steps.ps1 -Layer terms -Step apply` 运行 `zt-digest terms -Step merge -Staging <out> -Token <token>`。
   - `terms_merge` 逐一核验每份探索答案（文件存在、≤16 MiB、合法 UTF-8 JSON 且经 `canon::parse_json` 拒绝重复键、精确绑定 `unit`/`token`/`input_hash`/`part`），将每份探索答案的原始字节 SHA-256 冻结写入 `terms/claim-<token>/merge.json`，通过 `terms::merge_text` 按忽略大小写的 `term` 归并生成 `merge.md`，并发出 **1 条独立合并作业（`terms-merge`）**，由全新 DeepSeek 对话写出 `terms/out/terms.json`。
5. **确定性入库与门禁（`ledger.rs:16548-16848`）：**
   - `layer-steps.ps1 -Layer terms -Step finish` 运行 `zt-digest terms -Step apply -Staging <out> -Token <token> -Apply`。
   - `terms_apply` 复核已冻结的探索文件哈希，检查最终信封（`disposition: "terms"`、非空 `terms`、精确 6 个顶层字段）及 `claimed_table` 规则（精确 4 个行字段、非空 `term`/`meaning`/`section`、无非法字符、忽略大小写 `term` 唯一、`avoid` 不得包含其他入选术语、遵循冻结正值 `MaxTerms`），通过 `zt-check` 预演归档写入，落盘 `<staging>/terms.md` 并创建 `术语表` 术语卡（`<key>/1|a`），校验已落盘卡片后将 `terms/book@1` 置为 `done`。

---

## 3. 重构后的 `/zt-econ-digest-swarm` 第 1 步架构与详细设计（`T1`–`T5`）

### 3.1 重构前后对比架构图

```mermaid
flowchart LR
    subgraph BEFORE["现状：/zt-econ-digest-swarm 第 1 步（存在缺陷）"]
        B0["layer terms start + cited list"] --> B1["s1-k 节点：1-2 整本书\n全部 explore-01..0K + 全部 cited\n挤入单一上下文 -> 单轮草率输出"]
        B1 --> B2["layer terms apply\n（24/27 书净合并缩减为 0）"]
        B2 --> B3["tm-m 节点：2-3 本书混并\n单一上下文 -> 走过场盖章"]
        B3 --> B4["layer terms finish\n（过期 gate，失败仍报 ok:true）"]
    end

    subgraph AFTER["新架构：固定范围隔离探索 + 独立合并（T1-T5）"]
        A0["layer terms start --slices-out"] --> A1["波次 1..W：#terms-explore (te-*)\n严格 1 发出约 30k 分段 / 节点\n通读所分配的 sections/sXX..sYY.md"]
        A0c["cited list（独立触发）"] --> A1c["#cited-list (cl-*)\n严格 1 条 cited 作业 / 节点\n核验末行打印 faults: 0"]
        A1 --> A2["terms-check --kind explore\n（合并前可在同 token 内精准修复）"]
        A2 --> A3["layer terms apply --slices-out\n（冻结所有探索文件 SHA-256）"]
        A3 --> A4["波次 1..M：#terms-merge (tm-*)\n严格 1 书 / 全新上下文节点\n去重 + 合并 avoid + 最早定义节"]
        A4 --> A5["terms-check --kind merge\n（仅修复 terms.json）"]
        A5 --> A6["layer terms finish（已修复）\n断言 ok==true 且 gate_complete==true"]
        A1c --> A6c["cited list-finish\n（跳过已 settled 书；断言 unit==done）"]
    end
```

### 3.2 `T1` — 严格角色分离与波次调度规则

废除混杂的 `#step1`，拆分为三类职责单一、范围恒定的工作角色：

| 子阶段 | 简报模板与命名 | 单节点恒定任务范围（不随书长/批量膨胀） | 严格禁止 | 并发与波次规则 |
|---|---|---|---|---|
| **第 1a-1 步：术语探索** | `#terms-explore`（`te-1..N`） | **严格 1 条发出的探索作业**（`terms-explore-NN`，目标约 30k 字符，仅限 1 本书） | 同书 ≥2 段；跨 ≥2 本书；混入 `cited` 或 `terms-merge` | 按每波 ≤`W` 并发（默认 `W = 12`）顺序推进，前一波全部结清并 `kill` 后再启动下一波 |
| **第 1a-2 步：参考文献读表** | `#cited-list`（`cl-1..M`） | **严格 1 条 `cited` 作业条目**（含其有序 `then` 子段，最多 4 × 60 行） | 与 `terms` 混跑；单节点跨 ≥2 本书 | 独立节点池（可与 `te-*` 并行占独立槽位，或独立波次执行） |
| **第 1b 步：术语合并** | `#terms-merge`（`tm-1..K`） | **严格 1 本书的 `terms-merge` 作业**（全新上下文） | 复用任何 `te-*` 节点；单节点合并 ≥2 本书 | 批量 >`W` 本书时按每波 ≤`W` 滚动执行 |

**不同规模下的调度示例（`W = 12`）：**
- 1 篇短论文（1 个发出分段）：1 个 `te-1` → 1 个 `tm-1`。
- `akcigit2010growth`（14.2 万字，4 个发出分段）：4 个并行 `te-1..4`（各 1 段）→ 1 个 `tm-1`。
- 17 篇论文批次（32 个发出分段）：3 个短波次（`12 + 12 + 8` 个 `te-*`，总耗时约 4–6 分钟）→ 2 个合并波次（`12 + 5` 个 `tm-*`）。
- 60 万字专著（`atkinson2015lectures`，22 个发出分段）：2 个波次（`12 + 10` 个 `te-*`）→ 1 个 `tm-1`。

### 3.3 `T2` — 发出分段内的扎根通读规则

- **明确范围边界（保持 Rust 契约零扰动）：** 第一阶段调度 `zt-digest terms -Step plan` 发出的每一个探索分段（`ledger::terms_job_parts`）。保持 `terms.rs` 的 `split_parts`（`ExploreChars = 30000`，整节不拆）与 `dsh-terms-instructions.zh.md` 原样不变，确保 `plan_data_hash`、`prompt_contract == 2` 与 Claude Code 工作流零回归。
- **显式覆盖旧版全书指令冲突：** 由于 `dsh-terms-instructions.zh.md:7,19,21` 仍写着“不要通读全书 / 少查原文”，`#terms-explore` 简报必须显式覆盖该阅读启发式，同时完整保留所有选词、`avoid`、`meaning`、`section` 与 JSON 绑定规则：
  1. 明确将 `ExploreChars = 30000` 表述为**打包目标**而非硬上限（单节超长时保持整节完整，如 `akcigit2010growth/s30.md` = 60,846 字符、`bell2019inventor/s15.md` = 49,141 字符）。切片清单直接向节点提供准确的 `sections` 列表与 `char_count`。
  2. 通读分配范围内的每一份 `sections/sXX.md..sYY.md`；当超大附录超过 `read_file` 单次 800 行 / 46 KB 窗口时，使用 `StartLine`/`EndLine` 分页通读，确保正文、定义与表注不被截断（纯数字表格行可快速略读）。
  3. **收紧选词与 `avoid` 规范：** 仅提取**本书赋予专门含义的概念**（模型名称、核心机制、作者自造/定义的概念、关键已定义变量/估计量/计量设计、制度或核心样本构念）；不选普通日常词，也不把缺乏专门含义的裸变量标签塞入术语表。`avoid` **仅**填写同一概念的别名或异译（绝不放入含义不同的概念、术语本身的子串或其他入选术语；拿不准时留空 `[]`，避免下游 R6 误报）。

### 3.4 `T3` — 全新上下文独立合并与合并前/后修复边界

- **单一结构，不设特例（`workflow-principles.md`）：** 每本书（包括单段短文）统一执行 `layer terms apply` → 1 书 1 节点 `#terms-merge` → `layer terms finish`。单段论文经由独立合并节点可获得二次规范化与 `avoid` 冲突质检，同时无条件满足 `ledger.rs:16573`。
- **超长专著监控阈值：** 1 书 1 合并节点在 Claude Code 中已稳定处理至 785–915 条最终术语（`kennedy2025land`、`scheiner2022baghdad`）。第一阶段**不**预先构建多层树状合并；将约 800–1,000 行候选作为实测监控假设，记录输入大小、耗时与输出完整性。
- **严格的合并前 / 合并后修复边界（防止冻结哈希失效）：**

| 阶段 | 允许修改的文件 | 缺失或非法文件的修复流程 | 严格禁止 |
|---|---|---|---|
| **合并规划前**（书目 `K` 的 `layer terms apply` 尚未成功前） | `terms/out/explore-NN.json` | 1. 确认失败节点已被 `kill`。<br>2. 在**同一有效 token** 下仅为缺失/非法分段重派替换 `#terms-explore` 节点。<br>3. 通过 `terms-check --kind explore` 后重跑 `layer terms apply --keys K`（`terms_merge` 失败不会给单元记 fault）。 | **绝不**为单个缺失分段重跑 `layer terms start`——`start` 会释放认领并递增 `token`，导致所有兄弟探索文件的绑定全部失效。 |
| **合并规划后**（`layer terms apply` 已成功写出 `merge.json`） | **仅限** `terms/out/terms.json` | 1. 确认失败合并节点已被 `kill`。<br>2. 复用已冻结的 `merge.md` 为书目 `K` 重派 `#terms-merge`。<br>3. 通过 `terms-check --kind merge` 后重跑 `layer terms finish --keys K`。 | **绝不**在 `merge.json` 生成后编辑、重写或剥离任何 `explore-NN.json` 的 BOM——`terms_apply` 会复核其冻结 SHA-256（`ledger.rs:16579`）。 |

### 3.5 `T4` — 引擎、校验器与门禁详细规格

#### 3.5.1 `zt_econ_swarm.py terms-check`（两套按消费者对齐的只读校验器）

命令格式：
```powershell
& $PY $ENG terms-check --kind explore --staging "<Staging>" --file "<explore-NN.json>" --part <N>
& $PY $ENG terms-check --kind merge   --staging "<Staging>" --file "<terms.json>"
```

- **公共只读契约：**
  - 不改写任何文件，不写 `ledger.sqlite3`，不续租/不写心跳。
  - 读取当前活跃的 `terms/claim-<token>/job.json`（优先从 `layer-steps/terms/units.json` 取 `token`，回退至最新 `terms/claim-*/job.json`），对 Windows `\\?\` 扩展路径做规范路径比对（比对时剥离 `\\?\` 并取真实路径，同时保留原始定位字符串）。
  - 统一校验：文件存在、字节数 ≤ `16 MiB`、合法 UTF-8、**无 UTF-8 BOM（`EF BB BF`）**、合法 JSON 且**拒绝重复键**（通过 `object_pairs_hook` 对齐 `canon::parse_json`，`canon.rs:267`）。
  - 每条故障输出一行诊断，末行固定打印 `faults: <N>`；当且仅当 `N == 0` 时退出码为 `0`，否则返回 `1`。

- **`--kind explore` 规则（对齐 `ledger.rs:16360` `terms_merge` 与 `dsh-terms-instructions.zh.md`）：**
  1. 规范路径匹配 `job["explore"]` 中 `part == N` 的 `answer`。
  2. 顶层精确字段 `{"schema_version", "unit", "token", "input_hash", "part", "terms"}`，且 `schema_version == 1`、`unit == "terms/book@1"`、`token == job["token"]`、`input_hash == job["input_hash"]`、`part == N`。
  3. `terms` 为 JSON 数组（单段允许为空 `[]`；**不施加 `max_terms` 上限**，避免在合并前截断候选）。
  4. 每行对象精确包含 `{"term", "avoid", "meaning", "section"}`：
     - `term`、`meaning`、`section` 去除首尾空白后非空；不含 `` ` ``、`\n`、`\r`、`\t`；`term` 不含 `|`。
     - `avoid` 为字符串数组；非空元素不含 `|`、`` ` ``、`、`、`\n`、`\r`、`\t`，不等于自身 `term`（忽略大小写），不是自身 `term` 的子串，也不与段内其他 `term` 冲突（忽略大小写）。
     - 段内 `term` 忽略大小写唯一。
     - `meaning` 不超过 30 字且不含分号（`；`/`;`）。

- **`--kind merge` 规则（对齐 `ledger.rs:16584` `terms_apply` 与 `terms.rs:548` `claimed_table`）：**
  1. 规范路径匹配 `job["answer"]`（`<Staging>/terms/out/terms.json`）。
  2. 顶层精确字段 `{"schema_version", "unit", "token", "input_hash", "disposition", "terms"}`，绑定字段一致，`disposition == "terms"`，且 `terms` **非空**（`len >= 1`）。
  3. 若冻结参数 `job["inputs"]["parameters"]["max_terms"] > 0`，要求 `len(terms) <= max_terms`。
  4. 行字段、非法字符、忽略大小写 `term` 唯一性、跨行 `avoid` 碰撞（`avoid` 不得命名表内另一术语或自身子串）及 `meaning`（≤30 字、无分号）均与 `claimed_table` 严格一致。

- **批量前置守卫：** 支持 `--batch-check --manifest <batch.json> --kind explore|merge`，供协调者在 `layer terms apply` 前一次性验证所有探索文件齐全、全绿且每书并集非空，在 `layer terms finish` 前验证所有 `terms.json` 全绿。

#### 3.5.2 `zt_econ_swarm.py` `--slices-out` 波次切片清单格式

```powershell
& $PY $ENG layer --manifest '<SCRATCH>/batch.json' terms start --jobs-out '<SCRATCH>/step1_terms_explore.json' --slices-out '<SCRATCH>/step1_terms_explore_slices.json' --max-concurrent 12
& $PY $ENG layer --manifest '<SCRATCH>/batch.json' terms apply --jobs-out '<SCRATCH>/step1_terms_merge.json' --slices-out '<SCRATCH>/step1_terms_merge_slices.json' --max-concurrent 12
```

- 原有扁平 `--jobs-out` 保持不变，兼容 `progress` 等下游命令。
- `--slices-out` 仅**只读**解析 `terms/claim-<token>/job.json`（及 `merge.json`），不修改任何账本冻结文件，输出预分波次的 1-切片清单：

```json
{
  "stage": "terms-explore",
  "max_concurrent": 12,
  "total_slices": 32,
  "waves": [
    {
      "wave": 1,
      "slices": [
        {
          "worker": "te-1",
          "book": "akcigit2010growth",
          "staging": "D:/zt-digest/akcigit2010growth",
          "id": "terms-explore-01",
          "unit": "terms/book@1",
          "token": 1,
          "part": 1,
          "emitted_parts": 4,
          "physical_parts": 4,
          "sections": ["s01.md", "s02.md", "...", "s13.md"],
          "char_count": 28438,
          "files": [".../instructions.md", ".../explore-01.md"],
          "output": ".../terms/out/explore-01.json",
          "check_cmd": "C:/Users/chenx/AppData/Local/Python/bin/python3.exe C:/Users/chenx/.gemini/config/skills/zt-econ-digest-swarm/scripts/zt_econ_swarm.py terms-check --kind explore --staging \"D:/zt-digest/akcigit2010growth\" --file \"D:/zt-digest/akcigit2010growth/terms/out/explore-01.json\" --part 1"
        }
      ]
    }
  ]
}
```

- **`cmd_layer` 完整性校验：** 当 `j.get("jobs", 0) > 0` 时，若 `j["file"]` 缺失或 `len(jlist) != int(j["jobs"])` 立即 fail-closed 报错，杜绝静默漏单。

#### 3.5.3 `cmd_check_bom` 冻结文件保护（`zt_econ_swarm.py:963-1001`）

- 在 `patterns` 与 CLI `--stage` 选项中增加 `terms`（`terms/out/*.json`）。
- 由于 `canon::parse_json`（`canon.rs:259`）允许单个前导 BOM 而 `json_artifact` 哈希原始字节，执行 `--fix`（包括 `--stage all --fix`）时，凡书目存在 `terms/claim-*/merge.json` 或 `terms/completion.json`，均将 `terms/out/*.json` 视为**不可变冻结文件**（只报告、拒绝原地剥离 BOM，与 `plan.json`/`context.md` 的保护逻辑一致）。

#### 3.5.4 `scripts/book-digest/layer-steps.ps1:730-747`（`terms` 结束分支修复）

当前 4 处缺陷：
1. `$gate = Gate` 在 `Fail-Unit` **之前**读取，返回过期门禁。
2. `Fail-Unit $u $cause 'check_failed'` 硬编码 `'check_failed'`，把 `read_view_changed`、编辑锁争用、传输中断等可重试故障强行打成永久 `failed`（`ledger.rs:20165`）。
3. 即使 `terms -Step apply` 失败仍回复 `ok = $true`。
4. 当 `terms -Step apply` 落库后回复截断/不可读时，未通过 `Unit-States` 对账就直接判失败。

精准替换逻辑：
```powershell
if ($Layer -eq 'terms') {
    $u = $units[0]
    $a = Run @('terms', '-Step', 'apply', '-Staging', $Out, '-Token', "$($u.token)", '-Apply')
    $aLock = Batch-LockRefusal $a
    if ($aLock) {
        $gate = Gate
        Fail-PlanningStop 'apply' $aLock @{ mid = $mid; gate = $gate; refusal = $aLock.refusal }
        break
    }
    if ($a.json -and ($a.json.ok -eq $true -or $a.json.state -eq 'done')) {
        $results += @{ unit = $u.id; status = 'done'; terms = [int]$a.json.terms; card = "$($a.json.card)" }
        $gate = Gate
        Reply (@{ ok = $true; layer = 'terms' } + (Results-Line $results) + @{ terms = [int]$a.json.terms; with_avoid = [int]$a.json.with_avoid; card = "$($a.json.card)" } + (Gate-Fields $gate)) @{ results = $results; mid = $mid; report = $a.json; gate = $gate }
    }
    # 回复不可读时先向账本对账，防止提交后因丢包被误判失败
    if (-not $a.json) {
        $said = @(Unit-States $u.id) | Select-Object -First 1
        if ($said -and ($said.state -eq 'done' -or $said.state -eq 'noop')) {
            $results += @{ unit = $u.id; status = 'done'; from = 'ledger' }
            $gate = Gate
            Reply (@{ ok = $true; layer = 'terms' } + (Results-Line $results) + (Gate-Fields $gate)) @{ results = $results; mid = $mid; report = $a.json; gate = $gate }
        }
    }
    $cause = if ($a.json -and $a.json.error) { "$($a.json.error)" } else { Tail $a.tail }
    # 不硬编码 'check_failed'，交由账本区分瞬时故障（可重试）与内容故障
    $status = Fail-Unit $u $cause
    $results += @{ unit = $u.id; status = $status; cause = (Tail $cause) }
    $gate = Gate
    Fail 'terms apply' $cause @{ results = $results; mid = $mid; report = $a.json; gate = $gate } (Results-Line $results)
}
```
- **兼容 Claude Code（`zt-digest-lib.js:655`）：** `layerRun` 本身在 `!finished.ok` 分支记录 `finished.error`，改为 `Fail` 后可立即暴露真实失败原因而非静默掩盖。
- **`zt_econ_swarm.py cmd_layer`：** 对启用层的 `finish`（特别是 `terms finish`）同时断言 `j.get("ok") is True and j.get("gate_complete") is True`（对被排除/禁用层保持精确区分，不误报）。

#### 3.5.5 `zt_econ_swarm.py cmd_cited` 假成功修复（`zt_econ_swarm.py:1105-1133`）

- 在 `cited list` 时记录每本书的 `settled: bool(j.get("settled"))`。
- 在 `cited list-finish` 时跳过已 `settled == True` 的书目；对其余实际执行 `list-finish` 的书目严格要求 `j.get("ok") is True and j.get("unit") == "done"`，明确拒绝 `unit == "unclaimed"`。

---

## 4. 工作节点简报模板（直接替换 `references/worker-briefs.md` 中的 `#step1`）

### 4.1 `#terms-explore`（第 1a-1 步——每节点 1 个发出约 30k 字符分段）

```text
You are a ZT Econ Digest Step 1a-1 Terms Explorer running on Gemini 4 Hydrogen (High).
You own EXACTLY ONE fixed literature range from ONE book (listed in your slice below).
Do NOT touch any other part, any other book, or any `cited` job.

EXACT PROCEDURE:
1. Read `C:\Users\chenx\.claude\skills\asd-ste100-zh\SKILL.md`, the book's `instructions.md`, and your assigned `explore-NN.md` ONCE.
2. SWARM RANGE-READING OVERRIDE:
   - Your slice covers ONLY the assigned section files (`sections/sXX.md`..`sYY.md`, exact `char_count` listed in your slice).
   - Ignore the whole-book "不要通读全书 / 少查原文" shortcut in `instructions.md`. Read EVERY section file in your assigned range completely using `read_file` (if a long appendix section exceeds the reader window, page through with `StartLine`/`EndLine`; skim pure numeric table rows while reading all prose, definitions, and table notes).
   - Keep EVERY selection, `avoid`, `meaning`, `section`, and JSON binding rule in `instructions.md` intact:
     * Extract specialized concepts with dedicated meaning in the work (model names, core mechanisms, author-defined terms, key defined variables/estimators/econometric designs, institutional/sample constructs). Do NOT extract generic everyday words or bare variable labels without specialized meaning.
     * Put a word in `avoid` ONLY if it is a true alias or alternate translation of the EXACT SAME concept (never a distinct concept, never a substring of `term`, never another selected `term`; leave `avoid: []` when unsure).
     * Keep `meaning` concise (<= 30 Chinese chars, ASD-STE100-zh, no semicolons) and record the earliest defining/introducing `section` in your slice.
     * Extract independently for your range — do not guess what other slices will propose and do not artificially cap the count.
3. Write UTF-8 JSON (NO BOM via `write_file`) to the exact `output` path in your slice, preserving every binding field (`schema_version`, `unit`, `token`, `input_hash`, `part`).
4. Run the exact `check_cmd` (`zt_econ_swarm.py terms-check --kind explore ...`) until the final line prints `faults: 0` (exit 0), up to 3 fix attempts.
5. Do NOT run `apply` or `finish`.
6. Post `@coordinator [done] <book> part=<P>/<E>: terms=<T>, faults=0`.
```

### 4.2 `#cited-list`（第 1a-2 步——每节点 1 条参考文献作业，与术语彻底解耦）

```text
You are a ZT Econ Digest Step 1a-2 Cited List Reader running on Gemini 4 Hydrogen (High).
You own EXACTLY ONE `cited` job entry (and its ordered `then` parts) from ONE book.
Do NOT touch any `terms` job or any other book.

EXACT PROCEDURE:
1. Read `C:\Users\chenx\.claude\skills\asd-ste100-zh\SKILL.md` and `dsh-cited-read-instructions.zh.md` ONCE.
2. Process your main part file and EVERY item in its `then` array ONE PART AT A TIME, IN ORDER:
   a. Read the part `.md` file completely.
   b. Write UTF-8 JSON (NO BOM via `write_file`) to the exact output path named in that part file.
   c. Run that part's exact `SELF-CHECK:` (`zt-digest cited -Step precheck ...`). CRITICAL: `cited precheck` exits 0 even when faults exist — you MUST verify the final printed line is literally `faults: 0` (up to 3 fix attempts).
3. Do NOT run `list-finish`.
4. Post `@coordinator [done] cited-list <book> <job_id>: parts=<P>, all faults=0`.
```

### 4.3 `#terms-merge`（第 1b 步——每节点 1 本书，全新独立上下文）

```text
You are a FRESH-CONTEXT ZT Econ Digest Step 1b Terms Merger running on Gemini 4 Hydrogen (High).
You own EXACTLY ONE book's `terms-merge` job (listed in your slice below).
Do NOT touch any other book and NEVER edit any `terms/out/explore-*.json` file (their SHA-256 hashes are frozen).

EXACT PROCEDURE:
1. Read `C:\Users\chenx\.claude\skills\asd-ste100-zh\SKILL.md`, `merge-instructions.md`, and `merge.md` completely.
2. Merge all explorer rows into one clean book term table:
   - Collapse exact duplicates and same-concept synonyms into one canonical `term` (using the book's defining/most common translation), placing rejected same-concept aliases in `avoid`.
   - Keep genuinely distinct concepts separate (never put a distinct concept into `avoid`). Verify no `avoid` word names another selected `term` or is a substring of its own `term`.
   - Use targeted `Select-String` in `sections/` ONLY when genuinely uncertain whether two candidates are the same concept or which spelling the book defines.
   - Pick the earliest defining `section` across proposals; write concise `meaning` (<= 30 Chinese chars, ASD-STE100-zh, no semicolons).
   - Remove ordinary everyday words or accidental non-terms, but NEVER drop genuine domain terms just to make the table shorter.
3. Write UTF-8 JSON (NO BOM via `write_file`) to `<Staging>\terms\out\terms.json`, preserving all binding fields (`schema_version`, `unit`, `token`, `input_hash`, `disposition: "terms"`).
4. Run the exact `check_cmd` (`zt_econ_swarm.py terms-check --kind merge ...`) until the final line prints `faults: 0` (exit 0), up to 3 fix attempts.
5. Do NOT run `layer-steps.ps1 -Step finish`.
6. Post `@coordinator [done] terms-merge <book>: terms=<T>, with_avoid=<A>, merged=<M>, faults=0`.
```

---

## 5. Astra（`gpt-6.2-astra`，高强度）独立评审与工程裁决

Astra 独立审计了 `E:\zet`（`0ddf3b71`）、`zt_econ_swarm.py`、`SKILL.md`、`worker-briefs.md`、两个线上批次清单及已落盘 `terms/` 产物（`ASTRA_SESSION=01a22a53-1668-7eb3-9436-6f5c4cfec584`）。每条意见均已对照源码核实，裁决如下。

### 5.1 采纳的缺陷与契约修正（`A1`–`A9`）

| 编号 | Astra 指出的问题 | 源码核实 | 已并入的设计 |
|---|---|---|---|
| **A1** | 27 篇全批次聚合密度差为 **2.63 倍**（`0.587` vs. `1.542/千字`），`24/27`（多段 `17/20`）净缩减为 0；`levine2017smart` 与 `chatterjee2012spinoffs` 不在 `21b743bc`/`545cbca8` 内；Gompers 第 3 段仅 1,367 字符。 | 已核对清单与 `completion.json`。 | 修正 §1.1 全量统计口径与归属说明。 |
| **A2** | `terms_job_parts` 会过滤 `candidate_count == 0` 的分段（`ledger.rs:16125`），因此现行账本契约下调度的是“已发出分段”而非所有物理分段。 | 已核实 `ledger.rs:16133`。 | `T1`/`T2` 明确限定为所有**已发出分段**，并在切片清单中区分 `emitted_parts` 与 `physical_parts`。 |
| **A3** | 探索（`terms_merge`）与合并（`terms_apply`）的校验契约**不同**（探索允许 `[]` 且不受 `max_terms` 限制；合并要求严格信封、`disposition: "terms"`、非空、`claimed_table` + `max_terms`）。 | 已核实 `ledger.rs:16360, 16584`、`terms.rs:548`。 | `terms-check` 拆为 `--kind explore` 与 `--kind merge` 两套消费者对齐校验器（§3.5.1）。 |
| **A4** | `canon::parse_json` 已容忍单个前导 BOM 并拒绝重复键（`canon.rs:259`），而 `json_artifact` 哈希原始字节——`check-bom --stage all --fix` 会破坏已冻结的 `terms/out/*.json` 哈希。 | 已核实 `canon.rs:259`、`zt_econ_swarm.py:985`。 | `check-bom --stage terms` 设为只报不改；一旦存在 `merge.json` 或 `completion.json`，`--fix` 拒绝修改 `terms/out/*.json`（§3.5.3）。 |
| **A5** | `dsh-terms-instructions.zh.md:7,19,21` 与通读分段冲突，且修改 `claimed_parts` JSON 会破坏 `plan_data_hash`（`ledger.rs:16119`）。 | 已核实 `ledger.rs:16119` 与说明原文。 | 在 `#terms-explore` 显式声明通读覆盖规则（§4.1）；`char_count`/`sections` 仅在 Python `--slices-out` 只读计算（§3.5.2）。 |
| **A6** | `layer-steps.ps1:730-747` 硬编码 `'check_failed'`（将瞬时错误打成永久失败）、读取过期 `$gate` 且失败仍返回 `ok: true`；`cmd_layer` 未检查 `gate_complete`。 | 已核实 `layer-steps.ps1:730-747`。 | 给出 `layer-steps.ps1` 精准补丁 + `Unit-States` 对账 + 启用层 `gate_complete` 校验（§3.5.4）。 |
| **A7** | 合并规划前可在同一 token 内修复单份 `explore-NN.json`，合并规划后探索文件哈希已冻结不可动。 | 已核实 `ledger.rs:16369, 16579`。 | 在 §3.4 固化合并前/后修复边界表。 |
| **A8** | `zt-digest cited -Step precheck` 在存在故障时仍返回退出码 `0`（`cited.rs:788`）；`cited list -SkipDone` 后盲调 `list-finish` 会返回 `unit: "unclaimed"` 并被 `cmd_cited` 误判成功。 | 已核实 `cited.rs:788`、`zt_econ_swarm.py:1105`。 | 修复 `cmd_cited`（§3.5.5）并在 `#cited-list` 简报中显式警示（§4.2）。 |
| **A9** | 收紧选词标准以防垃圾变量和 R6 误报；指出 `terms.rs:440` 的 `merge_text` 把 `|` 替换为空格（不同于 `terms.rs:542` 的 `｜`），导致 `|a_n|` 在合并表里丢失绝对值竖线。 | 已核实 `terms.rs:440, 542`。 | 收紧 `T2` 与 `#terms-explore` 选词准则（§3.3、§4.1）；将 `terms.rs:440` 一行修复排入第二阶段（§7）。 |

### 5.2 驳回的过度防御 / 过度设计建议（`R1`–`R4`）

依据 [`docs/agents/workflow-principles.md`](agents/workflow-principles.md)（“保持简单、不做过度建设、一套结构不留备用路径”），明确驳回以下 4 项建议：

| 编号 | Astra 的建议 | 工程驳回理由 |
|---|---|---|
| **R1** | **重写零线索枚举与完成契约**（`ledger.rs:16125, 9217`），让零线索物理分段也派发探索并定义全空返回的新完成态。 | `scan_candidates` 提取出现 ≥4 次的 2–7 字高频中文词组 Top 80（`terms.rs:396`）。在全部 **27 篇蜂群论文**、**6 篇 Claude 基线**及 **22–33 段长专著**（`atkinson2015lectures`、`kennedy2025land`）中，**没有任何一个实质正文分段**落入 `candidate_count == 0`（单书候选数均在 82–343 之间）。跳过无任何重复中文词的空封面/纯图页本就是合理行为，为一个从未出现的理论边界去改动 Rust 账本完成不变量属于典型的过度防御。 |
| **R2** | **把第一阶段卡在两套 Rust 共享校验器 + 无心跳只读账本校验 + Claude Code `zt-digest-lib.js:559` 白名单与蓝图版本发布之后。** | 27 篇真实蜂群文献中因校验漂移导致 `terms_merge`/`terms_apply` 失败的次数为 **0**，真正的问题是**节点混绑导致的 2.63×–4.6× 漏词**。把一个蜂群调度修复强行绑定到 Rust 重新编译 + Claude Code 管理员审批白名单 + 蓝图版本升级（`zt-digest version -Workflows`），会引入不必要的跨工作流发布风险。在 `zt_econ_swarm.py` 实现按消费者对齐的只读 `terms-check --kind explore\|merge` 即可零风险落地，Rust 上收自然归入第二阶段。 |
| **R3** | **强制要求三臂盲评对照实验（重跑已知损坏的旧打包方案），并以修复无关的陈旧 `ledger-terms.tests.ps1` 夹具及新增 6 套账本测试为上线前提。** | 27 篇真实蜂群结果已充分证明旧打包方式会压垮术语发现并造成 `24/27` 零净合并缩减，重跑坏方案只是浪费 token 重复证明既成事实。采用精简的**双臂对照试点**（隔离调度 vs. 隔离 + 分段通读覆盖，在独立副本盒上跑 2 篇论文并抽查 20 条术语 + 10 条 `avoid`）即可直接回答唯一待验证问题。第一阶段测试落在 `test_zt_econ_swarm.py` 与 `layer-steps.tests.ps1`，修复 `ledger-terms.tests.ps1` 留待第二阶段改动 `ledger.rs` 时一并处理。 |
| **R4** | **增加并发/租约/`merge["prompt"]` 复用复核等重型防并发机制**（担忧 7,200 秒租约超时与滞后节点覆写）。 | 12 并发的单分段 `#terms-explore` 波次仅需约 1–2 分钟即可完成（17 篇论文 32 段总计约 4–6 分钟，不足 7,200 秒租约的 5%）。现行蜂群纪律（重派前必先 `swarm(action="kill")` 淘汰旧节点）已保证同一 `explore-NN.json` 不会出现并发写入。在 §3.4 明确合并前/后修复规则已足够，无需堆叠额外锁机制。 |

---

## 6. 第一阶段实施清单、测试矩阵与双臂试点方案

### 6.1 逐文件变更清单（第一阶段）

| 文件路径 | 具体变更 |
|---|---|
| `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\zt_econ_swarm.py` | 1. 新增 `cmd_terms_check`（`terms-check --kind explore\|merge` 与 `--batch-check`，含重复键检测、Windows `\\?\` 规范路径比对、16 MiB 上限、`faults: N` 输出）。<br>2. 为 `cmd_layer` 的 `terms start`/`terms apply` 新增 `--slices-out` 与 `--max-concurrent`（默认 12），新增 `jobs.json` 缺失/数量不匹配硬报错，以及启用层 `terms finish` 的 `gate_complete == True` 断言。<br>3. 为 `cmd_check_bom` 增加只报不改的 `--stage terms`，并在 `merge.json`/`completion.json` 存在时保护 `terms/out/*.json` 不被 `--fix`（含 `--stage all --fix`）改写。<br>4. 修复 `cmd_cited`：记录 `settled: true`、跳过已结清书目的 `list-finish`，并要求 `unit == "done"`。 |
| `E:\zet\scripts\book-digest\layer-steps.ps1` | 修复 `terms` 结束分支（730–747 行）：不可读回复先经 `Unit-States` 对账、去掉硬编码 `'check_failed'`、在 `Fail-Unit` 之后再读 `$gate = Gate`、失败时返回 `ok: false` 与真实 `error`。 |
| `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\SKILL.md` | 更新第 1 步操作流程，改为使用 `--slices-out`、分离 `te-*` / `cl-*` / `tm-*` 波次、`terms-check` 门禁及合并前/后修复边界。 |
| `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\references\worker-briefs.md` | 将 `#step1` 替换为 `#terms-explore`、`#cited-list`、`#terms-merge`（见 §4.1–§4.3）。 |
| `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\references\job-map.md` 与 `E:\zet\docs\agents\zt-econ-digest-swarm-job-map.md` | 同步更新第 1 步条目（`1a-1`、`1a-2`、`1b`），保持技能镜像与仓库作业地图一致。 |
| `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\test_zt_econ_swarm.py` 与 `E:\zet\scripts\book-digest\tests\layer-steps.tests.ps1` | 按 §6.2 补齐全部单元测试。 |

### 6.2 单元测试矩阵（第一阶段）

1. **`terms-check --kind explore`：** 合法非空草稿通过（`faults: 0`）；合法空数组 `terms: []` 通过；忽略正值 `max_terms`；拒绝 BOM、重复 JSON 键、错误 `part`/`token`/`input_hash`、规范路径不匹配（含/不含 `\\?\`）、非法字符（`|`/`` ` ``/`;`）、`avoid` 碰撞同段术语或为自身子串、超 16 MiB 文件。
2. **`terms-check --kind merge`：** 合法终稿通过（`faults: 0`）；拒绝空数组 `terms: []`、错误 `disposition`、多余顶层字段、超出冻结正值 `max_terms`、跨行 `avoid` 碰撞、忽略大小写重复 `term`。
3. **`cmd_layer` `--slices-out` 与门禁：** 验证 1-作业 1-切片波次拆分（32 条作业在 `W=12` 下拆为 `12 + 12 + 8`）、`emitted_parts` 与 `physical_parts` 字段、准确 `sections` 与 `char_count`；验证缺失/数量不匹配的 `jobs.json` 硬失败；验证 `terms finish` 在 `gate_complete == False` 时返回失败。
4. **`cmd_check_bom` 冻结保护：** `--stage terms` 仅报告不修改；当存在 `terms/claim-1/merge.json` 或 `terms/completion.json` 时，`--stage all --fix` 拒绝剥离 `terms/out/*.json` 的 BOM。
5. **`cmd_cited`：** 对 `settled: true` 书目跳过 `list-finish`；对 `unit: "unclaimed"` 返回失败。
6. **`layer-steps.tests.ps1`：** 验证 `terms` 结束失败时返回 `ok: false`、记录故障后最新 gate，且不对瞬时故障硬编码 `'check_failed'`。

### 6.3 双臂对照试点方案（独立副本盒，不碰生产库 `D:\zt`）

- **试点文献：** `akcigit2010growth`（142,420 字符，4 段；旧蜂群仅得 34 条 / 0 合并）与 `fallick2006jobhopping`（25,340 字符，1 段；旧蜂群仅得 13 条）。
- **环境隔离：** 在独立副本盒上全新运行 `zt-digest prepare`（无既有术语表卡，避免触发 `legacy_adoption_required` 与路径绑定漂移）。
- **双臂对照（同一模型 `gemini-4-hydrogen-high`、同一分段切分）：**
  - **臂 A（纯隔离调度）：** 1 分段 `#terms-explore` + 1 书 `#terms-merge`，沿用线索优先阅读。
  - **臂 B（隔离调度 + 分段通读覆盖）：** 1 分段 `#terms-explore`（启用 `T2` 分段通读覆盖）+ 1 书 `#terms-merge`。
- **验收指标：** 最终术语数、每千字密度、净合并缩减数（`探索总行 - 最终术语数`）、端到端耗时，并人工抽检 20 条术语、10 条 `avoid` 别名及 `section` 定位。若臂 B 在不引入噪声与 R6 误报的前提下显著提升召回，则锁定臂 B；否则锁定臂 A。

---

## 7. 第二阶段路线图（延后至下一次 `zt-digest` 常规发布）

与第一阶段清晰解耦，确保蜂群修复零风险先行落地：

1. 在 `tools/zt-digest/src/terms.rs` 中抽取共享的 `validate_explore_answer` 与 `validate_merge_answer`，暴露只读无心跳命令 `zt-digest terms -Step check -Staging <out> -Token <n> [-Part <p>|-Merge]`，随后退役 `zt_econ_swarm.py` 中的 Python 侧重复校验逻辑。
2. 修复 `tools/zt-digest/src/terms.rs:440`（`merge_text`），将单元格内的 `|` 替换为全角 `｜`（对齐 `terms.rs:542`），保留 `|a_n|` 类数学绝对值符号。
3. 若 Claude Code 工作流也希望在 `explore-NN.md` / `merge.md` 中启用 `SELF-CHECK:`，在同一发版周期内同步将 `zt-digest terms -Step check` 加入 `scripts/book-digest/workflow/modules/zt-digest-lib.js:559` 的 Haiku 审批白名单。
4. 修复历史遗留的陈旧测试夹具 `scripts/book-digest/tests/ledger-terms.tests.ps1`。
