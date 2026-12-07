# 提案：从 ZT 精读工作流中移除 `link-check` 整书审卡阶段

Owner: Xingtong Chen

| 字段 | 内容 |
|---|---|
| **状态** | 已实施（`zt-digest 0.67.0`、`zt-digest-base 5.13.1`、`zt-econ-digest 6.13.1`、`zt-history-digest 1.2.1`、`zt-math-digest 5.15.1`、`/zt-econ-digest-swarm`）——提案与最终实现均经 Astra（`gpt-6.2-astra` 高推理，2026-11-28）独立复核 |
| **日期** | 2026-11-28 |
| **代码基线** | `zt-check 0.24.0`、`zt-digest 0.66.0`、`zt-digest-base 5.12.12`、`zt-econ-digest 6.12.13`、`zt-history-digest 1.1.13`、`zt-math-digest 5.14.3`、`/zt-econ-digest-swarm` |
| **实证基线** | `D:\zt-digest\` 中 78 个已完成 `cards-link` 目录（**68 个独立书目键**；`25,651` 张入选 / `23,586` 张实审卡片）、**最近 24 篇蜂群精读经济学文献**的凭据逐对联表审计（`1,489` 张观点卡与锚点卡、`633` 条 `4b` 补链凭据），以及数学样书（`thompson1914calculus`，`500` 张卡） |
| **英文版** | [`docs/remove-link-check-proposal.md`](remove-link-check-proposal.md)（共用决策编号 `L1`–`L5` 与章节编号 `§0`–`§6`） |
| **关联文档** | [`docs/agents/zt-econ-digest-swarm-job-map.md`](agents/zt-econ-digest-swarm-job-map.md)、[`docs/agents/digest-job-map.md`](agents/digest-job-map.md)、[`docs/agents/workflow-principles.md`](agents/workflow-principles.md)、[`docs/wiki/digest-workflows.md`](wiki/digest-workflows.md) |

---

## 0. 执行摘要

**核心判断：** 精读工作流中的 `link-check` 阶段（`/zt-econ-digest-swarm` 第 `4c` 步；`zt-digest-base` 的 `zt-link-check` 模块）既**高度冗余**又具有**实质破坏性**，应当从精读工作流中**彻底移除**（`L1`）。

1. **先澄清流水线顺序：** `link-check` 实际并**不**运行在跨组补链（`4b-1a`）之前。运行在 `4b-1a (link)` 之前的是 `4a (cards-book)`（整书忠实度/覆盖率/孤立卡审查）以及确定性脚本 `prepare-link`（**0 LLM**，用于计算各组跨组链接缺口，必须保留）。`4c (link-check)` 实际运行在 `4b`（`link`、`cited-cards`、`term-cards`）**之后**、`5a (organize)` 与 `5d (bridge, term-link)` **之前**。
2. **整书重复返工、有效收益趋零：** `link-check` 调用 `zt-digest card -Step plan` 时传入 `-Staging` 且未加 `-Cards` 过滤（`tools/zt-digest/src/card.rs:1895-2047`），会将全书全部入选的观点卡与锚点卡完整重审第二遍（每任务 40 卡、每轮 12 卡）。在**最近 24 篇经济学蜂群文献（`1,489` 张卡）**中，移除 `4c` 可直接省去 **120 个 `4a + 4c` 记录任务中的 56 个（`46.7%`）**；而 `4c` 入口处**确定性硬故障为 `0`**、**补覆盖 `adds` 为 `0`**，仅补了 **`6` 条残余孤立卡链接**（占比 `0.4%`，而 `4a` 已补 `541` 条）。
3. **主动破坏 `4b` 刚建好的跨组语义链接（凭据逐对实证）：** `4b (link)` 要求工作节点写入带明确关系词的跨组链接句（`依赖`/`承接`/`例示`/`对照`/`对应`/`印证`/`反驳 [[target]]：……`）。紧接着，`4c (link-check)` 把同一批卡片交给 `dsh-card-instructions.zh.md` 第 50 行，要求把“本卡自己原文行未提供依据”的跨卡关系论断删去并改成中性无关系词引用 `另见 [[...]]`。将 24 篇文献的 `link-completion-g*.json` 凭据按 `(书目, 源卡地址, 目标地址)` 与 `cards-link` 前后快照联表核对后证明：**`4b` 写入的 `633` 条带关系词跨组链接（进入 `4c` 时 100% 带有关系词）中，有 `593` 条（`93.7%`）在 `4c` 期间保留了目标地址却丢掉了关系词（其中 `580` 条原样变成了 `另见 [[同一目标]]`）——经 `4c` 后仅剩 `40` 条（`6.3%`）保留关系词，到终审时仅剩 `27` 条（`4.3%`）。**
4. **原始立项理由已过时，且真正的写门禁早已存在：** `zt-link-check.js` 头部注明的存在理由是“补链阶段可能引入 `R2`、`R4`、`I2` 故障”。但自 `#184` 起（`tools/zt-check/src/policy.rs:1318-1334`），文献笔记上 `R2`、`R3`、`R4`、`R5`、`R7`、`I1`、`I6`、`I7` 已为 **`Off`**，`I2`、`I4`、`L1`、`L2`、`L3` 已为 **`Advise`**。与此同时，`zt` MCP 服务端的 `owned_paragraph` 处理器（`src/batch.rs:583`、`src/gate.rs:747-785`）在 `link-finish -CheckOnly`（`preview_identified`）与正式落盘（`invoke_identified`）中**早已运行带前后对比棘轮（ratchet）的 `gate::check_proposed`**，会在强制模式下拦截新引入的阻断故障（`R18` 重复段落、`R19` 重复标题、`R22` 裸/未闭合公式、`T10` 术语公式），且不会误拦旧卡上的既有故障。

### 决策总览（`L1`–`L5`）

| 编号 | 决策事项 | 影响范围 | 推荐方案 |
|---|---|---|---|
| **`L1`** | 移除 `link-check` 阶段与模块（`zt-link-check.js`、`step4c-*`） | 全部精读变体（`econ`、`history`、`math`）+ `/zt-econ-digest-swarm` | **全局移除**（遵循 `workflow-principles.md`“单一结构、不留退路”原则）；保留 `prepare-link`（0 LLM）与 `4a (cards-book)`。 |
| **`L2`** | 依托服务端既有的前后棘轮写门禁（`owned_paragraph`），不叠床架屋增加无基线离线检查 | `src/batch.rs`、`src/gate.rs`、`tools/zt-digest/src/ledger.rs` | 保持 `link_self_check` 中 `LINK_RULES = "L1,L2"` 不变；补充集成测试验证 `owned_paragraph` 既有的 `gate::check_proposed` 在强制模式下拒绝新引入的 `R18`/`R19`/`R22` 阻断故障，同时放行已有旧故障卡片上的干净补链（并尊重 advisory 模式）。 |
| **`L3`** | 安全重连账本依赖并迁移 `organize-survey` | `ledger.rs`、`finalize.rs`、`pilot.rs`、`zt-digest-base.blueprint.json`、`zt-finalize.js`、`zt_econ_swarm.py` | 将 `"link"` 加入 `TERM_LINK_WRITERS`（`success` 依赖，与其余所有写卡层一致），并**仅**加入 `"theory"` 与 `"organize"` 的 `publication_sources`（不改动 `"audit"`、`"skeleton"`、`"figures"`、`"bridge"`、`"hubs"`，避免待跑 `link` 阻塞 `finalize -Step plan`）；将 `link/gNNN@1`（`settled`）直挂 `theory/book@1`（数学启用时）或 `organize/book@1`（其余）；把 `organize-survey` 移入 `step5a-start`（先校验 4b 三项门禁再执行）。 |
| **`L4`** | 契约次版本升级 + 保留旧暂存目录只读 `ledger status` 兼容 | 蓝图（`5.13.0` / `6.13.0` / `1.2.0` / `5.15.0`）+ `zt-digest 0.67.0` | 次版本升级通过 `Prepared::read_mode` 的 `patch_compatible` 隔离新旧写入；在 `target(contract)` 中按 `base_version < 5.13` 兼容旧账本只读 `ledger status`。部署 `0.67.0` 与新版脚本前先收尾在途 `5.12.x` 任务。 |
| **`L5`** | 可选后续：`4a (cards-book)` 的拆链规则（`dsh-card-instructions.zh.md` 第 50 行） | 仅影响 `4a (cards-book)`（位于 `4b` 之前） | **默认 `L5-A`（推荐）：** 保持 `4a` 忠实度规则不变。它保证**卡片级**跨组链接覆盖（任何失去全部有效跨组关系链接的观点卡都会被 `prepare-link` 选出并由 `4b` 读取目标卡后补链），同时坦诚说明：若卡片尚留有另一条有效跨组链接，`4b` 不会逐条复原 `4a` 降级掉的每一条旧边。 |

---

## 1. 现状架构与实证审计

### 1.1 任务图谱中第 4 步的真实执行顺序

据 `docs/agents/zt-econ-digest-swarm-job-map.md`（§3 第 4 步）与 `zt-digest-base.blueprint.json`：

```text
第 4a 步：cards-book             （LLM，整书，40 卡/任务，12 卡/部分）
   │      核对原文忠实度、21 条规则、C1–C3 覆盖率、集中处理孤立卡
   ▼
第 4b-1a 步（预备）：prepare-link （0 LLM，确定性 Rust）
   │      按写入凭据计算各组缺口集（no_semantic_link、orphan、anchor_position_missing）
   │      并从文献树生成 TF-IDF 候选目标
   ▼
第 4b-1a 步：link + link-finish   （LLM 仅处理缺口：≤3 组或 ≤30 缺口/任务 + 0-LLM 门禁）
   │      仅通过凭据绑定的 owned_paragraph 追加跨组语义链接句与锚点“在全书中的位置”
   │      服务端写门禁执行前后棘轮校验；link_verify 校验跨组关系词与锚点位置
   │      （同波并行 4b-1b 文献卡与 4b-2 术语卡）
   ▼
第 4c 步：link-check             （LLM，整书再来一遍，40 卡/任务，12 卡/部分）  ◄── 本提案移除目标
   │      对全书全部入选观点卡与锚点卡重跑完整 zt-digest card 周期
   │      + 发布 link-check/book@1 + 运行 organize-survey
   ▼
第 5a 步：organize → 5b：skeleton → 5c：figures → 5d-1：bridge → 5d-2：term-link
```

有两项代码事实必须区分清楚：
- **`prepare-link` 不是 `link-check`。** `prepare-link`（`tools/zt-digest/src/prepare.rs:1174-1350`、`link_gap.rs`）是运行在 `link` 工作节点之前的 0-LLM 确定性缺口扫描器，决定哪些卡片需要跨组补链，**必须保留**。
- **`link-check` 并非只查新链接。** 在 `tools/zt-digest/src/card.rs:1895-2047` 中，只要传入 `-Staging`（含 `manifest.json`）且不传 `-Cards` / `-Notes`，`group_plan` 即生效（仅受可选 `-MaxCards` 或扩展范围约束）。`step4c-start`（`zt_econ_swarm.py:2340`）和 `zt-link-check.js` 正是如此调用的，因此 `4c` 会把全书所有入选的可写观点卡与锚点卡重新审查一遍——在最近 24 篇经济学蜂群文献中占了 **120 个 `4a + 4c` 记录任务里的 56 个（`46.7%`）**。

### 1.2 真实运行数据统计（`D:\zt-digest\`）

对 `D:\zt-digest\*` 中的 `cards-book/state.json`、`link-completion-g*.json`、`cards-link/state.json`、`cards-link/before` & `after` 及终审 `audit` 快照做只读联表审计：

#### A. 最近 24 篇经济学蜂群文献（共 `1,489` 张观点卡与锚点卡）

| 指标 | 第 4a 步（`cards-book`） | 第 4b-1a 步（`link`） | 第 4c 步（`link-check`） |
|---|---:|---:|---:|
| 记录审卡任务数（4a vs 4c） | 64 个任务 | — | **56 个任务**（占 `4a + 4c` 的 `46.7%`） |
| 处理卡片 / 缺口数 | 1,489 张卡 | 644 个缺口（写入 `633` 条凭据对） | **1,489 张卡**（全部入选卡重审） |
| 入口确定性硬故障（`audit-faults.txt`） | 1 | 0（`owned_paragraph` 门禁 + `link-finish`） | **0** |
| 覆盖率补卡（`adds`） | 0 | — | **0** |
| 新增孤立卡链接（`orphan_links`） | **541** | — | **6**（占比 `0.4%`） |
| `fix` 判定数 | 201 | — | 46 |
| `unfaithful` 判定数 | 198 | — | **1,154**（其中 `598` 张属于 `4b` 改动过的卡） |
| ——`unfaithful` 卡中实测“带关系→无关系”降级卡数 | 142 | — | **1,135** *（含同时改正文与拆链的混合判定）* |
| **凭据联表：`4b` 写入的 `633` 条带关系词跨组对** | — | **633 条全带关系词（100%）** | **经 `4c` 仅剩 `40` 条带关系词（`6.3%`）；`593` 条（`93.7%`）丢失关系词（`580` 条变为 `另见 [[目标]]`）；终审仅剩 `27` 条（`4.3%`）** |

*（说明：由于部分 `unfaithful` 判定在同一卡上既修正了正文措辞又降级了链接——如 `babina2024entrepreneurial/1`——不能用 `1,154 - 1,135` 简单相减来推断纯忠实度修正数。最硬的指标是凭据逐对联表：`4b` 刚写的 `633` 条跨组关系对中有 `593` 条在 `4c` 丢失关系词。）*

#### B. 历史全量（`78` 个目录 / `68` 个独立书目键）与数学样书对照

- **历史总计（`78` 个 `cards-link/report.json` 目录，对应 `68` 个独立书目键，含复制暂存目录）：** 合计 `25,651` 张 `picked` / `23,586` 张实审 `cards`（`4a` 含 `cards/` 与 `cards-book/` 共 `1,876` 任务 / `3,214` 分轮；`4c` 共 `1,187` 任务 / `2,325` 分轮）。`4c` 入口原始硬故障共 `251` 条（`199` 条 `R6`、`51` 条 `I3`——含 11 月在 base `5.12.5` 上跑出的 `goldsmithpinkham2020bartik-empirical-vi`——及 `1` 条 `I2`），最近 24 篇全部为 **`0`**。
- **数学变体（`thompson1914calculus`，`500` 张卡）：** `4a` 跑了 `16` 任务 / `51` 分轮，`4b` 写了 `366` 条链接，`4c`（限定 `L1,L2` 范围）随后又对 `500` 张卡跑了 `16` 任务 / `49` 分轮，结果**入口硬故障 `0`、补卡 `0`、新增孤立卡链接 `0`**（保留 `101` 张建议级孤立卡未动）。

### 1.3 破坏跨组链接的直接根因（指令自相矛盾）

`4b` 与 `4c` 对同一段落施加了直接冲突的规则：

- **`4b`（`scripts/book-digest/dsh-link-instructions.zh.md:36`）：**
  > “档案从 Link 前的词读出关系种类，所以在这个句子里写清是哪种关系（`依赖`、`承接`、`例示`、`对照`、`放宽`、`推广`、`对应`、`反驳`）。只写‘相关’或只给地址不算：句子没有说出联系，缺口就没有补上。”
- **`4c`（`scripts/book-digest/dsh-card-instructions.zh.md:50`）：**
  > “每一句都要由本卡自己的原文行支持，带 Link 的句子也一样：另一张卡的论断（`依赖 [[某卡]]：……`、`对照 [[某卡]]：……`）不是本卡原文行的依据。原文行没有说出这层关系时，删去这句话里的论断，Link 改成中性引用 `另见 [[某卡]]`。”

可溯源的线上真实案例（摘自 `cards-link/state.json`）：

- **`babina2024entrepreneurial/1|c`**（`4b` 凭据：`对应 [[babina2024entrepreneurial/3|a|a|3]]：概念模型据此推出高风险高成长与跨行业的实证预期。`）：
  - `4c` 判定（`unfaithful`）：“原文行仅为标题、作者与摘要，未提及概念模型及后文实证预期，将文末对应关系改为中性引用。”
- **`muendler2012employee/2|a`**（`4b` 凭据：`对应 [[muendler2012employee/11|a|3]]：引言提出的法律形式区分在附录 D 落地为衍生企业与剥离分拆判别规则。`）：
  - `4c` 判定（`unfaithful`）：“原文行未提及附录 D 的判别规则，将文末对应关系改为中性引用。”
- **`klette2004innovating/1|c`**（`4b` 凭据：`对应 [[klette2004innovating/4|a]] 展开的行业与一般均衡模型，本文摘要先总览统一框架的各层机制。`）：
  - `4c` 判定（`unfaithful`）：“原文行（s01.md:1-21）未提及 `[[klette2004innovating/4|a]]` 及其展开的模型，删去 Link 句中的论断并改为中性引用。”

跨组链接的本质就是把**不同精读组**的观点连接起来，单张卡自己的原文行极少能为另一章的卡片或后文推演提供直接依据。在 `4b` 后紧跟 `dsh-card-instructions.zh.md` 第 50 行，必然把 `93.7%` 的 `4b` 跨组语义关系系统性抹回无关系词的 `另见`。

### 1.4 为何 `zt-link-check.js` 原先的规则理由已失效

`scripts/book-digest/workflow/modules/zt-link-check.js:7` 注释称：“补链阶段可能新增 `R2`、`R4` 与 `I2` 故障”。对照当前 `zt-check` 规则目录（`tools/zt-check/src/policy.rs:1282-1334`，`#184`）与 `zt` MCP 服务端写门禁（`src/batch.rs:583`、`src/gate.rs:747-785`）：

| 规则族 | 文献笔记生效级别（`is_literature_note`） | `4b (link)` 期间是否已有门禁？ |
|---|---|---|
| `R2, R3, R4, R5, R7, I1, I6, I7` | **`Off`**（不触发） | 不适用 |
| `R6`（禁用同义词） | 代理工作区默认 **`Advise`**（可配置） | 若归档改配为阻断，服务端 `gate::check_proposed` 自动按前后棘轮拦截 |
| `R9, R12, I2, I4, R20, R21, L1, L2, L3` | **`Advise`**（不阻断） | `link_verify` 已直接在 `owned_paragraph` 上强制校验跨组关系词（`ledger.rs:11921-11942`） |
| `I5`（孤立卡，图级规则） | **`Advise`**（`policy.rs:1285-1288`，非写门禁） | `4a` 已处理主体孤立卡（`541`），`4b` 已纳入 `ORPHAN` 缺口（`link_gap.rs:304-312`）；残余 `0.4%` 权衡见 `§3` |
| `R18`（重复段落）、`R19`（重复标题）、`R22`（裸/未闭合公式；术语卡为 `T10`）、`I3`（缺来源行） | **`Block`**（阻断） | **已有——`owned_paragraph` 已调用 `gate::check_proposed`（`src/batch.rs:583`）**，在 `link-finish -CheckOnly`（`preview_identified`）与正式写入（`invoke_identified`）均执行前后棘轮比较（`src/gate.rs:750-770`），强制模式下拦截任何新引入阻断故障 |
| 服务端不变量（信封、字段、地址、链接目标存在性） | **服务端强制不变量** | **已有**——`preview_identified` / `invoke_identified` 直接拒绝 |

---

## 2. 详细设计（`L1`–`L5`）

### `L1` — 在全部精读变体与 `/zt-econ-digest-swarm` 中全局移除 `link-check`

遵循 `docs/agents/workflow-principles.md`（“单一结构、不留退路——设计变更时在同一提交中删除旧路径”）：
- 删除 `scripts/book-digest/workflow/modules/zt-link-check.js`。
- 在 `scripts/book-digest/workflow/zt-digest-base.blueprint.json` 中：
  - 删除 `link-check` 阶段定义；
  - 将插槽 `after-link` 改为 `after: ["link", "term-cards", "cited-cards"]`（展开后 `organize` 与数学变体的 `math-theory` 直接接在 `link`、`term-cards`、`cited-cards` 之后）；
  - 删除 `report` 阶段的参数绑定 `linkCheck: { "$ref": "stages.link-check.output" }`（`1396` 行）；
  - 从模式 `link` 中移除 `"link-check"`。
- 从所有变体模式列表中移除 `"link-check"`：`zt-econ-digest.blueprint.json`（`models`、`events`、`findings`、`resume`）、`zt-history-digest.blueprint.json`（`resume`）、`zt-math-digest.blueprint.json`（`models`、`resume`）。
- 在 `scripts/book-digest/workflow/modules/zt-digest-report.js` 中移除 `linkCheck` 参数，使 `cardsReport = { book: or(p.cardsBook, null), groups: layerSummary(p.cards) }`。
- 在 `scripts/book-digest/workflow/modules/zt-finalize.js:42` 中将 `Z.settledOnResume('finalize', ['audit', 'link-check'])` 改为 `Z.settledOnResume('finalize', ['audit'])`。
- 在 `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\zt_econ_swarm.py` 中删除 `cmd_step4c_start`、`cmd_step4c_apply`、`_finish_link_check_and_survey`、`cmd_step4c_finish` 及对应 CLI 子命令。
- **明确保留：** `prepare-link`（0 LLM）、`link` + `link-finish`、`4a (cards-book)`，以及第 6 步 `audit` + 条件式 `finalize`。

### `L2` — 依托服务端既有的前后棘轮写门禁（不重复叠加无基线离线检查）

- 在 `link-finish -CheckOnly`（`preview_identified`）与正式落盘（`invoke_identified`）中，`src/batch.rs:583` 的 `owned_paragraph` **已经**调用 `gate::check_proposed`（`src/gate.rs:747-785`），自动读取归档策略并通过 `policy::ratchet` 对比修改前后卡片：在强制模式下拒绝任何**新引入**的阻断故障（`R18`、`R19`、`R22`、`T10` 等），在 advisory 模式下尊重归档策略，且绝不因卡片原有的历史故障误拦一条干净的补链。
- 因此，**不在 `link_self_check` 中重复叠加无基线的离线 `R18/R19/R22` 拦截**（离线检查缺乏修改前基线，反而会破坏 advisory 模式并误拦旧卡上的干净补链）。
- 保持 `tools/zt-digest/src/ledger.rs:11428` 的 `LINK_RULES = "L1,L2"`（及 `zt-link-pass.js:42`）不变，并新增集成测试验证：在强制归档下，`link-finish -CheckOnly`（经 `preview_identified → owned_paragraph → gate::check_proposed`）拒绝新引入的 `R22` 故障，同时放行已有 `R22` 旧故障卡片上的干净补链。
- *（非本提案范围：`link_done` 中既有的 `adopt_legacy` 无改动凭据重放边界问题与移除 `link-check` 无关，不混入本次改动。）*

### `L3` — 安全重连账本依赖并迁移 `organize-survey`

从账本移除 `"link-check"` 时，精确修补以下五处依赖边界，且确保不卡死任何局部模式或 `finalize -Step plan`：

1. **清理账本与终检层表中的 `"link-check"`：**
   - `tools/zt-digest/src/ledger.rs`：从 `BOOK`（84 行）、`PUBLICATION`（164 行）、`EXPLANATION_CONSUMERS`（200 行）、`TERM_LINK_PUBLICATIONS`（2068 行）、`publication_sources`（185 行）、`publication_artifacts`（3923 行）、`gap_kind`（5646 行）和就绪判断 `aggregate` 分支（7128 行）移除 `"link-check"`。*（`COMMON` / `target()` 的旧账本只读兼容见 `L4`。）*
   - `tools/zt-digest/src/finalize.rs`：从 `REFRESH`（81 行）与 `run_stage` 白名单（1433 行）移除 `"link-check"`。移除后，`finalize -Step refresh` 对应的分支派生刷新层数量变为 **0**（终审固定走 `finalize -Step final`，`-Step refresh -Layer audit` 在 `finalize.rs:1294` 明确拒绝）。
2. **保持 `term-link` 对 `link` 的直接依赖（`ledger.rs:2061`）：**
   - 将 `"link"` 加入 `TERM_LINK_WRITERS`：
     ```rust
     const TERM_LINK_WRITERS: &[&str] = &[
         "digest", "events", "findings", "models", "explain", "boundary", "proof", "link", "notes",
     ];
     ```
   - **失败语义说明：** `register_term_link`（`ledger.rs:2151-2152`）在首次注册时为所有 `TERM_LINK_WRITERS` 写入 `success` 依赖，与 `"digest"`、`"events"`、`"findings"`、`"models"` 完全一致。若某组 `link/gNNN@1` 失败，`termlink/book@1` 保持阻塞而不会在缺链状态下宣告整书完成（PowerShell `term-steps.ps1:449` 的无声明局部应用回退机制不受影响）。
3. **保持 `link` 后的整书栅栏，且不阻塞 `finalize` 与局部模式（`ledger.rs`）：**
   - **`group_finish`（`ledger.rs:11055-11056, 11187-11194`）与 `registration_deps_ok`（`ledger.rs:9776-9780`）：**
     - 原先 `group_finish` 注册子单元 `link/gNNN@1` 时会向 `deps` 写入 `link-check/book@1 -> link/gNNN@1 (settled)`；删除 `link-check/book@1` 后若保留该写入将触发 SQLite 外键报错（`deps.unit_id REFERENCES units(id)`）。
     - **修复：** 将 `link/gNNN@1`（`settled`）直接挂到紧随 `link` 之后且在本运行目标中启用的整书发布单元：
       - 若启用 `"theory"`（数学变体且 `theory != false`）：挂到 `theory/book@1`（`organize/book@1` 在 `ledger.rs:9908-9910` 已依赖 `theory/book@1`）；
       - 否则（`econ`、`history`，或数学变体禁用 `theory`）：直接挂到 `organize/book@1`。
     - 同步更新 `registration_deps_ok`，允许 `theory/book@1`（启用时）或 `organize/book@1`（其余）接受 `link/gNNN@1`（`settled`）子依赖。
     - 删除 `publication_prerequisite("theory") = Some("link-check")`（`ledger.rs:215`）及 `needs.push(("link-check/book@1", "settled"))`（`ledger.rs:9920-9922`）。
   - **精准收敛 `publication_sources`（`ledger.rs:182-195`）：**
     - **仅**为 `"theory"`（`&["digest", "models", "link", "explain"]`）与 `"organize"`（`&["digest", "models", "link", "notes", "explain"]`）加入 `"link"`。
     - **明确不向 `"audit"`、`"skeleton"`、`"figures"`、`"bridge"`、`"hubs"` 加入 `"link"`：** 这些层原先从未在 `publication_sources` 中列出 `"link"`；若强行加入 `"audit"`，`register_publication_unit`（`ledger.rs:1155-1161`）会给 `audit/book@N` 挂上所有待跑 `link/gNNN@1` 的 `settled` 依赖，导致 `finalize -Step plan` 在存在未跑 Link 的暂存目录上无法申领调度审计（且 `"hubs"` 按 `result.trees` 过滤完成项，而 `link_completion` 不带 `trees` 字段）。
4. **正确更新 `pilot.rs` 预检（`pilot.rs:446-482, 1128-1133`）：**
   - `pilot.rs` 运行在**全新预检期**（任何 `digest/gNNN@1` 尚未执行，此时 `link/gNNN@1` 根本尚未生成；既有 `link.check_covers_groups` 之所以通过，是因为 `preparation_registration` 预先把每个 `digest/gNNN@1` 挂给了 `link-check/book@1`）。
   - **修复：** 在预检期将 `link_check_needs` / `link.check_covers_groups` 改为校验紧接 `link` 后的栅栏单元（启用 `theory` 时为 `theory/book@1`，否则为 `organize/book@1`）覆盖全部预备 `digest/gNNN@1` 组；精确的 `link/gNNN@1` 子单元 `settled` 依赖由 `ledger.rs` 的 `group_finish` 单元测试验证。
5. **在 `/zt-econ-digest-swarm` 中将 `organize-survey` 迁至 `step5a-start`：**
   - 在 `zt_econ_swarm.py` 新增 0-LLM `step5a-start` 命令：先逐书校验 Step 4b 全部三道门禁（`link`、`cited`、`term-cards`，防止 `step4b-finish --only` 只收口部分分支），再运行 `zt-digest organize-survey -Staging <out> -Work <out>/organize`，随后派发 `#organize` 节点。

### `L4` — 契约版本边界与旧暂存目录兼容

- 同步提升次版本号：
  - `zt-digest-base`：`5.12.12` → **`5.13.0`**
  - `zt-econ-digest`：`6.12.13` → **`6.13.0`**
  - `zt-history-digest`：`1.1.13` → **`1.2.0`**
  - `zt-math-digest`：`5.14.3` → **`5.15.0`**
  - `zt-digest`：`0.66.0` → **`0.67.0`**
- **区分两条兼容路径（`ledger.rs:504` vs `ledger.rs:6336`）：**
  1. **写入与续跑路径（`Prepared::read_mode`，`ledger.rs:504`）：** `patch_compatible` 会拒绝用 `5.13.0` / `0.67.0` 写入或续跑 `<= 5.12.x` 旧暂存目录。部署 `0.67.0` 与新版 JS/Python 调度器**之前**必须先收尾所有在途 `5.12.x` 任务（因为删除 `link-check` 阶段后，仅保留旧版 `zt-digest.exe` 无法端到端续跑旧流程）。
  2. **只读状态检查路径（`zt-digest ledger status` / `status -Summary`，`ledger.rs:6336`）：** 普通 `ledger status` 直接读 SQLite 并校验 `meta("target") == target(meta("preparation"))`，不经 `Prepared::read_mode`。为避免 `0.67.0` 在 `D:\zt-digest\` 既有 78 个 `<= 5.12.x` 目录上报 `ledger declared target mismatch`，在 `target(contract)` 中按 `base_version >= 5.13` 排除 `"link-check"`，对历史 `<= 5.12.x` 契约保留 `"link-check"` 仅供只读状态读取。

### `L5` — 可选后续决策：`4a (cards-book)` 内的拆链规则

在 24 篇文献审计中，`4a (cards-book)` 因 `dsh-card-instructions.zh.md` 第 50 行在 `142` 张 `unfaithful` 卡片上出现了“带关系→无关系”链接降级（同时 `4a` 贡献了 `541` 条孤立卡链接、`201` 次 `fix` 与真实忠实度修正）。

- **方案 `L5-A`（推荐默认——不改 `4a` 提示词）：** 保持 `4a` 严格忠实度规则不变。
  - **准确界定保证范围（卡片级缺口修复，而非 100% 逐边还原）：** 任何因 `4a` 降级为 `另见`（`refers`，被 `link_gap.rs:373` 忽略）而失去全部有效跨组关系链接的观点卡，都会被 `prepare-link` 自动标为 `no_semantic_link`，并由 `4b` 实读目标卡后补上核实过的跨组语义链接。在 24 篇真实数据中，`4a` 降级的 `142` 张卡里有 `91` 张由 `4b` 写入新链、`49` 张标为 `already_linked`（该卡尚有另一条有效跨组关系链）、`2` 张标为 `no_link`。
  - 移除 `4c` 后，`4b` 经核实写出的跨组链接不再被整书审卡过筛。*（注：`Organize` 批注或 `finalize` 定点修复仅在触发时针对单张卡使用 `dsh-card-instructions.zh.md`，干净文献上为 0 张。）*
- **方案 `L5-B`（备选）：** 收窄 `dsh-card-instructions.zh.md` 第 50 行，允许 `4a` 保留第 2 步写出的结构性跨卡关系词。*（风险：可能放过第 2 步未读目标卡就臆测的跨卡断言。）*

---

## 3. 覆盖分析与显式权衡

| `4c (link-check)` 历史职责 | 移除后的承接状态 | 额外 LLM 成本 |
|---|---|---:|
| 核验 `4b` 链接带关系词、跨组、非父卡 | `link-finish` 内的 `link_verify`（`ledger.rs:11850-11996`）——**已运行** | 0 |
| 核验锚点 `在全书中的位置` | `link_verify` 对 `linked` 锚点校验 `在全书中的位置` 段首及带关系目标（`ledger.rs:11915-11930`），对 `already_linked` 锚点校验恰好一段（`ledger.rs:11944-11951`）；`duplicate`/`unlinked` 锚点按 `dsh-link-instructions.zh.md:31` 允许以 `no_link` 结案（与现状一致） | 0 |
| 核验每个链接目标在卡片盒中真实存在 | `zt` MCP 服务端不变量（`preview_identified` / `invoke_identified`）——**已运行** | 0 |
| 检查文献笔记上的 `R2–R7, I1, I2, I4, L1, L2` | `#184` 起对文献笔记已为 `Off` 或 `Advise`（`policy.rs:1282-1334`）；非文献卡仍保留 `link_self_check` 的 `L1,L2` | 0 |
| 拦截新引入的 `R18, R19, R22`（`T10`）阻断故障 | **`L2`**：`owned_paragraph → gate::check_proposed`（`src/batch.rs:583`、`src/gate.rs:747`）已在 `-CheckOnly` 预览与正式写入中通过前后棘轮拦截 | 0 |
| 处理残余孤立卡（`I5`） | **显式接受的权衡：** `I5` 默认为 **`Advise`**（`policy.rs:1285-1288`），`finalize` 不会为建议项改卡（`finalize.rs:294`）。因 `4a` 已解决主体孤立卡（24 篇 `541` 张）且 `4b` 已纳入 `ORPHAN` 缺口（`link_gap.rs:304-312`），进入 `4c` 的残余孤立卡 24 篇合计仅 **6 张（`0.4%`）**。让这 `0.4%` 留在第 6 步 `audit`（`orphans.count`）中作为建议项报告，远胜于花费 `56` 个整书任务并毁掉 `593/633`（`93.7%`）的 `4b` 跨组语义链接。 | 0 |
| 保证 `link` 完成后才执行 `organize` / `theory` / `term-link` | **`L3`**：`link/gNNN@1`（`settled`）直连 `theory/book@1` 或 `organize/book@1`；`"link"` 加入 `TERM_LINK_WRITERS`（`success`）及 `"theory"`/`"organize"` 的 `publication_sources` | 0 |
| 触发 `organize-survey` | **`L3`**：`zt_econ_swarm.py` 0-LLM `step5a-start` 在核验 4b 全部三道门禁后执行 | 0 |

---

## 4. 实施改动清单

| 层级 | 涉及文件 | 具体改动 |
|---|---|---|
| **Rust `zt-digest`** | `tools/zt-digest/Cargo.toml`、`tools/zt-digest/Cargo.lock`、`src/ledger.rs`、`src/finalize.rs`、`src/pilot.rs` | 升级 `0.66.0 → 0.67.0`；补齐 `L2` 集成测试（`owned_paragraph` 棘轮拒绝新 `R22`、放行已有旧故障卡干净补链）、`L3`（清理表/门禁/`REFRESH`/`run_stage` 中的 `link-check`；`"link"` 加入 `TERM_LINK_WRITERS` 且仅加入 `"theory"`/`"organize"` 的 `publication_sources`；`link/gNNN@1` `settled` 直挂 `theory/book@1` 或 `organize/book@1`；更新 `registration_deps_ok` 与 `pilot.rs` 预检的 `digest` 组覆盖校验）及 `L4`（`target()` 对 `<= 5.12.x` 保留只读兼容）。重新编译部署 `zt-digest.exe`。 |
| **工作流蓝图与模块** | `scripts/book-digest/workflow/zt-digest-base.blueprint.json`、`zt-{econ,history,math}-digest.blueprint.json`、`zt-{econ,history,math}-digest.sim.json`、`modules/zt-link-check.js`（删除）、`modules/zt-digest-report.js`、`modules/zt-finalize.js` | 升级版本（`5.13.0` / `6.13.0` / `1.2.0` / `5.15.0`）；移除 `link-check` 阶段、模式项及 `report` 阶段的 `stages.link-check.output` 绑定（`1396` 行）；`after-link` 改为 `after: ["link", "term-cards", "cited-cards"]`；更新 `zt-digest-report.js`（`cardsReport`）与 `zt-finalize.js:42`（`['audit']`）；用 `assemble.mjs install` 重装冻结脚本。 |
| **JS 与 PowerShell 测试夹具** | `scripts/book-digest/tests/framework-harness.mjs`、`scripts/book-digest/tests/finalize.tests.ps1`、`scripts/book-digest/tests/ledger-math.tests.ps1` | 更新展开后的实际 `organize`/`math-theory` 前置依赖断言（插槽展开后不存在 `after-link` 阶段）、模式清单、续跑夹具及 `finalize` 刷新夹具（**0 次 `-Step refresh` 调用**与 **1 次 `-Step final` 终审调用**）；同步更新 PowerShell 终检与数学账本集成测试。 |
| **蜂群技能与协调引擎** | `C:\Users\chenx\.gemini\config\skills\zt-econ-digest-swarm\scripts\zt_econ_swarm.py`、`SKILL.md`、`references/job-map.md`、`references/worker-briefs.md`、`references/quality-and-recovery.md` | 删除 `step4c-start/apply/finish`；新增 `step5a-start`（先核验 `link`/`cited`/`term-cards` 三道门禁再运行 `organize-survey`）；同步更新第 4/5 步文档、`#card-cycle` 标题与恢复手册。 |
| **任务图谱、协议与开发维基** | `docs/agents/zt-econ-digest-swarm-job-map.md`、`docs/agents/digest-job-map.md`、`skills/zt-digest-protocol/SKILL.md`、`docs/wiki/digest-workflows.md`、`docs/wiki/zt-digest.md` | 同提交更新第 4 步条目、阶段图、协议文档与开发维基（运行 `node ~/.claude/skills/project-wiki/scripts/wiki.mjs check`）。 |

---

## 5. 验证计划

1. **Rust 单元测试与集成测试：** `cargo test --manifest-path tools/zt-digest/Cargo.toml`：
   - 强制归档下 `owned_paragraph` / `link-finish -CheckOnly` 拒绝改动卡新引入的 `R22`，同时放行原有 `R22` 卡片上的干净补链；
   - 无 `link-check` 下 `econ`、`history`、`math`（`theory: true` 与 `theory: false`）四种组合的 `preparation_registration`、`group_finish`、`registration_deps_ok` 与 `register_term_link`；
   - `target()` 对 `5.12.x` 只读 `ledger status` 夹具保持兼容、对 `5.13.0` 排除 `link-check`；
   - `finalize::layers`（0 次派生刷新）与 `pilot.rs` 预检无 `link-check` 校验。
2. **框架、JS 与 PowerShell 测试套件：**
   - 对 `econ`、`history`、`math` 运行 `assemble.mjs verify`；
   - 运行 `node scripts/book-digest/tests/framework-harness.mjs` 与 `node scripts/book-digest/tests/bridge-workflow-harness.mjs`；
   - 运行 `scripts/book-digest/tests/finalize.tests.ps1` 与 `scripts/book-digest/tests/ledger-math.tests.ps1`。
3. **开发维基一致性校验：** `node ~/.claude/skills/project-wiki/scripts/wiki.mjs check` 零过期块。
4. **复制盒单篇经济学论文全流程试跑：** 在复制盒（`D:\zt-test\...`）从第 0 步跑到第 7 步：
   - 断言 `zt_econ_swarm.py verify` 返回 `0`（`complete=true`、`settled=true`、`content_complete=true`、`quality_complete=true`、`cleanup_complete=true`、`broken_links=0`、`layer_faults=0`、`coverage=100%`），且显式观测到 `term_link_2nd_changed == 0`（非缺失 `None`）。
   - 执行精确的**凭据逐对联表**（对比 `link-completion-g*.json` 的 `(source, target)` 与终审 `audit` 快照），验证跨组语义链接终审留存率从历史基线 **`4.3%`（`27/633`）** 跃升至 **~100%**，且第 4 步审卡任务量下降 **~47%**。

---

## 6. 风险与非目标

- **风险 1——在途 `5.12.x` 暂存目录：** 部署 `zt-digest 0.67.0` 及新版调度器前先收尾所有在途 `5.12.x` 任务（`L4`）。历史 `<= 5.12.x` 目录的只读 `ledger status` 通过 `L4` 的版本感知 `target()` 保持可用。
- **风险 2——单阶段与修复模式：** 各模式保持蓝图既有阶段序列并仅移除 `link-check`：
  - 基础 `mode=link`：`args → source → prepare → link-prepare → link → [args.organize==true 时 organize] → figures → term-link → cleanup → report`（本就不含 `audit`，维持不变）。
  - 经济学 `mode=models` / `events` / `findings`：`<layer> → link-prepare → link → organize → term-link → audit → cleanup → report`（不含 `figures`/`bridge`/`finalize`，维持不变）。
  - `mode=finalize` / `mode=complete`：不跑 `link`，且因 `"link"` **未**加入 `"audit"` 的 `publication_sources`（`L3`），`finalize -Step plan` 绝不会因待跑 `link` 单元死锁。
  - 数学 `mode=models` / `resume`：启用 `theory` 时由 `theory/book@1` 直接承接 `link-check/book@1` 作为 `link` 后栅栏，禁用 `args.theory: false` 时回落至 `organize/book@1`（独立的 `mode=math` 与 `mode=explain` 均不调度 `link` 或 `organize`）。
- **非目标：** 本提案**不**自动回填或重跑此前 24 篇已被 `4c` 拆链为 `另见` 的已完成经济学文献（遵守 `workflow-principles.md`“已完成文献不重跑”原则；如需恢复历史跨组语义关系词，另立独立定向回填方案）。
