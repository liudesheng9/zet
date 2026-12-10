# ZT 高亮机制与 Model / Math 卡片高延迟问题联合设计方案（中文版）

Owner: Xingtong Chen  
基线：`E:\zet`（`zt 0.72.0`，提交 `feb10ea3`，线上归档 `D:\zt`，共 `80,204` 张卡片，其中 `stein2005real` 含 `4,687` 张卡片）  
范围：`src/model.rs`, `src/math.rs`, `src/ops.rs`, `src/gui.rs`, `src/read.rs`, `src/gui/app.js`, `src/gui/chart-frame.js`, `src/gui/app.css`, `src/gui/portable-rules.js`, `src/session.rs`

---

## 摘要

使用 Browser MCP（`browsermcp`）在 Chrome 中点击排查 `http://127.0.0.1:4717/#/card/stein2005real%2F4%7Cc%7Cd%7Ca%7Cc%7Cb` 发现：尽管此前提交 `1d279822`（`docs/gui-performance-redesign-proposal.zh.md`）已将普通卡片的读取降至 **3 ms**，但在点击浏览 **数学单元（Math unit）** 或 **模型部件（Model part）**（例如定义单元 `stein2005real/4|c|d|a|c` 下的 `非例` 部件 `stein2005real/4|c|d|a|c|b`）时，每次点击仍导致界面聚焦与高亮切换卡死 **11.5–13.9 秒**（`Theory` 卡片 `stein2005real/4|a` 耗时 **1,211 ms**，大型 256 部件经济学模型耗时 **145–240 ms**）。

实测证明瓶颈完全在 Rust 后端的模型与数学报告路径，而非前端 DOM 渲染或悬停高亮（悬停事件耗时仅 `0.0–0.3 ms`，前端渲染长任务仅 `58 ms`）：
1. `App::card()` 调用 `Snapshot::model_in()` → `model::structure_in_with()`，每次读取任何 Model 卡片或部件都会对全库 **80,204** 张卡片重算一次 `Filing::of` 与 `ModelParts::of_with`。
2. 对于数学单元，`math::unit_report()` 调用 `view.citers(head)`，而 `unit_study()` 又执行 `citers.iter().max_by_key(|c| view.citers(c).len())`。每一个引用该单元的**模型部件**（非首卡且带 facet），以及每一个引用一级引用者的模型部件，都会触发 `model::heads_with()`——在单次 `/api/card` 请求内**对全库 80,204 张卡片中的所有 `CardType::Model` 卡片反复重新解析原始 Markdown 文本**并重建成员归属图。
3. 前端 `readSelection()` 每次切卡都重新请求 `/api/card`，未复用同修订版下的读缓存；同时多个高亮交互点（`.pending-target`、单元标签悬停 `wireUnitReader`、理论看板 `theoryBoard`、放大图表 `chartSheet`、`study.open`）存在并发竞态或别名匹配缺陷。

在完成全项目高亮机制梳理、Chrome 实测，以及与 Astra（`gpt-6.2-astra`，`high` 推理强度）的只读深度讨论与代码审计后，本综合方案：
1. 给出 Chrome 实测基线与全项目高亮生命周期图谱；
2. 归纳前后端根因及 11 项经代码核验的缺陷与逻辑不一致；
3. **明确驳回并裁剪 Astra 方案中的 4 项过度设计 / 过度定义**（`Snapshot` 内的并发 single-flight LRU 首卡报告缓存、前端全形态合成缓存与点击前 `/api/overview` 预校验、为标签悬停新增 `/api/card` 查询参数、合成 8 万卡模型图压测与脆弱的亚毫秒 `p95` 发布门禁矩阵）；
4. 形成精简、可落地的**四大支柱联合设计方案**。

---

## 1. Chrome 实测现象（`browsermcp` 线上基线）

以下数据均在 Chrome 中对本地运行的 `zt` 守护进程（`D:\zt`，`80,204` 张卡片：Human `8` 张、AI agent `80,196` 张）于 `#/card/stein2005real%2F4%7Cc%7Cd%7Ca%7Cc%7Cb` 周边交互测得：

| 目标 / 操作 | 卡片类型与结构 | 请求 / 处理器 | 实测耗时 | 响应大小 / 现象 |
|---|---|---|---|---|
| `stein2005real/4|c|d|a|c|b` | 模型部件（`非例`），所属 `definition` 单元共 2 部件，`load: 8`，`discussed by 20` | `GET /api/card?at=…&places=1` | **12,851 ms** | 17,098 B；触发 `.pending-target` 与 `"The box is busy"` |
| `stein2005real/4|c|d|a|c`（地图点击） | 数学单元首卡（`definition`，`←22`） | `GET /api/card?at=…` | **13,828 ms** | 27,093 B |
| `stein2005real/4|c|d|a|c`（Model 标签点击） | 同一单元首卡（带 `places=1&via=…`） | `GET /api/card?at=…&places=1&via=…` | **11,482 ms** | 数据返回后客户端 `longtask` 仅 58 ms |
| `stein2005real/4|c|d|a|c|a` | 同单元兄弟部件（`例子`） | `GET /api/card?at=…&places=1` | **13,608 ms** | — |
| `stein2005real/4|a` | 理论卡片（`form: theory`） | `GET /api/card?at=…&places=1` | **1,211 ms** | `.theory-board` 含 103 个按钮（84 KB DOM） |
| `arrocannarsa2026flight/3|e|a|h` | 经济学模型部件（`form: null`，256 部件，20 块） | `GET /api/card?at=…&places=1` | **203 ms** | `becker2025division/3|a|a` 222 ms；`acemoglu2007equilibrium/2|a|a|f` 188 ms；`haeckl2026dont/8|a|a|b` 145 ms |
| `stein2005real/12|ai`、`4|c|d|a`、`stein2005real` | 普通 / 术语 / 树根卡片（非模型） | `GET /api/card?at=…` | **3 ms** | `12|ai` 响应达 40,305 B 仍只需 3 ms |
| 辅助接口 | `/api/places`、`/api/distant`、`/api/overview`、`/api/tree?id=stein2005real` | 常规读取 | **2–8 ms**（`tree`：**387 ms**） | `stein2005real` 含 4,687 卡；`/api/sky` 懒加载 1,029 ms（10.5 MB） |
| 前端悬停 / 开关 | 地图节点 `pointerenter`、模型看板 `pointerenter`、`Term uses` 切换 | 纯前端 JS | **0.0–0.3 ms** | 地图/看板悬停不触发 `/api/card` |

---

## 2. 全项目高亮（Highlighting）架构梳理

ZT 的高亮与视觉焦点机制分布在前端七个界面层以及终端 TUI 中：

1. **导航、聚焦与等待态高亮（`src/gui/app.js`、`src/gui/app.css`）：**
   - 在地图、阅读器芯片/链接、Model 标签栏、模型看板或理论看板点击卡片会调用 `go(address)` → `route()`。
   - `route()` 启动 `pointerLoads` 最新序号保护，中止上一个 `AbortController`，并调用 `showPending(pointer, seq)`（`app.js:2525`）：**300 ms** 后为阅读器加上 `.reader.pending`（卡片淡出并出现顶部进度铅笔线）并为目标地图节点加上 `.node.pending-target`（`box-shadow: var(--card-shadow-lift)`，`app.css:3097`）；**5,000 ms** 后加上 `.reader.slow` 与提示 `"The box is busy · fetching <address>"`。
   - `readSelection()` 返回后，`commitReader()` 提交状态并触发 `renderAll()`，同步更新所有视图的聚焦高亮：地图 `.node.focus` 与 `POINTER` 徽标（`app.css:532`）、`.edges .hot` 连线、左侧抽屉 `.drawer.on`（`app.js:3342`）、顶部面包屑、坐标印章、`.model-tab.here`、模型/理论看板焦点以及 Table 焦点。
2. **地图悬停与跨树投影高亮（`src/gui/app.js:3945, 4046`、`src/gui/connections.js:405`）：**
   - 悬停非折叠节点设置 `hovered = address` 并增量重绘 SVG 连线（`paintEdges()`），显示 `.e-link.peek`、`.e-term.peek` 及关联树交叉边（`CONN.visibleCrossings()`）。
3. **模型看板与分块看板（`src/gui/app.js:6725, 7009`）：**
   - 小型模型（`modelBoard`）为卡片分片赋予 `here`/`near`/`mid`/`far` 层级，并为当前关联的 `.mb-thread` 加上 `.hot`。
   - 分章或超过 20 部件的大型模型（`blockBoard`）在悬停时调用 `ZtLayout.blockLayout(..., { hover })` 重绘 `.mbk-ribbon.hot` 与 `.pointing-line`。
4. **理论看板（`src/gui/app.js:7970, 8044`）：**
   - `paint(focus)` 在 `pointerover`/`pointerleave` 时更新各 `.tb-unit` 的 `here`/`near`/`keep`/`far` 类与 `.tb-thread` 的 `.hot`/`.quiet` 类。
5. **放大图表与正文双向联动高亮（`src/gui/app.js:572, 726, 908`、`src/gui/chart-frame.js:168`）：**
   - 悬停正文中的 `a.zt-link[data-target]` 通过 `postMessage({ zt: 'hl', target })` 点亮图表 iframe 中的 `[data-zt]`（`.zt-hl`）；在图表内悬停 `[data-zt]` 则发回 `{ zt: 'hover', target }`，使所有在屏卡片对应的 `.card .md a.zt-link[data-target]` 加上 `.zt-lit`（`app.css:1830`）。
6. **单元标签高亮（`src/gui/app.js:7808–7872, 8256`）：**
   - `chipLabels()` 将正文中的 `(H1)`、`（C1）` 转换为 `.lchip` 标签芯片；`wireLabels()` 在悬停或键盘聚焦时切换 `.lchip.on` 并抬升包含对应标签的 `[data-labels]` 卡片（`.lchip-lift`）。在单元 Model 首卡上，`wireUnitReader()` 会在首次悬停/聚焦时调用 `Promise.all(model.parts.map(p => cardAt(p.address)))` 以填充看板芯片的 `data-labels`。
7. **Table、Constellation、术语提示与 TUI：**
   - Table（`app.js:5154, 5311`）悬停重绘 `.thread.hot/.warm/.faint`；Constellation（`app.js:5890, 6033`）在 Canvas 上重绘聚焦/悬停射线；术语链接（`app.js:8639`）在 `pointerenter`/`focus` 时定位 `.zt-term-tip`；终端 TUI（`src/session.rs:1776, 1808, 2724`）使用前景色/下划线高亮链接及反显高亮文本选区。

**为何 `stein2005real/4|c|d|a|c|b` 的点击高亮会卡死十余秒：** `.pending-target` 在 300 ms 准时亮起，但此后完全被后端 `GET /api/card` 阻塞了 11.5–13.9 秒。

---

## 3. 根因诊断与缺陷 / 逻辑不一致清单

### 3.1 后端高延迟根因（`src/gui.rs`, `src/ops.rs`, `src/model.rs`, `src/math.rs`）

1. **`Snapshot` 缺少共享 `ModelIndex`（`src/ops.rs:1996, 2401`、`src/model.rs:1349`）：**
   - `Snapshot` 虽缓存了 `model_heads` 供 `model_heads_at()` 使用，但 `Snapshot::model_in()` 直接调用 `model::structure_in_with()`，每次读取 Model 首卡或部件都对全库 **80,204** 张卡片重新构建 `Filing::of` 与 `ModelParts::of_with`（因此连 `form: null` 的经济学模型也要耗费 145–240 ms）。
2. **`unit_report` 与 `unit_study` 中的 `heads_with` 乘数级灾难（`src/math.rs:351, 386, 591, 705`、`src/model.rs:843–869`）：**
   - `unit_report` 调用 `view.citers(head)` → `view.citer(source)` → `model::heads(source, ...)` → `model::heads_with()`。只要入边来源是一张带 facet 的**模型部件**（非首卡），`heads_with` 就会**对全库 80,204 张卡片中所有 `CardType::Model` 卡片重新调用 `parse_card_text(&card.text)` 解析文本**，并重建 `Filing::of` 与 `ModelParts::of_with`。
   - 更严重的是，`unit_study`（`src/math.rs:705`）执行 `citers.iter().max_by_key(|citer| view.citers(citer).len())`，对每一个一级引用者再次统计其被引用数。`stein2005real/4|c|d|a|c` 有 8 个单元级引用者，且其中不乏被十余至二十余张部件引用的重要定理，导致单次 `/api/card` 触发数十至上百次全库 8 万卡重解析与成员重建（**11.5–13.9 秒**）。
3. **`unit_of`、`theory_report` 与 `lent_report` 的重复计算：**
   - `build_report`（`src/model.rs:2509`）调用 `view.unit_of(&read.target)` → `model::heads()`，未复用外层已算出的 `models`。
   - `theory_report`（`src/math.rs:946`）在 `structure_in_with` 内第二次构建 `Filing::of` + `ModelParts::of`，且在 `tools` 和 `users` 中多次重算 `theories_of`（导致 `stein2005real/4|a` 耗时 `1.2 s`）。
   - `lent_report`（`src/model.rs:1667`）未直接使用 `Snapshot::parsed`，而是对每个借用模型再次调用 `parse_card_text`。

### 3.2 经代码核验的缺陷与逻辑不一致

| # | 代码位置 | 缺陷 / 逻辑不一致 |
|---|---|---|
| 1 | `src/math.rs:338, 373, 424, 660, 923` vs `src/ops.rs:1951, 2004` | **Handle 句柄在数学报告中丢失：** `Snapshot::inbound` 按规范地址（canonical）建索引，但 `math::View::reads` 使用 `str::to_string` 未经过 `canonical()` 解析。指向已晋升 Handle 的链接虽可点击跳转，却从 `load`、`citers`、`unit_premises`、`tools` 与 `theory_members` 中消失。 |
| 2 | `src/math.rs:351` vs `src/math.rs:946, 1042` | **单元与理论的引用计数（load）双实现：** `unit_report` 通过 `model::heads` 解析引用者，而 `theory_report` 直接使用 `ModelParts::of`，两者与解析别名的外层 Model 报告可能不一致。 |
| 3 | `src/math.rs:262, 283` vs `src/model.rs:907` | **`section_links` 缺少代码块围栏判断：** `theory_members` / `section_links` 逐行扫描且接受 `LinkForm::Term`，而 `model::section_lines` 会跳过 `fenced_code_ranges` 且仅取普通链接。 |
| 4 | `src/model.rs:1123` vs `src/model.rs:1641` | **`lent_report` 列出已被拒绝的引入：** `单卡 [[whole_head]]` 在 `expand_with_filing` 阶段会被拒绝，但 `lent_report` 直接解析 `import_lines` 导致仍将该借用模型显示为借出对象。 |
| 5 | `src/model.rs:1768, 1942, 1951` | **`分部` 起始解析未规范化 Handle：** `parse_divisions` 与 `part_faults` 直接比较原始链接文本与规范地址，Handle 写法会丢分部或误报非主线故障。 |
| 6 | `src/math.rs:622` vs `CONTEXT.md:282`, `tests/math_units.rs:562`；`src/math.rs:705` | **需显式保留的既有语义边界：** `building_block` 当前将自身所属理论计为 1、外部引用理论各计 1（`math_units.rs:562` 已测试覆盖）；`top_user` 的 `max_by_key` 在同负载时取 Folgezettel 序最后一个引用者（含非单元卡片）。本次重构不得静默改变这两项语义。 |
| 7 | `src/gui/app.js:2539` vs `3734` | **地图等待高亮 `.pending-target` 被重绘抹除：** `setClass()` 在基础类名变化时会重写 `el.className` 并清除 `.pending-target`；且 `#/place/…` 路由需按 `coordId` 匹配节点。 |
| 8 | `src/gui/app.js:726, 798` & `chart-frame.js:168` | **放大图表高亮 `lit` 残留与别名失配：** `chartSheet.open()` 替换 iframe 时未重置 `lit`；纯字符串比对 `target` 导致 Handle 与 Home 无法互亮（`gui.rs:3608` 已在 `ZT_LINKS` 中提供 `home`）。 |
| 9 | `src/gui/app.js:8055, 8092` & `6894` | **理论/模型看板悬停覆盖与双次重绘：** 理论看板鼠标移入空白间隙会保留旧悬停，`ResizeObserver` 调用 `paint(open)` 会覆盖当前悬停；挂载时 `setTimeout(draw)` 与 `ResizeObserver(draw)` 会连续画两次。 |
| 10 | `src/gui/app.js:7830, 7858` | **单元标签悬停 `wireUnitReader` 竞态：** 首次悬停 `(H1)` 会并发发出 N 次 `/api/card` 请求，且异步回调使用全局 `document.querySelector('.mb-slip[data-at=…]')`，若期间用户切走会污染新看板；鼠标移出还会熄灭仍处于键盘焦点的芯片。 |
| 11 | `src/gui/app.js:6560, 7749, 8230` | **`study.open` 丢失 `via` 与 `cardCache` 失败删错竞态：** `study.open(card.address)` 通过 `cardAt` 重拉时未带 `via`，共享部件会退回原属模型；`cardCache` 的 `.catch()` 无条件删除 key，旧请求中止可能误删新请求。 |

---

## 4. 对 Astra 过度设计与过度定义的驳回与裁剪

Astra 的技术诊断与缺陷定位准确，但其方案中存在四处过度设计或过度定义，本文明确予以驳回并精简：

1. **驳回：在 `Snapshot` 内增设并发 single-flight 有界 LRU 首卡报告缓存（及三字段覆盖层）。**
   - *Astra 方案：* 在 `Snapshot` 内再建一套按 `(Snapshot, canonical head)` 为键、无锁并发 single-flight 协调与驱逐的首卡报告 LRU 缓存，并在返回时覆盖部件的 `models`/`facet`/`emphasis`。
   - *驳回原因：* 只要 `ModelIndex` 与 `MathIndex` 消除了 8 万卡扫描与全文重解析，如 `stein2005real/4|c|d|a|c` 这样的 2 部件单元单次构建仅需数毫秒；配合前端同修订版缓存，兄弟节点切换已是零请求（`0 ms`）。在尚未实测建完索引后的单卡组装耗时前，就向 `Snapshot` 引入复杂的并发 single-flight LRU 状态机属于过早优化。
2. **驳回：前端全形态合成缓存（统一 `places`/`text`/`sides=all`/`inbound=all`）及点击前 `/api/overview` 预校验。**
   - *Astra 方案：* 在一个缓存结构中兼容并回填多种返回形态，且当需要即时感知外部写入时在命中缓存前先请求 `/api/overview`。
   - *驳回原因：* 若命中缓存前仍要请求 `/api/overview`，每次切卡又多一次网络往返；而现有 `state.preparedTrees` 已证明“4 秒心跳 + 本端写入立即失效”完全符合 ZT 一致性模型。`text=1`（编辑）与 `sides=all`/`inbound=all`（展开更多）属于低频显式动作，直接旁路缓存即可；读缓存只需按 `(revision, address, via)` 缓存常规读（以 `places=1` 作为默认响应的超集）。
3. **驳回：为单元标签悬停新增 `/api/card?unit_labels=1` 可选查询参数。**
   - *Astra 方案：* 为保持默认 JSON 字段逐字不变而增加新查询参数。
   - *驳回原因：* 数学单元通常仅含 2–12 个部件。直接在单元首卡的 `model.math` 中附带一个仅在非空时出现的 `part_labels` 映射（约 15 行 Rust 代码），即可完全消除悬停时的 N 次 HTTP 请求，无需扩张 `/api/card` 的参数接口。
4. **驳回：双门禁字段白名单 JSON 对比框架、8 万卡合成模型图生成压测与固定 `p95 < 1 ms` / `≤ 10 ms` 发布阈值矩阵。**
   - *Astra 方案：* 搭建两阶段带差异白名单的对比框架、合成 8 万卡代表性模型图后台压测生成器，并设定跨机器脆弱的固定毫秒级 `p95` 门禁。
   - *驳回原因：* 与 `docs/gui-performance-redesign-proposal.zh.md` §3.4 一致，硬编码毫秒阈值极易受测试机负载抖动影响，独立对比脚手架也与现有 Rust 测试套件重复。验证应直接依托 `tests/model_structure.rs`、`tests/math_units.rs`、`src/gui/browse_lag_tests.rs`（配合轻量 `#[cfg(test)]` 构造计数与宽松的 CI 安全耗时上限）、`src/gui/large_tree_tests.rs` 及 `scripts/gui-bench/cold-card.mjs`。

---

## 5. 最终联合设计方案（四大支柱）

```mermaid
flowchart LR
    subgraph S["Snapshot（src/ops.rs，每归档修订版懒构建一次）"]
        MI["OnceLock&lt;ModelIndex&gt;<br/>filing, parts_by_head, heads_by_part, imports"]
        MAI["OnceLock&lt;MathIndex&gt;<br/>theories_by_unit, 懒分类链接, 记忆化 citers 与 premises"]
    end
    CARD["GET /api/card（src/gui.rs）与 read::model（src/read.rs）"] --> MI
    CARD --> MAI
    subgraph C["GUI 前端（src/gui/app.js）"]
        CACHE["cardReadCache（LRU，按 revision + address + via + places 键控）"]
        HL["同步高亮状态机<br/>由路由状态派生 pending-target、看板内局部标签、规范地址图表联动"]
    end
    CARD --> CACHE --> HL
```

### 支柱 1：Snapshot 级共享模型与数学索引（`src/ops.rs`、`src/model.rs`、`src/math.rs`、`src/read.rs`）

1. **以 `OnceLock<ModelIndex>` 替代 `Snapshot::model_heads`：**
   - 存储拥有的规范地址集合：`filed_head_by_part`、`parts_by_head`、`heads_by_part`（归档首卡优先，其余按 `address_order`）以及 `imports_by_head`（保留错误行用于诊断，并缓存合法 `Expanded` 块与闭包）。
   - 仅在首次调用 `model_heads_at` 或 `model_in` 时基于 `Snapshot::parsed` 与 `Snapshot::canonical` 懒构建一次（零 `parse_card_text` 调用；非模型卡片在构建前直接返回 `None`）。
   - `structure_in_with`、`build_report`、`lent_report` 与 `math::View` 全部复用该 `&ModelIndex`。
2. **为 `math::View` 增加 `OnceLock<MathIndex>`：**
   - 仅当模型具备 `MathForm`（`theory` 或单元）时懒初始化，普通经济学模型零开销。
   - 预计算双向理论成员索引（`members_by_theory`、`theories_by_unit`），采用跳过代码围栏的普通链接扫描与规范地址解析。
   - 记忆化单卡链接分类（`read_link_kinds_from_parsed` + `canonical`）、目标级规范 `citers(target)`（由 `Snapshot::reverse_inbound` 与 `ModelIndex` 首卡归并生成，`unit_report` 与 `theory_report` 共用），以及单元 `(premises, statement_premises)`。
   - 在单元首卡的 `unit_report` JSON 中仅于非空时输出 `part_labels`，使前端标签悬停实现零网络请求。
3. **统一 `read::model_value`（`src/read.rs:91`）：**
   - 保持 MCP 的 SQL 作用域加载不变，将其构造的 `Snapshot` 走同一套 `ModelIndex`/`MathIndex` 计算路径。

### 支柱 2：缺陷与逻辑不一致修复

1. **后端语义与 Handle 规范化修复：**
   - 将 `&|t| snapshot.canonical(t).to_string()` 传入 `math::View`，统一 `citers`、`unit_premises`、`tools`、`theories_of` 与 `theory_members` 的 Handle 解析。
   - `section_links`（`src/math.rs:283`）对齐 `model::section_lines` 的围栏跳过与普通链接规则；`parse_divisions`（`src/model.rs:1942`）在 `part_faults` 判定前规范化目标地址。
   - `lent_report`（`src/model.rs:1641`）直接消费 `imports_by_head` 中的有效展开结果（剔除被拒绝的 `单卡 [[whole_head]]`），不再调用 `parse_card_text`。
   - 显式保留并测试固化 `building_block` 与 `top_user`（同负载取最后一个 Folgezettel 序）的既有语义。
2. **前端高亮与竞态修复（`src/gui/app.js`、`src/gui/chart-frame.js`）：**
   - 在地图 `sync()` 中直接依据 `state.navigation` 派生 `.pending-target`，兼容普通地址与 `coordId` 站点。
   - `chartSheet` 在 `open()` 时重置 `lit`，并在 `chart-frame.js`（借助 `ZT_LINKS[t]?.home || t`）与 `app.js` 中按规范地址进行 `hl`/`hover` 匹配。
   - `theoryBoard` 显式追踪 `pointed`，在 resize 后重绘 `pointed ?? open`，并将 `modelBoard`/`theoryBoard` 的 `draw()` 合并进单次 `requestAnimationFrame`。
   - `wireLabels` 与 `wireUnitReader` 严格限定在当前看板容器作用域内（优先读取 `part_labels` 同步填充，兜底异步路径检查容器 `.isConnected`），并将鼠标悬停与键盘聚焦状态独立维护。
   - `study.open()` 传入当前 `card.model.head.address` 上下文，确保共享部件进入学习台时保留当前借用模型视图。

### 支柱 3：精简前端卡片读缓存（`src/gui/app.js`）

- 将 `cardCache` 改造为受控容量的 LRU 缓存（如 `MAX_CARD_CACHE = 24`），按键 `(archive_revision, address, via || '')` 缓存常规读：
  - `readSelection()` 读写 `places=1` 条目；`cardAt()` 若已存在同键的 `places=1` 条目则直接复用，否则按默认参数拉取并缓存。
  - `cardWith(card, 'text')` 与 `cardWith(card, 'inbound')` 直接旁路缓存，保证编辑与展开全部列表始终读取完整新鲜数据。
  - 可中止的导航请求保留独立的 `AbortController`，避免中断后台 `cardAt()`；`.catch()` 仅在缓存中存放的仍是同一 Promise 实例（`===`）时执行删除；任何本端写入确认或 `state.revision` 变更时清空缓存。
  - `portable.js` / `portable-rules.js` 离线适配器保持现有行为不变。

### 支柱 4：精简验证方案

1. **等价性与缺陷回归测试（`tests/model_structure.rs`、`tests/math_units.rs`、`src/read.rs`）：**
   - 对代表性 Model、Unit、Theory、共享块及 `via` 场景校验重构前后 `serde_json::Value` 完全等价。
   - 为 Handle 在 `math::View` 中的解析、围栏感知 `theory_members`、`lent_report` 拒绝整卡单卡引入、`分部` Handle 解析以及 `unit_load == theory_order.load` 增加专门单测。
2. **确定性工作量计数与耗时上限（`src/gui/browse_lag_tests.rs`）：**
   - 在 `Snapshot` 上增加 `#[cfg(test)]` 计数（`model_index_builds`、`math_index_builds`、`citers_builds`）：同修订版依次打开 首卡 → `非例` → `例子` → 首卡，`ModelIndex` 与 `MathIndex` 最多各自构建 1 次；普通卡片读取完全不触发两者构建；每个目标的 `citers` 最多构建 1 次。
   - 构造多级引用夹具（例如被高负载定理的模型部件引用的定义卡），验证热读 `/api/card` 耗时稳定在宽松的 CI 安全阈值内（如 `< 50 ms`）。
3. **前端 JS 与基准检查（`src/gui/large_tree_tests.rs`、`scripts/gui-bench/cold-card.mjs`）：**
   - 在 Node 测试中覆盖 `cardCache` 修订版/失败删错竞态、`via` 隔离与 `wireLabels` 看板作用域。
   - 在 `scripts/gui-bench/cold-card.mjs` 中补充数学单元 / 模型部件测试目标，用于实测实现前后的真实守护进程冷热延迟对比。
