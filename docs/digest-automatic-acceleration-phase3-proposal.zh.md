# 自动消化加速——第三阶段提案与详细设计

Owner: Xingtong Chen
日期：2026-12-25
基线提交：`9307c026`（`zt 0.82.0`、`zt-digest 0.69.0`、`zt-check 0.27.0`，第二阶段加速 `f7c94812` 已合入）
实测档案库：`D:\zt\zt.sqlite3`（`1,605.2 MiB`、`164,087` 张卡、`926,449` 条链接、`153` 棵树，修订号 `371588`）
协同评审：Antigravity ↔ **GPT-6.3-Astra**（两轮对抗式收敛；会话 `01a2aaff-a83a-7de3-a421-0c550040378b`）
状态：已收敛的提案与可落地详细设计（尚未改动生产代码）

---

## 1. 执行摘要

第二阶段自动加速（`f7c94812`，`docs/digest-automatic-acceleration-phase2-proposal.zh.md`，`P2-D1`–`P2-D10`）已将自动（非 LLM）流程的篇均耗时压缩约 **6 倍**，从 `37.1 分钟/篇`（10 篇耗时 `370.6 分钟`）降至 **`6.2 分钟/篇`（20 篇经济学论文实测共 55 个自动任务，合计 `124.3 分钟` / `7,460.0 秒`）**。

对该 20 篇批次日志、线上只读 `zt mcp` RPC 微基准以及 SQLite `EXPLAIN QUERY PLAN` 的实证剖析表明，剩余的 `124.3 分钟` 并非不可压缩的磁盘 I/O，而是集中在**四类算法与结构性缺陷**上：

1. **四个慢速 `zt` 只读 RPC 及同修订号下的重复全库审计（`P3-1`）：**
   - `list_broken_links`（`15.79 秒/次`）在验证 `17,926` 个不同术语目标是否为有效术语头卡之前，就先拉取并全文解析全部 `564,464` 条 `kind='term'` 链接的源卡正文——最终仅返回 **1** 条断链。
   - `list_hubs`（`9.65 秒/次`）即使在 `agent` 工作区仅有 **0 张枢纽卡、0 棵主题树** 时，仍无条件扫描全部 `164,087` 张卡与 `926,449` 条链接（而两次独立索引 `EXISTS` 探测仅需 **1 毫秒**）。
   - `book_audit_edges`（`7.21 秒/次`）中的 `book_structure_candidates` 存在严重 SQLite 查询计划缺陷（返回 337 行却耗时热态 `3,125 ms` / 冷态 `14,160 ms`，因 SQLite 每次都在 93,328 张观点卡上临时构建 `AUTOMATIC PARTIAL COVERING INDEX`——仅加三个一元 `+` 即可降至 **4–18.5 ms**！）；同时对全部 19,645 张引用卡做 Rust 全文解析（实际仅 241 张候选），且在 20 篇同修订号批次中每篇重复支付约 3.3 秒的全局分类查询（`unattributed_inbound`、`prose_structure_addresses`、`cited+term`）。
   - `export_titles`（全库 `21.65 秒` / 文献区 `3.13 秒`）在无树过滤的 164k 行导出中执行了 `411 × 2 = 822` 次分块 `LockView` `IN (...)` 查询，`model.rs::address_order` 每次比较都临时分配分段向量；且 `term_link.rs:490` 与 `term_link/apply.rs:172` **两处** 生产路径都调用 `export_titles({zone: "literature"})`（`109,350` 行）来筛选单本书（约 `500` 行，SQL 仅 `13 ms`）。
2. **证据对话 `post-dialogue-apply`（仅写 2 条链接却耗时 `14 分 41 秒` / `881 秒`，`P3-3`）：**
   - `cmd_post_dialogue_apply` 对每个非空候选模型头卡都单独调用一次 `node dialogue.mjs check <head>`（约 20+ 个头卡，其中 29/30 个头卡 `links=0, written=0`），每个头卡都重建一次 126 棵文献树的全库语料；且无论是否写卡都无条件执行 `term-link -Step relink`。
   - 同时 `surveyCorpus` 发起 126 次完整 `get_tree` 只为发现 `165` 个实证模型头卡与 `2,764` 张发现卡——只需在 `export_titles` 的模型行中附带表结构已强制约束的 `model_level` 字段即可一次读完。
3. **跨书同批桥接 `partial` 级联失效（自动耗时约 `13 分 22 秒` + 12 轮额外 LLM 裁判，`P3-4`）：**
   - 20 篇中有 **12 篇** 在 `bridge-apply` 落入 `status=partial`，完全是因为同批排在前面的兄弟书向其自身卡片追加了 `跨书关联：…` 段落，而这些卡片恰好是后续书的**只读目标（target）**（如 `laporta1998law`、`morck1988management`、`laporta2000investor` 等）；尽管目标卡的非桥接正文、标题、身份、元数据与模型形状逐字节不变，全正文指纹仍将其误判为 `stale`。
4. **定向正确性与安全修补（`P3-5`）：**
   - 为 `cmd_tail_lists` 的文献根卡编辑（`zt_digest_swarm_core.py:7232`）补充观测基线保护；移除 `zt_econ_swarm_commands.py:1416` 对 `applied.json` 异常的静默吞掉；为证据对话补上**写前**崩溃恢复标记；为 `bridge/apply.rs::revalidate_verified` 补上 `card_id` 校验。

在显式**砍掉 `P3-2`**（跨修订号复用终审）并**逐项驳回 Astra 首轮中的七处过度设计（`R1–R7`）**之后，**第三阶段 A（Phase 3A）**仅保留最小、高置信度、零表结构迁移、零常驻守护进程的改动集合（合计约 650–1,000 行生产代码）。

| 指标（164k 卡档案库上的 20 篇批次） | 第二阶段后实测 | Phase 3A 验收目标 | 进阶目标 |
|---|---:|---:|---:|
| 自动流程总墙钟时间 | **124.3 分钟**（`7,460 s`） | **≤ 75 分钟**（`≤ 4,500 s`） | **≤ 55 分钟**（`≤ 3,300 s`） |
| 篇均自动耗时 | **6.2 分钟/篇** | **≤ 3.75 分钟/篇** | **≤ 2.75 分钟/篇** |
| 空枢纽 `list_hubs({workspace:"agent"})` | `9.65 s` | 热态 RPC `< 0.10 s`（SQL 约 `1 ms`） | `< 0.05 s` |
| `list_broken_links({workspace:"agent"})` | `15.79 s` | 热态 `< 2.0 s` | `< 0.8 s` |
| `book_structure_candidates` SQL | 热态 `3.13 s` / 冷态 `14.16 s` | `< 0.03 s`（实测 `4–18.5 ms`） | `< 0.02 s` |
| 同修订号单书审计（第 2–20 本） | `~30–45 s/篇` | 中位数 `< 4.0 s` | `< 2.0 s` |
| `post-dialogue-apply`（20 篇批次，1 个正例头卡） | `881 s`（`14m41s`） | `< 45 s`（0 链接头卡 0 次档案 RPC） | `< 20 s` |
| 兄弟书追加导致的 Bridge `partial` 级联 | **12 / 20 篇** | **0 / 20 篇** | **0** |

---

## 2. 实证基线与根因证据

### 2.1 20 篇实测批次自动流程耗时分布（合计 `7,460.0 s` / `124.3 分钟`）

提取自父会话 20 篇 `/zt-econ-digest-swarm` 完整日志（55 个后台自动任务，`D:\zt\zt.sqlite3` 规模 `164,087` 卡 / `926,449` 链）：

| 排名 | 阶段 / 自动命令组 | 墙钟耗时 | 篇均 / 单元均值 | 已证实主导根因 |
|---:|---|---:|---:|---|
| 1 | `step6-plan`（`audit` + `coverage` + `finalize plan`，20 篇） | **902 s**（`15m02s`） | `45.1 s/篇` | 同修订号下 20 次冷态全量 `audit::run()`（`export_titles`、`list_broken_links`、`list_hubs`、`book_audit_edges`） |
| 2 | `post-dialogue-apply --audited`（30 个实证模型头卡） | **881 s**（`14m41s`） | `29.4 s/头卡` | 每个非空头卡各跑一次全库 `dialogue.mjs check` 调查 + 0 写入书仍无条件执行 `term-relink`；全程仅写 2 条链接 |
| 3 | `step6-finish` + `verify`（20 篇） | **721 s**（`12m01s`） | `36.1 s/篇` | `baker2016measuring` 1 处修复使全局 `archive_revision` 从 `368888 → 368891`，导致其余 19 篇 `no_fix` 书全部无法复用排程审计 |
| 4 | `step5a-start`（Step 4b 门禁检查 + `organize-survey`，20 篇） | **600 s**（`10m00s`） | `30.0 s/篇` | 同修订号下 20 次 `organize-survey` → `common::run_audit` |
| 5 | `step5d-bridge-apply`（`351 s`）+ 12 轮串行 Bridge 续订（`451 s`） | **802 s**（`13m22s`） | `32–56 s/轮` | 12/20 篇因兄弟书向只读目标卡追加 `跨书关联：` 而落入 `partial` + `current_context` 整树读取 |
| 6 | `step4a-apply` + `step4a-finish` + `step4b-start`（20 篇） | **412 s**（`6m52s`） | `20.6 s/篇` | `card -Step check` 文献目录读取 + `step4b-start` 60 次 PowerShell 启动 |
| 7 | `tail-lists` + `post-triage`（20 篇） | **408 s**（`6m48s`） | `20.4 s/篇` | 20 次 `term-link -PlanOnly`（`export_titles(literature)`）、`zt-check --tree`、`model-survey.mjs` 按头卡子进程扇出 |
| 8 | `post-import-apply`（20 篇）+ `post-dialogue-start`（30 头卡） | **344 s**（`5m44s`） | — | `dialogue.mjs surveyBatch` 逐棵读取 126 棵 `get_tree` + 按头卡执行 `imports.mjs` / `zt-check` |
| 9 | `step5d-term-link`（20 篇，位于 `task-5711` = `350 s` 内） | **~325 s**（`5m25s`） | `16.3 s/篇` | 20 × 3 次（`plan`、`apply`、二次 `plan`）× `export_titles(literature)`（单此项即约 `188 s`） |
| 10 | `step5c-finish`（图表）+ `step5d-bridge-start`（20 篇） | **290 s**（`4m50s`） | `14.5 s/篇` | 批量桥接计划 + 图表阶段发布 |
| 11 | `terms-merge` + `digest:start`（`231 s`）、`findings:finish` + `models-start`（`187 s`）、`explain-finish` + `prepare` + `cited list`（`158 s`）、`step4a-start`（`97 s`）、`step4b-finish`（`97 s`）、`post-report`（`91 s`） | **861 s**（`14m21s`） | — | 其中 `post-report` 耗时 `91 s`，仅 20 次 `term-link -PlanOnly` 的 `export_titles(literature)` 就占约 `63 s` |
| — | 其余较小的自动衔接步骤（Step 2/3/5a/5b/5c 等 25+ 项） | **~914 s**（`15m14s`） | — | 分散在多轮轻量批量推进中 |
| **合计** | **全部 55 个自动任务** | **7,460 s**（`124.3 分钟`） | **6.2 分钟/篇** | — |

### 2.2 线上档案库结构与只读 RPC / SQLite 实测

在 `D:\zt\zt.sqlite3`（修订号 `371588`，只读连接）上的独立复核数据：

- **卡片（`164,087`）：** agent `164,079`，human `8`；按分区：literature `109,350`（正文 `225.9 MB`）、connection `54,730`（正文 `36.3 MB`，全部存为 `idea`）、topic `7`（`1.1 KB`）；`card_title` 与 `is_restatement` 缺失数均为 `0`。
- **模型与发现卡：** 全部模型头卡 `1,854` 张，实证模型头卡 `165` 张（分布于 `73` 棵文献树），发现卡 `2,764` 张；文献树总计 `126` 棵（agent `125` + human `1`），其中 `102` 棵含模型或发现卡。
- **链接（`926,449`）：** `kind='term'` 占 `564,464` 条（`60.9%`），`NULL` `260,816` 条，其余具名关系 `101,169` 条；不同目标拼写 `80,355` 个，不同术语目标拼写 `17,926` 个，全库未解析目标拼写仅 `1` 个。
- **枢纽、主题与树锁：** 枢纽卡 `0` 张，agent 主题根 `0` 个（human 主题根 `3` 个），活跃树锁 `0` 个。

| 只读操作（以 `heckman1997matching` 为例：542 卡、7 模型、90 术语） | 实测耗时 | 拆解与根因 |
|---|---:|---|
| `export_titles({})`（全库 164k 卡） | **21,646 ms** | 纯 SQL 扫描连接 `4,076 ms`；其余耗在 822 次分块 `LockView` 查询、`address_order` 临时向量分配与 MCP 重复序列化/字节计数 |
| `list_broken_links({workspace:"agent"})` | **15,793 ms** | 仅返回 **1** 条断链；却先把 564,464 条 `kind='term'` 对应的源卡正文全部载入并解析 |
| `list_hubs({workspace:"agent"})` | **9,647 ms** | 返回 **0** 个枢纽；却执行全量 `hub_read()` 扫描 164k 卡 + 926k 链（双索引 `EXISTS` 仅 **`1 ms`**） |
| `book_audit_edges({tree:"heckman1997matching"})` | **7,208 ms** | 子查询实测：`book_structure_candidates` **热态 `3,125 ms` / 冷态 `14,160 ms`**（修复后 **`4–18.5 ms`**！）、`unattributed_inbound` `1,983 ms`、`prose_structure_addresses` `777 ms`、`cited+term` `783 ms`（单次预筛 `493 ms`）、本树关联边仅 **`228 ms`** |
| `export_titles({zone:"literature"})` | **3,127 ms** | 109,350 行；`term-link` 每本书调用 3 次 |
| `export_titles({tree:"heckman1997matching"})` SQL | **13.0 ms** | 542 行 |
| `get_tree("heckman1997matching")` | **496 ms** | 542 卡，818 KB |
| `get_tree_models("heckman1997matching", 7 heads)` | **187 ms** | 1.16 MB |
| `get_terms("heckman1997matching")` | **130 ms** | 90 行 |
| `archive_view`（空 `get_cards`） | **47 ms** | `archive_revision = 371588` |

> [!NOTE]
> 单次 RPC 微基准之和（`21.6 + 15.8 + 9.6 + 7.2 = 54.3 s`）大于批次内篇均耗时（`30–45 s`），原因包括 OS 页缓存预热、投影差异，以及默认 8 MiB 限制下裸 `zt mcp` 客户端可能在构造超限错误响应上浪费时间（`P3A-19`）。因此验收标准一律以**副本库热态重放**与完整载荷/完备性校验为准，而非简单用冷态微基准乘以 20。

---

## 3. 详细架构与算法设计——Phase 3A（核准落地范围）

Phase 3A 仅包含 **五项精炼、高收益的改动**（合计约 650–1,000 行生产代码），零表结构迁移、零新增守护进程、零协议重写。

### 3.1 `P3-1` — 核心 `zt` 只读 RPC 算法修复与单槽批量审计共享

#### `P3-1A`. `list_broken_links` — 先解析目标，再读候选源卡（`src/read.rs:2200`）

**根因：** `src/read.rs::broken()` 的 SQL 选中所有缺失目标以及全部 `kind='term'` 链接（`564,464` 行），随后在 Rust 中对每一张参与的源卡执行 `load_card` + `parse_card_text` + `LinkBody::parse`，*之后*才检查 `crate::term::is_head(&tx, address)`。

**术语头卡精确契约（`src/term.rs:292–335`）：** `head_of_with` 要求：（1）规范目标存在，（2）`card_type == CardType::Term`，（3）`term_name.is_some()`（保留 `Some("")` 与 `None` 区别），（4）末段不是正整数，（5）`parent_location(at)` 存在，且（6）直接父卡是 `term_name.is_none()` 的术语卡。**禁止**在 SQL 中另写一套字符串判定，直接复用 `crate::term::head_addresses`。

**算法（单次只读事务内）：**
1. **阶段 1 — 解析去重目标拼写（`~117–358 ms`）：**
   ```sql
   WITH targets AS MATERIALIZED (
       SELECT DISTINCT target
       FROM links INDEXED BY links_by_target
   )
   SELECT l.target,
          COALESCE(t.location, t.citation_key, i.last_address) AS canonical,
          COALESCE(t.workspace, i.owner_workspace) AS target_workspace
   FROM targets l
   LEFT JOIN cards t
       ON t.location = l.target OR t.citation_key = l.target
   LEFT JOIN card_handles h ON h.handle = l.target
   LEFT JOIN card_identity i ON i.card_id = h.card_id AND i.status = 'live'
   ```
   保留直连卡片优先于永久句柄的语义并排除已退役身份；`target_workspace IS NULL` 的拼写归入 `missing_targets`。
2. **阶段 2 — 在 Rust 中用 `crate::term::head_addresses` 判定合法术语头卡：**
   查询 `SELECT COALESCE(location, citation_key), card_type, term_name FROM cards WHERE card_type = 'term'`（约 20,510 行）送入 `crate::term::head_addresses(...)` 得到 `valid_heads`。筛选 `kind = 'term'` 中 `canonical = Some(addr)` 且 `!valid_heads.contains(addr)` 的不同拼写进入 `not_head_targets`（确保与 `missing_targets` 互斥）。
3. **阶段 3 — 仅通过 `links_by_target` 拉取真正损坏的链接出现：**
   ```sql
   WITH bad AS (
       SELECT value AS target, 'missing' AS reason FROM json_each(?1)
       UNION ALL
       SELECT value AS target, 'not_head' AS reason FROM json_each(?2)
   )
   SELECT l.source, l.ord, l.target, bad.reason
   FROM bad
   CROSS JOIN links l INDEXED BY links_by_target ON l.target = bad.target
   JOIN cards s ON s.location = l.source OR s.citation_key = l.source
   WHERE (?3 IS NULL OR s.workspace = ?3)
     AND (bad.reason = 'missing' OR l.kind = 'term')
   ORDER BY l.source, l.ord
   ```
4. **阶段 4 — 保持原渲染路径：** 仅对上述候选行执行 `load_card`、`parse_card_text`、`LinkBody::parse`、序数核对、`BrokenReason::id()`、`line_around` 以及 `crate::coord::missing_mounts(&tx, workspace)?`。

**明示契约边界（`P3A-14`）：** 旧实现因顺带解析所有合法术语链接源卡，可能偶然暴露合法链接上的索引漂移。新实现以“受信任的 `links` 索引”为前提（仍对全部候选断链源卡做严格解析核验），全库链接索引一致性诊断继续由 `zt status --check-links` 承担。

---

#### `P3-1B`. `list_hubs` — 双独立索引 `EXISTS` 空集快路径（`src/read.rs:2384`）

**根因：** 即使 `at.is_none()` 且目标工作区没有任何枢纽卡和主题根，`src/read.rs::hubs()` 仍无条件执行全库 `hub_read(&tx)`（`9.65 s`）。

**完备性证明（`src/hub.rs:2212, 2294, 2354`）：** `Graph::list` 的 `hubs`/`counts` 来自工作区枢纽卡，`entries` 及缺失主题/线路枢纽来自工作区主题根，缺失或重复总目（Register）仅在工作区至少存在一张枢纽卡时才触发。故“0 枢纽卡且 0 主题根”严格推出 `hubs: []`、`entries: []`、`missing: []`、`counts: {}`（保留完整 `limits.json()`）。

**精确 SQL（必须分成两次独立探测，禁止用单条 `OR` 扫描 `cards`！）：**
- 探测 1（命中现有部分索引 `cards_hub_register`）：
  ```sql
  SELECT EXISTS(SELECT 1 FROM cards WHERE card_type = 'hub' AND (?1 IS NULL OR workspace = ?1))
  ```
- 探测 2（坐标已安装时仅扫 153 行的 `trees` 表；旧库回退 `cards.is_topic = 1`）：
  ```sql
  SELECT EXISTS(SELECT 1 FROM trees WHERE role = 'topic' AND (?1 IS NULL OR workspace = ?1))
  ```
实测 SQL 耗时 **`1 ms`**（对比单条 `OR` 扫描热态 `594 ms` / 冷态 `11,233 ms`）。仅适用于 `at.is_none()`。

---

#### `P3-1C`. `book_audit_edges` 查询计划修复 + 单次引用预筛 + 极简单槽 `GlobalAuditSnapshot`

**1. 修复 `book_structure_candidates` SQLite 自动索引退化（`src/read.rs:1894–1901`）：**
SQLite 当前在全部 93,328 张观点卡上临时构建 `AUTOMATIC PARTIAL COVERING INDEX (card_type=? AND is_lit=? AND is_topic=?)`（热态 `3,125 ms` / 冷态 `14,160 ms`，仅返 337 行）。对**全部三个**等值条件加一元 `+` 即可禁用临时索引、恢复 `location` 范围索引，且不硬编码内部索引名、不改表结构：

```sql
-- 三个一元 `+` 用于阻止 SQLite 在全量观点卡上构建临时 AUTOMATIC PARTIAL COVERING INDEX，
-- 强制使用 location 范围索引。
SELECT c.location, book.public_key, anchor.location
FROM trees book
CROSS JOIN cards anchor
    ON anchor.location = book.public_key || '/1'
CROSS JOIN cards c
    ON c.location >= anchor.location || '|'
   AND c.location <  anchor.location || '}'
WHERE book.role = 'literature'
  AND +c.card_type = 'idea'
  AND +c.is_lit = 0
  AND +c.is_topic = 0
  AND length(c.location) > length(anchor.location) + 1
  AND substr(c.location, length(anchor.location) + 2) NOT GLOB '*[^a-z]*'
ORDER BY c.location
```
- **实测验证：** `2,685–3,125 ms` → **`4 ms`**（SQLite 3.50.4）/ **`18.5 ms`**（Node SQLite），337 行有序输出 100% 一致！
- **关键细节：** 仅对 `card_type` 加 `+` 无效（SQLite 会改建 `(is_lit, is_topic)` 临时索引）。落地时需在内置 `libsqlite3-sys`（SQLite 3.46.0）上写单测核验 `EXPLAIN QUERY PLAN`。

**2. `book_audit_term_and_cited_addresses` 单次扫描预筛（`src/read.rs:1956`）：**
**不要**拆成两次独立表扫描（实测 SQL 反而更慢：`1,231 ms` 对比 `783 ms`），改为**一次**合并扫描并加 `zt_check::cited::is_list_body` 的必要子串预筛：
```sql
SELECT COALESCE(location, citation_key), CASE WHEN card_type = 'cited' THEN text END
FROM cards
WHERE (card_type = 'cited' AND instr(text, '编号') > 0 AND instr(text, '文献') > 0)
   OR (card_type = 'term' AND term_name IS NOT NULL AND term_name <> '')
```
SQL 降至 **`493 ms`**，Rust 正文解析从 `19,645` 张引用卡降至 **`241`** 张候选卡。

**3. 保留全部连接卡参与 `workspace.unattributed`（`A4`）：**
`tools/zt-digest/src/audit/book_of.rs:65–72` 仅把 agent 文献树下的卡片归属到书，故 `54,730` 张 agent 连接卡全部属于 `workspace.unattributed` 与 `audit-addresses.txt`，不得盲目剔除。

**4. `book_audit_edges` 拆分全局/本树投影 + `zt-digest batch` 单槽不可变 `GlobalAuditSnapshot`（`R4`）：**
在 `step5a-start`、`step6-plan`、`step6-finish` 三个 20 篇阶段中，所有 20 篇均在同一个常驻 `zt-digest batch` 进程内、于**完全相同的 `archive_revision`** 上运行（60 次审计中 57 次可命中！）。
- 为 `book_audit_edges` 增加可选布尔参数 `include_workspace_facts`（默认 `true`，完全向后兼容）。设为 `false` 时仅返回 `{archive_revision, archive_identity, tree, edges, external_endpoints, workspace_facts_omitted: true}`（SQL 约 `228 ms`），跳过每篇约 `3.25 s` 的全局扫描；且只有看到显式 `workspace_facts_omitted: true` 并绑定匹配的全局快照时，调用方才允许复用全局数组。
- 在 `zt-digest` 批处理状态中仅保留**一个槽位** `Option<Arc<GlobalAuditSnapshot>>`，键仅为：
  ```rust
  struct GlobalAuditKey {
      archive_identity: Value,
      archive_revision: u64,
      check_contract: Value,
      scope_mode: String,
  }
  ```
  *（已查证 `src/tree_lock.rs:1997, 2053, 2078, 3767`：上锁、解锁、改注、记锁故障全部调用 `crate::link_index::bump_revision(conn)?`，故 `archive_revision` 已覆盖树锁变化，无需额外 `lock_generation` 字段！）*
- 仅在闭环修订围栏通过后发布该快照。
- **避免克隆 164k JSON 对象（`R4`）：** 将 `audit.rs::scoped_graph()` 中的 `tree["cards"].take()` 就地修改改为“不可变全局行切片 + 仅对本树 ~500 卡与外部端点做稀疏自有替换 + 按原序构造 `Vec<&Value>`（64 位下约 `1.25 MiB`）”，严格保留原有叠加顺序及 `bridge_counts` 的全局 peers 统计（`audit.rs:215`）。

---

#### `P3-1D`. `term-link` — 两处生产路径统一改为按书导出标题（`A1`）

**根因：** `tools/zt-digest/src/term_link.rs:490`（`plan_with`）与 `tools/zt-digest/src/term_link/apply.rs:172`（`run_with`）**两处**都调用 `export_titles({"zone": "literature"})`（`3.13 s`，109,350 行）来筛单本书地址（~500 行，`13 ms` SQL）。

**设计：** 抽取共享辅助函数 `read_book_titles(zt: &mut Zt, key: &str) -> Result<Value>`：
1. 在发起 RPC 前先跑 `is_topic_tree(key)`，保持主题树拒绝文案不变；
2. 调用 `export_titles({"tree": key, "zone": "literature"})`（**不传** `workspace: "agent"`，确保 human 文献树仍返回准确的“人类工作区”错误）；
3. 仅将 `resolve_any_tree` 可识别的“树不存在”错误映射为 `ensure_book_tree` 的原错误文案（不掩盖传输/数据库异常）；
4. 保留全部 `complete`、`count` 及标题/正文/术语修订号一致围栏。

**收益：** 在 `step5d-term-link`（60 次）、`tail-lists`（20 次）、`post-report`（20 次）等处直接省下约 **5–7 分钟**（~40–75 LOC）。

---

#### `P3-1E`. `export_titles` — 非过滤导出取消 `LockView` 分块 + 预计算自然序排序键

1. **`LockView::read`（`src/read.rs:1636`）：** 当 `tree.is_none()` 时调用 `LockView::read(&tx, None)?`（仅 2 次查活跃锁表），消除 `Some(&title_rows)` 将 164,087 行拆成 `411 × 2 = 822` 次 `IN (...)` 查询的开销（`src/tree_lock.rs:1316`）。单树导出继续保留 `Some(&title_rows)`。
2. **`address_order` 预计算排序键（`src/model.rs:446`）：** 消除 164k 行排序时每次比较都分配两个 `Vec<(u8, u64, &str)>` 的问题，改用预计算键（`sort_by_cached_key` 或索引键数组），完全保持数字值序、侧支字母先长度后字典序以及原始地址末位决胜规则。

---

### 3.2 `P3-2` — 跨修订号复用终审：**明确砍掉**

20 篇批次中 `step6-finish` 耗时 `721 s`，是因为 `baker2016measuring` 1 处修改推进了全局 `archive_revision`（`368888 → 368891`），使另 19 篇未改动书未命中 `finalize.rs:1706–1725`。

**明确拒绝跨修订号复用的原因：**
- 仅凭单书指纹**无法证明** `audit.json` 未变化：其他书或工作区改动随时可能影响本树的入向 `bridges`、`orphans`、`workspace.broken_links`、`workspace.hubs`、`workspace.unattributed`、总目分册或外部模型归属。
- 构造完备的跨修订依赖失效系统正是第二阶段已经否决的重型复杂度；而 `P3-1` 落地后，19 篇同修订号新审计总共只需 **约 40–75 秒**！
- **结论：** 保持 `finalize.rs:1706–1725` 与 `R300` 原封不动（**0 LOC**）。

---

### 3.3 `P3-3` — 证据对话加速与完整性修补

**改动文件：** `src/read.rs:1581`、`skills/zt-evidence-dialogue/scripts/dialogue.mjs`、`zt_econ_swarm_commands.py:1177–1440`。

#### 1. `export_titles` 仅在模型行附带 `level` 字段（`R2`，`src/read.rs` 约 15 LOC）
- `src/archive.rs:265` 的表约束保证 `CHECK(model_level IS NULL OR (card_type = 'model' AND model_facet IS NULL))`，且 `src/ops.rs:3354`（`card.facet.as_ref()?`）严格保证 `model_level == 'empirical' ⇒ model_facet IS NULL ⇒ get_tree.head IS NULL`。
- 在 `src/read.rs::titles()` 增选 `c.model_level`，并**仅当 `card_type == "model"` 时**输出 `"level"` 字段（无等级模型输出 `null`，避免给约 16 万张非模型卡平添 `null` 载荷）。已核查现有 `export_titles` 测试均不禁止该增量字段。
- `dialogue.mjs::surveyCorpus` 改为调用**一次** `export_titles({zone: "literature"})`（双工作区），直接识别全部 `2,764` 张发现卡与 `73` 棵树上的 `165` 个实证模型头卡，仅对这 73 棵树调用 `get_tree_models`（取代 126 次 `get_tree`）。
- **兼容兜底：** 若模型行缺少 `"level"` 属性，自动回退旧路径，绝不在旧版服务上静默发现 0 个实证模型。严格保持树序、树内序、双工作区、`--book` 模式、配对编号与 `survey_id`。

#### 2. 0 链接头卡本地账本核验 + 正例头卡单批 `check --heads`（`R3`）
- 20 篇批次中 29/30 个头卡写入了 0 条链接（未修改任何档案卡），且下游无任何脚本读取 `second/pairs.json`。
- **0 链接头卡（`applied.links.length === 0 && applied.written.length === 0`）：** 执行 **0 次档案 RPC** 的本地校验：
  1. 直接读取 `applied.json`（对非空调查头卡禁止使用 `readApplied()` 的缺文件空兜底）；
  2. 严格校验落盘结构（注意：`applied.json.errors` 是**数组** `failures`，不同于 CLI 标准输出中的整数 `errors`——`dialogue.mjs:591–595`！）：
     ```javascript
     applied.head === head &&
     Array.isArray(applied.errors) && applied.errors.length === 0 &&
     Array.isArray(applied.unverified) && applied.unverified.length === 0 &&
     !applied.verification_error &&
     Array.isArray(applied.links) && applied.links.length === 0 &&
     Array.isArray(applied.written) && applied.written.length === 0
     ```
  3. 读取一次 `judgedKeys(readJudged(judgedPath))`，断言 `unjudged(pairs, keys).length === 0`（同时堵住 `P3A-09`：原 `check()` 从未校验负例判决已落盘！）。
- **正例头卡（`applied.links.length > 0`）：** 按档案环境合并执行**一次** `node dialogue.mjs check --heads <h1,h2,...> --out <temp_dir> --json`（复用 `surveyBatch` 现有的 `swarmSlug` + 临时目录路由，不新增 `--manifest` 格式！）。单次 `withRevision` 完成端点核对与共享语料构建，待围栏成功后再落盘 `second/`，同时验证 `broken === 0`、`missing_links === 0`、`proposed_again === 0` 及 `unjudged(originalPairs, keys).length === 0`。

#### 3. 按真实写入书重链 + 写前崩溃恢复标记（`A7` / `P3A-04` / `P3A-05`）
- 删除 `zt_econ_swarm_commands.py:1408–1418` 中无条件的 `touched_books.add(key)` 以及吞掉 `applied.json` 解析错误的 `except Exception: pass`。
- **写前崩溃安全：** 因 `dialogue.mjs:545` 先提交 `edit_card`、591 行才写 `applied.json`，对任何 `same_true_count > 0` 的头卡必须按以下顺序执行：
  1. 在调用 `dialogue.mjs apply` **之前**，将可能被写入的载体书集合（合并任何历史未清算项）写入 `<post_dir>/dialogue_pending_relink.json`；
  2. 执行 `dialogue.mjs apply`，严格解析 `applied.json` 并校验 `len(applied["written"]) == j_a["written"]`；
  3. 将本头卡的新增待重链书收窄为 `applied["written"]` 实际所属文献书；
  4. 仅对 `pending_relink_books` 执行 `_zt_term_relink_and_verify`，每本收敛通过后才从标记文件中移除；
  5. 若中途崩溃导致重试时观察到 `written == 0`，写前标记仍保证不漏掉未清算的重链义务。

---

### 3.4 `P3-4` — 消除 12 篇同批兄弟书 Bridge `partial` 级联

**改动文件：** `tools/zt-digest/src/bridge/apply.rs`（`selection_states`、`apply_selected`、`verify`、`revalidate_verified`、`with_bridge_line`），直接复用 `tools/zt-digest/src/bridge/answer.rs::kind_of`。

**核心原则（`R1`）：** 用**仅追加结构重建证明**放宽只读目标卡的新鲜度校验（**零跨书兄弟报告/日志 CLI 透传**）；Phase 3A 中**载体卡保持严格校验**（不做载体变基）。

#### 精确 `compatible_target` 判定
给定基线快照（若该端点已有已验证尝试则取其最后一次 `intended_body`/`intended_book`，否则取不可变报告快照）与当前实读卡片：

1. **身份与元数据严格一致：** `address`、非空 `card_id`（无 `card_id` 的旧报告保持严格匹配）、`workspace`、`tree`、`kind`、`type`、`facet`、`emphasis`、`level`、`form`、`title`、`book`、`category` 全部逐项相等。
2. **完整模型证据下的 `model_shape` 一致（`陷阱 A`）：** 若任一侧为模型卡/分卡，必须两侧都具备真实非空 `model` 数据后再比对 `model_shape`（成员及五类构建故障）；缺任一侧模型数据则安全退回 `stale`。
3. **基于 `with_bridge_line` 的严格仅追加重建：**
   - 用 `body_text` 统一换行符；
   - 按 `apply.rs:713–718` 同源规则确定基线插入边界：`slot = baseline_body.find("\n\n**引入**").unwrap_or(baseline_body.len())`；
   - 要求 `current_body` 精确以 `&baseline_body[..slot]` 开头、以 `&baseline_body[slot..]` 结尾，且中间新增片段非空；
   - 将新增片段按 `\n\n` 切分，逐段校验：
     - 以 `"跨书关联："` 开头，提取其后 `sentence`；
     - 用现有 `answer::NOT_PLAIN` 拒绝内嵌换行与非纯文本 Markdown/HTML；
     - 恰好包含**一条**普通 `[[target]]` 链接，且紧邻其前是 `answer::kind_of` 认可的 **14 个官方桥接关系词**之一（`对应`/`类比`、`对照`/`区别`、`例示`/`印证`/`案例`、`放宽`/`推广`、`反驳`/`批评`、`依赖`/`基于`、`特例`——`bridge/answer.rs:22–33`）；
     - 不得指向当前拟写入的 `carrier`（该情况已由前置 `already_linked` 捕获）；
   - 校验精确重建等式：从 `baseline_body` 依次调用 `with_bridge_line(&rebuilt, sentence)` 后必须**逐字节等于 `current_body`**。这天然保证原有桥接段（含重复段）无一被删、被改或重排，且非桥接正文逐字节不变。

#### 全生命周期与回读验证一致性（`A8`、`陷阱 B`）
- **`selection_states`：** 保留 `apply.rs:243–260` 的双向 `already_linked` 检查；载体卡维持严格指纹校验；目标卡接受精确指纹或 `compatible_target(...)`。
- **`apply_selected`：** 准备新尝试时，在 `attempt` 中保存可选字段 `"target_fingerprints": { "<target>": "<实测 sha256>" }`（与 `target_ids`、`model_before` 并列，不改动不可变 `proposals.json` 与 `report_id`）。
- **恢复未写入 `prepared` 尝试（`陷阱 B`）：** 若恢复一个尚未写入的 `prepared` 尝试时发现目标卡又新增了兼容桥接段（指纹与旧 `target_fingerprints` 不一致），须先废弃该未写入尝试并按新观测重建，再写入——绝不写入后再在 `verify()` 失败；已写入（`written_unverified`）或状态不明的尝试绝不变基。
- **`verify()`（`bridge/apply.rs:316–320`）：** 目标指纹按确定优先级核对：（1）同批已确认的意图指纹 `confirmed.get(&target_at)` →（2）准备期保存的 `attempt["target_fingerprints"]` →（3）历史兼容 `expected_fingerprint`。若目标在写批执行期间发生额外变更则安全失败。
- **`revalidate_verified`（`bridge/apply.rs:120`）：** 补充载体与目标的 `card_id` 校验（堵住 `P3A-10`：防止同地址删卡重建后伪装为已验证关系）。

---

### 3.5 `P3-5` — 必做安全修补与极简计时

1. **保护 `tail-lists` 文献根卡编辑（`zt_digest_swarm_core.py:7232`，`A10`）：** 对 `<book_key>` 根卡的 `edit_card` 传入观测 `base`（`root_card["text"]`）或 `base_fingerprint` + `card_id`，消除并发更新丢失风险。
2. **复用 `ZT_TIMING=1` 粗粒度计时（`R6`）：** 直接使用 `tools/zt-digest/src/zt.rs:146::timing()` 增加 5 个粗粒度阶段计时（`audit.global`、`audit.book`、`audit.check`、`bridge.apply`、`dialogue.check`，约 20 LOC），不新建遥测框架。

---

## 4. Phase 3B — 性能门控后续项（仅当 3A 后 20 篇仍 >60 秒时才实施）

在基于副本库完成 Phase 3A 实测之前，**不得**提前实施以下候选；仅当实测证明单项在 20 篇批次上仍超过 **60 秒** 时按需推进：

| 编号 | 候选项 | 预计节省 | 触发门槛 |
|---|---|---:|---|
| `P3B-1` | `bridge/apply.rs:174::current_context` 改由 `get_cards(view:"text")` 构造端点摘要，避免每次 apply 前后整树读取所有端点树（参考 `bridge.rs::projection_context`） | `80–200 s` | 3A 后 `step5d-bridge-apply` > `90 s` |
| `P3B-2` | `model-survey.mjs` 改为 `get_tree_models` + 多头卡 `imports.mjs check-plan` + `zt-check` 合并 `Stage::Final` 与 `skip_shared`（严禁复用 `Stage::Restructure` 冒充 `Stage::Final`！） | `75–200 s` | 3A 后 `post-triage` + `post-import` > `120 s` |
| `P3B-3` | `card.rs::invoke_scoped_audit_once` 同修订号共享不可变文献目录 | `40–110 s` | 3A 后 `step4a` > `90 s` |
| `P3B-4` | `tools/zt-digest/src/model/context.rs::fetch_other_catalogue_trees` 跳过会被丢弃的连接树行 | `10–45 s` | 3A 后 `models-start` 冷目录 > `60 s` |
| `P3B-5` | `src/mcp.rs:400` 计数写入器字节限额校验 & `src/read.rs::trees`（`list_trees`）分组统计 | `20–80 s` | 3A 后 `export_titles` / `list_trees` 仍 > `60 s` |

---

## 5. Antigravity ↔ GPT-6.3-Astra 两轮对抗式评审记录

本设计经 Antigravity 与 **GPT-6.3-Astra**（`high` 推理强度，`standard` 档位）在 `E:\zet` 基线 `9307c026` 与只读 `D:\zt\zt.sqlite3` 上完成两轮完整对抗式核验后最终收敛。

### 5.1 采纳的 Astra 关键缺陷与算法发现（全部经本地代码复核）

| 编号 | Astra 发现（已逐文件核实） | 处理结论 |
|---|---|---|
| `A1` | 查出 `term-link` 第二处全局标题导出调用点 `tools/zt-digest/src/term_link/apply.rs:172` | **采纳**（`P3-1D`） |
| `A2` | `list_hubs` 必须分两次独立索引 `EXISTS`（`1 ms`），禁止单条 `OR` 扫描（热态 `594 ms` / 冷态 `11.2 s`） | **采纳**（`P3-1B`） |
| `A3` | `list_broken_links` 须直接复用 `src/term.rs::head_addresses`（保留 `Some("")` vs `None`）并明示受信任索引边界 | **采纳**（`P3-1A`） |
| `A4` | 54,730 张 agent 连接卡全部属于 `workspace.unattributed`（`book_of.rs:65–72`），不可盲目剔除 | **采纳**（`P3-1C`） |
| `A5` | 否决 `P3-2`（跨修订号复用终审）：单书指纹无法保证全局/入链/桥接一致性 | **采纳并砍掉**（`P3-2`） |
| `A6` | `LockView::read(&tx, Some(164k))` 触发 822 次查询（`tree_lock.rs:1316`）+ `model.rs:446::address_order` 每次比较分配向量 | **采纳**（`P3-1E`） |
| `A7` | 对话模块四处隐患：`check()` 漏检负例落盘、`applied.json` 静默吞异常、`applied.json.errors` 实为数组而非整数、崩溃恢复标记必须**写前**落盘 | **采纳**（`P3-3`） |
| `A8` | 桥接模块多项隐患：裸 `without_bridge_lines` 会掩盖删改；`bridge/answer.rs:22–33` 官方词表为 14 词（`例示/印证/案例`、`特例`，非 `例证`/`特化`）；`verify()` 需保存 `target_fingerprints`；陷阱 A（强制双方真实模型证据）与陷阱 B（重验恢复的 `prepared` 尝试）；`revalidate_verified` 补 `card_id`；保持载体严格 | **采纳**（`P3-4`） |
| `A9` | `bridge/apply.rs:174::current_context` 每次写入前后整树读取全部端点树 | **采纳**（`P3B-1`） |
| `A10` | `cmd_tail_lists` 文献根卡 `edit_card`（`zt_digest_swarm_core.py:7232`）缺少基线/指纹保护 | **采纳**（`P3-5`） |
| `A11` | `model-survey.mjs:67` 按头卡子进程扇出；`--post-triage-all` 跑的是 `Stage::Restructure` 而非 `Stage::Final` | **采纳**（`P3B-2`） |

### 5.2 Antigravity 明确驳回的七处 Astra 过度设计（`R1–R7`，Astra 于第二轮全部接受）

| 编号 | 被驳回的 Astra 首轮设计 | 驳回理由（过度设计 / 过度定义） | 收敛后的极简方案 |
|---|---|---|---|
| `R1` | **Bridge 条件 4：** 向单书 `zt-digest bridge -Step apply` 透传 19 本兄弟书的 `proposals.json`/`state.json` 并逐项验签（`+70–140 LOC` + 新跨书 CLI 接口） | `bridge-apply` 从不编辑目标卡；引入跨书报告路径破坏单书 CLI 隔离性与独立重试能力 | 基于 `with_bridge_line` 的仅追加结构重建 + `answer::kind_of` + `NOT_PLAIN` + 精确 `card_id`/元数据/`model_shape`（零新 CLI 参数） |
| `R2` | **定制 `export_titles({projection: "evidence"})` 服务端新模式**（`+90–160 LOC`） | `cards.model_level` 已有表级 `CHECK` 约束（`archive.rs:265`、`ops.rs:3354`），为单个技能造专用投影子协议属于过度封装 | 在 `export_titles` 仅对模型行附带 `"level"` 字段（约 15 LOC）+ 旧服务安全回退 |
| `R3` | **对话 `check --manifest <file>` 新清单格式 + 0 链接头卡仍跑全库二次调查**（`+130–230 LOC`） | `surveyBatch` 已用 `--heads` + `swarmSlug` 路由目录；0 链接头卡未写任何卡且无下游读 `second/pairs.json` | 0 链接头卡本地核验账本（0 次档案 RPC）+ 正例头卡单批 `check --heads` |
| `R4` | **9 字段复杂叠加式审计缓存（`330–600 LOC`）+ 额外 `lock_generation` 缓存键** | 树锁变更已全部推进 `archive_revision`（`tree_lock.rs:1997, 2053, 2078, 3767`）；无需重建复杂叠加框架 | 单槽 `Option<Arc<GlobalAuditSnapshot>>` 键为 `(identity, revision, check_contract, scope)` + 借用 `Vec<&Value>` 稀疏替换本树行 |
| `R5` | **PowerShell 多书函数托管批驱动（`P3-5B`，`+120–250 LOC`）** | 将旧 PowerShell 状态机改造成可重入进程内函数并手动清状态极易引入隐蔽缺陷，且收益仅 `35–90 s`（未实测） | **彻底砍掉。** 若 3A 后 Step 4b 仍 >60 s，直接在协调器调用原生 `zt-digest` |
| `R6` | **25 字段跨语言结构化遥测模式（`§10.1`，`+80–140 LOC` 作为前置第 0 步）** | `tools/zt-digest/src/zt.rs:146` 已有现成的 `ZT_TIMING=1` | 直接复用 `ZT_TIMING=1` 加 5 个粗粒度计时点（约 20 LOC） |
| `R7` | **提前一起实施低确定性 P1/P2 项**（MCP 计数写入器、`list_trees` 改写、桥接端点改写等） | 3A 已砍去约 45–60 分钟，其余项在 3A 后的剩余占比尚未实测 | 严格执行 **Phase 3A → 副本库实测 → Phase 3B（>60 s 显著性门槛）** |

### 5.3 明确不做清单（Cut-List）

- 跨修订号审计依赖清单 / 按树修订号表结构（`P3-2`）
- 跨进程持久化审计缓存或新增后台守护进程
- 物化孤立卡表或持久化结构分类/全文检索列
- 通用桥接载体变基引擎（除非后续实测出现载体冲突瓶颈）
- 裸 `without_bridge_lines` 相等判断（会掩盖删改）
- 向 `bridge -Step apply` 透传兄弟书日志的跨书协议（`R1`）
- `export_titles({projection: "evidence"})` 定制投影子协议（`R2`）
- `dialogue.mjs check --manifest` 新格式（`R3`）
- PowerShell 函数托管批驱动（`R5`）
- 流式 MCP 协议、调高全局 MCP 响应上限或并行写档案库
- 从审计中盲目剔除连接卡（`A4`）

---

## 6. 实施顺序与验证方案

### 6.1 Phase 3A 实施顺序（合计约 650–1,000 行生产代码）

| 顺序 | 工作项 | 涉及文件 | 预估 LOC | 风险 |
|---:|---|---|---:|---|
| 1 | `P3-1B`：`list_hubs` 双独立 `EXISTS` 空集快路径 | `src/read.rs` | 35–60 | 低 |
| 2 | `P3-1D`：`term-link` 两处生产路径改为单书标题导出 | `tools/zt-digest/src/term_link.rs`、`term_link/apply.rs` | 40–75 | 低 |
| 3 | `P3-1E`：`LockView::read(&tx, None)` + `address_order` 预计算排序键 + `export_titles` 模型行附带 `level` | `src/read.rs`、`src/model.rs` | 55–105 | 低 |
| 4 | `P3-1A`：`list_broken_links` 候选先行解析 | `src/read.rs` | 100–160 | 中 |
| 5 | `P3-1C`：`book_structure_candidates` 三个一元 `+`、单次 `cited+term` 预筛、`include_workspace_facts`、单槽 `GlobalAuditSnapshot` | `src/read.rs`、`src/mcp.rs`、`tools/zt-digest/src/audit.rs`、`batch_runner.rs` | 200–320 | 中 |
| 6 | `P3-3`：对话 `level` 发现、0 链接本地账本校验、`check --heads` 批校验、真实写入重链与写前恢复标记 | `skills/zt-evidence-dialogue/scripts/dialogue.mjs`、`zt_econ_swarm_commands.py` | 160–260 | 中 |
| 7 | `P3-4`：Bridge 目标仅追加重建（`with_bridge_line` + `answer::kind_of`）、`verify()` 校验 `target_fingerprints`、陷阱 A/B、`revalidate_verified` 补 `card_id` | `tools/zt-digest/src/bridge/apply.rs` | 130–200 | 中 |
| 8 | `P3-5`：保护 `tail-lists` 根卡 `edit_card` + 5 个 `ZT_TIMING=1` 粗粒度计时 | `zt_digest_swarm_core.py`、`tools/zt-digest/src/audit.rs` | 30–50 | 低 |

### 6.2 必过等价性与回归验证

1. **内置 SQLite 3.46.0 查询计划测试：** 在 Rust 测试中通过 `EXPLAIN QUERY PLAN` 断言 `book_structure_candidates` 命中 `cards` 地址范围索引（无 `AUTOMATIC PARTIAL COVERING INDEX`），且返回顺序与旧查询逐行一致。
2. **副本库差分等价套件（基于 `D:\zt\zt.sqlite3` 副本）：**
   - `list_broken_links`：在 `None`、`Agent`、`Human` 下与旧实现逐条比对出现顺序、原因、标签、上下文行与 `missing_mounts`。
   - `list_hubs`：在 `Agent`（空集快路径）、`Human`（3 棵主题树）、`None` 以及 `get_hub(at)` 下逐字段等价。
   - `export_titles`：排序、计数、树锁装饰完全一致，且仅模型行新增 `level`；覆盖 `dialogue.mjs` 面对旧服务端缺 `level` 的回退逻辑。
   - 单书 `audit`：冷缓存与热缓存产出的 `audit.json` 语义字段及全部确定性伴随文件（`audit-faults.txt`、`audit-cards.json`、`audit-addresses.txt`）完全等价；强制测试修订号递增、上锁/解锁、策略变更与切换档案库时的缓存失效。
   - `term-link`：计划、编辑、错误文案（主题键、人类工作区、缺失键、含 `_` 键）与收敛结果完全一致。
3. **Bridge 目标兼容与恢复回归夹具：** 覆盖全部 16 种边界场景——1 条与多条兄弟追加、改写旧桥接（拒绝）、删除重复桥接（拒绝）、模型卡 `**引入**` 槽位、同批目标兼载体、双向互指环、恢复 `prepared` 尝试遇新目标追加（`陷阱 B`）、同地址删卡重建（`revalidate_verified`）、缺少模型证据（`陷阱 A`）、锁卡、`already_linked` 反向对及新增模型闭合故障。
4. **Dialogue 恢复与等价夹具：** `pairs.json` / `survey_id` / 裁判消息字节一致；0 链接本地校验在 `judged-*.jsonl` 缺失记录或 `applied.json.errors` 非空数组时严格拒绝；模拟 `edit_card` 后、`applied.json` 前崩溃，验证写前 `dialogue_pending_relink.json` 在重试时仍触发重链收敛。
5. **副本库端到端计时重放：** 在副本库上开启 `ZT_TIMING=1` 重放 20 篇 `step5a-start`、`step5d-bridge-apply`、`step5d-term-link`、`step6-plan`、`step6-finish`、`tail-lists`、`post-dialogue-start`、`post-dialogue-apply`、`post-report`，并严格按 `> 60 s` 显著性门槛决定是否启动 Phase 3B。
