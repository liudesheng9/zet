# ZT GUI 性能审计与重构设计提案（整合版）

Owner: Xingtong Chen  
基线：`E:\zet`（`zt 0.71.0`，实时存档库 `D:\zt`，revision `194308`，`80,204` 张卡片，最大树 `atkinson2015lectures` 含 `6,766` 张卡片）  
范围：`src/gui.rs`, `src/gui/app.js`, `src/gui/layout.js`, `src/gui/connections.js`, `src/gui/portable.js`, `src/ops.rs`, `src/coord.rs`, `src/connection.rs`, `src/tree_lock.rs`, `scripts/gui-bench/`

---

## 执行摘要

在拥有 `80,204` 张卡片的实时存档库上，通过 Chrome 浏览器 MCP 对 `zt` GUI（`http://127.0.0.1:4717/`）进行实测与剖析，发现尽管此前已合入 `#238`–`#256` 增量修复，仍存在两类显著卡顿：

1. **首次加载耗时过长（本机热守护进程下仍 >1.5 s；冷路径更严重）：** `boot()` 将 `route()` 阻塞在 `refresh(overview)` 之后，后者会无条件拉取 **`/api/graph`（78.57 MiB / 82.38 MB）** 与 **`/api/locks`（2.88 MiB / 3.01 MB，即便当前有 0 个活跃锁）**，随后在浏览器主线程同步阻塞 **约 537 ms** 以解析 JSON 并构建全库索引（`setNodes()` / `indexNodes()`）。直接通过卡片 URL（deep link）打开时，必须先等全局刷新完成，再依次走完 `/api/card` → `/api/tree`（`9.31 MiB`）+ `/api/connection` → `/api/distant` 的串行请求瀑布流。
2. **卡片切换卡顿明显（150–465 ms+ 主线程长任务）：**
   - **跨树切换**会在 `/api/card` 返回后串行请求数 MB 的 `/api/tree`（客户端仅缓存当前单棵 `state.tree`），每次切换都要重新传输并重建整棵树的坐标与大纲结构。
   - **同树内切换**虽命中 `state.tree` 内存缓存，但仍会在每次点击时重复执行 `cardMap(rawTree)` → `setMapTree()` → `coordinateOutline()`（即 `CONN.outline()` + `ZtLayout.outline()` + 全量 `Map` 重建键映射），调用 `renderRail()` 重建 85+ 个抽屉 DOM，在 `ZtLayout.focusLens()` 中扫描整棵树的 `order` 列表，并同步重排密集 KaTeX 公式正文（如 `22|yt` 含 177 个公式，生成 8,730 个阅读器 DOM 节点），造成 **145–230 ms** 的主线程长任务。
   - **切换至 Constellation 视图**会触发 **465 ms** 主线程长任务（`sky.build()` 执行 `O(N × T)` 次 `findIndex()` 扫描与重复绘制）。

在向 Astra（`gpt-6.2-astra`，`high` 推理强度）提交结构化问题框架并完成只读代码审计后，本文整合以下四部分内容：
1. 通过 Chrome Browser MCP（`browsermcp`）采集的实测现象与量化基线；
2. 跨越 Rust 后端与 JS 前端的结构性及算法级根因审计；
3. 对 Astra 提案中 **五项过度设计（overdesign）与过度定义（overdefining）的明确驳斥与裁剪**（包括：并行新增 11 个 `/api/ui/*` 接口与服务端 `map-focus`、Constellation 的 Web Worker + 类型化数组 + 空间索引 + 缩放分片流、本机回环 Gzip/Brotli 协商 + 32 MiB JS 字节估算器 + 六时钟版本格与 `409 archive_moved`、半挂载式渐进 KaTeX 协程调度器 + 过度定义的 APM 门禁矩阵，以及新建 SQLite 物化目录表）；
4. 保持 ZT 现有架构简洁性的**四条精简、高粒度重构工作流**。

---

## 1. Chrome 浏览器实测现象（经验基线）

以下所有数据均通过 `browsermcp` 在 Chrome 中直接访问运行中的 `zt` 服务（`http://127.0.0.1:4717/`，`D:\zt`，共 `80,204` 张卡片：Human `8` 张、AI agent `80,196` 张，`0` 个活跃锁），利用 `PerformanceNavigationTiming`、`PerformanceResourceTiming`、`PerformanceObserver`（`longtask`）、`fetch` 拦截计时及 DOM 节点统计测得。

### 1.1 卡顿一：首次加载过慢

| 场景 | 观测到的网络请求与负载 | 主线程阻塞与瀑布流时序 |
|---|---|---|
| 根页面打开（`#/`，守护进程已热） | `/api/overview`（45.6 KB，3 ms）、`/api/locks`（**3.01 MB**，124 ms）、`/api/graph`（**82.38 MB / 78.57 MiB**，286 ms）、`/api/spreads`（10 ms）、`/api/connection`（12 ms） | `/api/graph` 于 `t = 497 ms` 传输结束；下一次空闲轮询 `/api/overview` 直到 `t = 830 ms` 才得以发起（传完后主线程卡顿约 333 ms）。 |
| 直接重载卡片 URL（`#/card/atkinson2015lectures/22%7Cyt`，热守护进程） | `78 ms` `/api/overview`（4 ms）→ `96 ms` 并发 `/api/locks`（**2.88 MiB**，128 ms）与 `/api/graph`（**78.57 MiB**，390 ms），于 `486 ms` 传完 → `1023 ms` `/api/card`（20 ms，0.05 MiB）→ `1077 ms` `/api/tree?id=atkinson2015lectures`（**9.31 MiB**，246 ms）+ `/api/connection`（43 ms）→ `1501 ms` `/api/distant`（13 ms） | `486 ms → 1023 ms` 之间主线程同步冻结 **约 537 ms**（解析并索引 80,204 个节点）；`1323 ms → 1501 ms` 再次阻塞 **约 178 ms**（解析 9.31 MiB 树 + 渲染 Map + 177 个 KaTeX 公式）。即使在热缓存下，首卡就绪仍 **超过 1.5 s**。 |

### 1.2 卡顿二：卡片切换卡顿

| 操作 | 触发的请求（串行瀑布流） | 主线程长任务（`>=50 ms`）与 DOM 规模 |
|---|---|---|
| 切换至 `atkinson2015lectures` 根卡（`6,766` 卡） | `/api/card`（34–42 ms）→ `/api/connection`（41 ms）+ `/api/tree`（168–187 ms，**9.31 MiB**） | **434 ms** 长任务（首次打开）/ **58 ms + 125 ms**（重开）；总 DOM `4,443` 节点。 |
| 切换至 `scheiner2022baghdad`（`4,406` 卡） | `/api/card`（36 ms）→ `/api/connection`（30 ms）+ `/api/tree`（172 ms） | **121 ms** 长任务；总 DOM `2,919` 节点。 |
| 同树跳转：`atkinson2015lectures` → `1` | `/api/card`（25 ms）→ `/api/connection`（43 ms）→ 渲染 → `/api/distant`（30 ms） | **230 ms** 长任务；总 DOM `2,733` 节点。 |
| 同树跳转：`1` → `22\|yt`（公式密集卡） | `/api/card`（26 ms）→ `/api/connection`（28 ms）→ 渲染 → `/api/distant`（24 ms） | **205 ms** 长任务；总 DOM **11,419 节点**（仅 `.reader` 含 `8,730` 节点，`177` 个 KaTeX 公式）。 |
| 同树 Map 点击：`22\|yt` → `22\|kv` | `/api/card`（25 ms）→ `/api/connection`（42 ms）→ 渲染 → `/api/distant`（28 ms） | **219 ms** 长任务；总 DOM `10,839` 节点。 |
| 浏览器后退 `Back`：`22\|kv` → `22\|yt` | 重新请求 `/api/card`（22 ms）→ `/api/connection`（32 ms）→ 重建并排版 177 个 KaTeX 公式 → `/api/distant`（24 ms） | **145 ms** 长任务；总 DOM `11,589` 节点。 |
| 切换至 `Constellation`（`acemoglu2007equilibrium`） | 无网络请求（纯前端重算） | **465 ms** 长任务（`sky.build()` + 双重绘制）。 |

---

## 2. 结构性与算法级根因审计

### 2.1 首次加载阻塞根因（`boot()` → `refresh()` → `route()`）

1. **无条件全局图加载屏障（`src/gui/app.js`）：**
   - `boot()`（`app.js:10598–10600`）先等待 `/api/overview`，再 `await refresh(overview)`，最后才调用 `route()`；且 `route()`（`app.js:2086`）在 `!state.overview` 时直接提前返回。
   - 在 `refresh()`（`app.js:2227–2335`）中，初始 `state.prints === null`，导致 `ZtLayout.changedTrees()` 判定需要拉取全量 `/api/graph`。在 80,204 张卡片下，`Summaries::graph()` 平均每张卡约 **1,027 字节**（总计 **82.38 MB**），因为每条摘要在 `links`、`kinds`、`term_use_targets`、`ordinary_and_term` 间重复输出目标地址，并携带 `excerpt`、`lock` 和 `pinned_by`。
   - 同时初始 `state.locksPrint === null`，导致 `refresh()` 并发请求 `/api/locks`（**3.01 MB**）。即便当前活跃锁为 0，`tree_lock::export_with()`（`src/tree_lock.rs`）仍会导出全部**已结束（ended）**的历史锁及 `retained_snapshot()` 成员与 Pin 记录。
   - `refresh()` 随后通过单个 `Promise.all` 等待 `[graph, fetched, list_connection_trees, reader, locks, spreads]`，接着在 `app.js:2290` 再次请求 `/api/overview` 做一致性校验，再在主线程同步执行 `setNodes()` → `indexNodes()`（`app.js:332–383`）遍历全部 80,204 个节点，并在进入具体卡片 `route()` 之前先对欢迎页执行一次 `renderAll()`。
2. **增量更新仍触发全库重索引（`src/gui/app.js`, `src/gui/layout.js`）：**
   - `spliceTrees()`（`app.js:344–352`）在 `#243` 后虽然网络层只拉取变动树，但前端仍将 `state.byTree` 中全部 80,204 个节点展平并从头重建 `indexNodes()`（`byAddress`、`inboundOf`、`termInboundOf`、`childrenOf`）。
   - `indexNodes()` 内部调用的 `ZtLayout.edgeSplit(node, true)`（`layout.js:300–309`）在 `.filter(...)` 中使用 `all.indexOf(target) === i`，对出度为 $d$ 的节点产生 $O(d^2)$ 开销。
3. **冷守护进程下 `overview()` 与 `Snapshots` 的隐性代价（`src/gui.rs`, `src/ops.rs`）：**
   - `App::overview()`（`src/gui.rs:1465–1503`）会调用 `snapshot.lifecycle.broken_links()?.len()`（`src/link.rs:569`，为统计数量而重解析正文并计算行号）、`tree_prints(snapshot)`（触发 `Snapshot::summaries()`，`src/ops.rs:2146`，序列化全库 80,204 条 JSON 摘要）以及 `locks_fingerprint()`（`src/gui.rs:2263`，执行 `tree_lock::check` 与全历史 `export_with` 后做 SHA-256）。
   - 因此，即便前端移除 `/api/graph`，冷启动时的 `overview()` 仍会强制构建全库摘要。

### 2.2 卡片切换卡顿根因（跨树与同树）

1. **串行请求瀑布流与单树缓存（`src/gui/app.js:2116–2195`）：**
   - `readSelection()` 先 `await /api/card`，之后才并发 `readTree(card.tree, card.archive_revision)` 与 `connApi('list_coordinates', { at: card.address })`，随后 `commitReader()` → `renderAll()`，直到 `renderReader()` 末尾才发出 `/api/distant`。
   - 客户端仅保留当前一棵 `state.tree`，因此 `A → B → A` 往返切换必重新下载并解析数 MB 的 `/api/tree`（`atkinson2015lectures` 为 `9.31 MiB`）。
2. **同树切换仍全量重建树与坐标拓扑（`src/gui/app.js:1155–1212`, `2183–2193`）：**
   - 即便 `readTree` 命中 `state.tree` 缓存，`readSelection()` 仍无条件调用 `cardMap(rawTree)`（`app.js:1185`），重新运行 `CONN.outline(tree.coordinates)`、重建 `byId`/`byCoord`/`byHome`/`summaries` 映射、重映射每张卡的 `links`/`kinds`/`term_use_targets`/`ordinary_and_term` 以及 `coordEdges`。
   - 随后 `commitReader()` 再次调用 `setMapTree(tree)`（`app.js:1174`），重建 `state.coordinatesByCard` 并执行 `coordinateOutline(tree)` → `ZtLayout.outline()`（`layout.js:30`）+ 全量 `rekey()`。这意味着**每次同树点击卡片都要重复 $O(t + \sum k \log k)$ 的整树准备计算**。
3. **服务端 `/api/card`、`/api/tree`、`/api/connection` 的冗余计算（`src/gui.rs`, `src/ops.rs`, `src/connection.rs`）：**
   - **每次读卡全库线性扫描（`src/ops.rs:2402`）：** `Snapshot::sides(card)` 对每张普通卡都会执行 `self.cards.iter().filter(...)` 扫描 **全部 80,204 张卡**并构造全部 `Value`，随后 `App::card()`（`src/gui.rs:1831`）却丢弃除 `sides[0]` 以外的所有元素。
   - **先全量构造再截断（`src/gui.rs:1780–1798`）：** `App::card()` 先构造完整的 `inbound`、`reverse_links`、`term_uses` JSON 数组及全部 `near`，再切片至 `50` / `<= 16`。
   - **`tree_raw()` 双重加载 `TreeShape`（`src/gui.rs:1511–1629`）：** `map_coordinates()` 与 `connection::tree_coordinates()` 各自从 SQLite 加载一次 `TreeShape`；且 `cards` 与 `coordinates` 重复传输标题与地址。
   - **每次点卡通过 `list_coordinates()` 重建整棵宿主 `TreeShape`（`src/connection.rs:3855`）：** 每次切换都会调用 `/api/connection` (`list_coordinates`)，而它会为卡片所在的每个宿主树调用 `shape_of(conn, &host.0)`——仅为生成 1 个坐标徽章就构建 `6,766` 行的 `TreeShape`。
4. **前端布局、边栏、阅读器与 Constellation 的主线程开销：**
   - **`ZtLayout.focusLens`（`layout.js:122–272`）：** 尽管 `WINDOW_CAP = 30` 将输出限制在约 23–40 个节点，但列宽扫描仍遍历全部 `tree.order`（`atkinson` 为 `6,766` 项），`place()` 仍逐个遍历被折叠的隐藏兄弟节点以累加 `tree.size.get(kid)` 并填充每个隐藏节点的 `bundleOf`，`pathTo()` 则反复使用 `path.unshift(at)`。
   - **`renderRail()`（`app.js:2965–3003`）与 `renderTopbar()`（`app.js:3013`）：** 每次切卡的 `renderAll()` 都重建 85+ 个抽屉按钮及右键菜单；面包屑每次都要新建 `Map`。
   - **`typeset()` 与阅读器 DOM（`app.js:483–494`, `5906`）：** 每次访问卡片均同步对所有 `.math-inline`/`.math-display` 执行 `katex.render(..., { output: 'htmlAndMathml' })`（无公式缓存、无卡片 DOM 片段缓存），使 `22|yt` 生成 8,730 个 `.reader` 节点；此外长表格折叠在写入前先解析全部 HTML 行。
   - **`sky.build()`（`app.js:5290–5390`）：** 在 80,204 节点循环内调用 `overview.trees.findIndex()`（$O(N \times T)$），复制 8 万个完整对象，经 `show()`/`fit()` 双重绘制，且在隐藏状态也触发 `invalidate()`。

### 2.3 `#240–#256` 已解决范围与遗留缺口

| 既有修复 | 已交付能力 | 遗留结构性缺口 |
|---|---|---|
| `#239`–`#242` | 兄弟窗口（`WINDOW_CAP=30`）、键控 Map 更新、视口裁剪、纯 transform 缓动、列表折叠、`sides[0]` 精简 | `focusLens` 仍扫描全树 `order` 与隐藏兄弟；每次点击仍重建 `cardMap`/`outline`、KaTeX 与 Rail；`Snapshot::sides` 仍扫描 8 万张卡 |
| `#243`–`#246` | 快照摘要缓存、按树指纹增量刷新、4 线程 GUI 池、有界基准脚本 | 首次加载仍下载 82 MB `/api/graph`；`spliceTrees()` 仍全库重索引；`/api/tree` 仍为 9.3 MiB 且无跨树缓存 |
| `#247`–`#256` | 线性 `term_rows`、惰性 `term_meanings`、单飞快照构建、请求中止/序号防回跳、等待态 UI、`locks_fingerprint`、`inbound` 前 50 条 | `locks_fingerprint` 与 `/api/locks` 仍序列化 3 MB 历史锁；`App::card()` 仍先构造完整数组再截断；`list_coordinates` 每次切卡加载完整 `TreeShape` |

---

## 3. 对 Astra 过度设计与过度定义的驳斥与裁剪

Astra 对代码的根因诊断非常准确，但其提出的方案在传输协议、前端调度和指标约束上存在明显的**过度设计（overdesign）**与**过度定义（overdefining）**。我们明确驳回并裁剪以下五类设计：

1. **驳回：并行新建 11 个 `/api/ui/*` 接口（尤其是服务端 `GET /api/ui/map-focus`）。**
   - *Astra 原案：* 在保留旧 `/api/*` 的同时新增 `/api/ui/head`、`catalog`、`selection`、`outline`、`map-focus`、`locks/active`、`resolve`、`suggest`、`summaries`、`neighbors`、`sky` 十一套接口。
   - *驳斥理由：* 等于把 HTTP API 表面积翻倍，迫使 `src/gui.rs` 和 `portable.js` 维护两套并行路由与测试。更糟糕的是，将 `focusLens` 移至服务端（`GET /api/ui/map-focus`）会给每次折叠条展开（riffle）、连线切换或高亮带来网络往返延迟，并破坏 `ZtLayout` 与 `portable-rules.js`、`lens-bench.mjs` 共享的纯 JS 布局边界。
   - *精简方案：* 原位修复现有接口（`/api/overview`、`/api/card`、`/api/tree`、`/api/locks`）；保留 `focusLens` 在前端基于前缀和以 $O(|\text{shown}| + |\text{edges}|)$ 纯计算执行；仅增设两个轻量按需端点：`/api/resolve`（替代全局 `byAddress` 查找）与 `/api/sky`（按需加载 Constellation 数据）。

2. **驳回：Constellation 的 Web Worker + `Float32Array` 缓冲区 + 空间网格/R-Tree + 缩放分片流。**
   - *Astra 原案：* 将 `sky.build()` 迁入 Web Worker、使用类型化数组传递几何体、建立空间索引做拾取测试，并按缩放分片请求 `GET /api/ui/sky`。
   - *驳斥理由：* 全库仅 ~85 棵树与 8 万个点。`sky.build()` 耗时 465 ms 的主因是 8 万次循环中的 $O(N \times T)$ `findIndex()`、复制 8 万个大对象以及双重重绘（`show()` + `fit()`）。将 `findIndex()` 改为 `Map`（$O(1)$）、仅在切换至 `constellation` 模式时惰性构建并移除重复绘制，即可直接解决该卡顿，无需引入 Worker 序列化通信与分片流协议。

3. **驳回：`tiny_http` Gzip/Brotli 内容协商、32 MiB JS 字节预算估算器、六时钟版本格与 `409 archive_moved`。**
   - *Astra 原案：* 在 `tiny_http` 实现 `Accept-Encoding` 压缩协商、`Vary` 与 ETag 缓存；在前端实现基于字节估算的 "32 MiB LRU"；并引入 `archive_id`、`catalog_version`、`outline_version`、`projection_version`、`features_version`、`active_locks_version` 六个独立版本令牌及 `409 archive_moved` 协议。
   - *驳斥理由：* 在 `127.0.0.1` 本地回环上，40 KB 响应本身只需 **3 ms**；82 MB 问题的解法是**不发送 82 MB**，而非压缩它。JS 无法准确测量对象内存占用，“32 MiB 估算”纯属脆弱猜测，用**固定计数 LRU（如 `MAX_PREPARED_TREES = 6`）**仅 10 行代码且确定可控。同理，现有 `archive_revision`、单树 `fingerprint` 和 `locks` 指纹已足以维持一致性，不需要复杂的六时钟版本格。

4. **驳回：半挂载式渐进 KaTeX 协程调度器与过度定义的 APM 门禁矩阵。**
   - *Astra 原案：* 只先挂载标题与首屏正文块，剩余块通过可取消的 `rAF` 预算分片排版并同时保证 `Ctrl+F`、打印、折叠与无障碍语义；另外要求 10 个服务端计数器、8 个浏览器时间点标记以及硬编码的 `p95 ≤ 100 ms` / `≤ 256 KiB` 发布门禁表。
   - *驳斥理由：* 半挂载 DOM 会直接破坏浏览器原生 `Ctrl+F` 页内查找、锚点跳转以及 `wireMarkdown`/`wireUnitReader` 挂载契约，并在快速 `Back` 时制造竞态风险。应先采用零风险、高回报的简洁手段：（a）按 `(tex, displayMode)` 缓存 **KaTeX 渲染结果**；（b）缓存最近 8 张卡片的**已渲染阅读器 DOM 片段**（让 `Back` 回到 `22|yt` 近似零耗时）；（c）对正常流布局的 `.md > *` 块启用 `content-visibility: auto` 跳过视口外公式排版/绘制。测试与验收也应基于确定性结构不变量（如启动零 `/api/graph`、同树零 `/api/tree` 与 `outline()`）与 `scripts/gui-bench/` 阈值，避免过早引入繁琐的 APM 遥测体系。

5. **驳回：在 SQLite 中新增物化目录表与 Schema 迁移。**
   - *Astra 原案：* 在 SQLite 事务中维护目录聚合表或外部物化投影缓存。
   - *驳斥理由：* `GuiSnapshot` 已将全库卡片持于内存中，且对 ~85 个树根执行索引 SQL 查询仅需数毫秒。直接在 `GuiSnapshot` 上惰性计算轻量目录聚合（不再触发 `Snapshot::summaries()` 或 `broken_links()` 正文重解析），即可完全避免数据库迁移与写路径触发器负担。

---

## 4. 最终整合设计方案

### 总体架构

```mermaid
flowchart LR
    subgraph Boot["快速首屏加载（移除 82 MB 图与 3 MB 锁历史）"]
        B1["boot()"] -->|并发| OV["GET /api/overview（精简：树元数据 + broken_count + active_locks）"]
        B1 -->|若为卡片直链| SEL["GET /api/card?at=...&places=1"]
        B1 -->|若树未缓存| TR["GET /api/tree?id=...（精简）"]
    end
    subgraph Switch["高速卡片切换（零瀑布流、已制备树复用）"]
        LRU["前端 LRU（最多 6 棵已制备树，按 tree + revision 键控）"]
        CARD_LRU["前端 LRU（最多 8 张已渲染卡片 DOM 片段 + KaTeX 公式缓存）"]
        FOCUS["ZtLayout.focusLens 基于前缀和 O(|shown| + |edges|)"]
    end
    subgraph Lazy["严格按需加载"]
        LOCKS["GET /api/locks（仅打开锁面板时请求）"]
        SKY["GET /api/sky（仅打开 Constellation 时请求）"]
        RES["GET /api/resolve（go / [[ 补全 / 祖先回退查询）"]
    end
```

### 工作流 A — 消除全局启动阻塞（`boot()`, `/api/overview`, `/api/locks`）

1. **精简 `/api/overview`（服务端 `src/gui.rs`, `src/ops.rs`, `src/tree_lock.rs`）：**
   - 冷路径下 `App::overview()` 不再强制调用 `tree_prints(snapshot)`（`Snapshot::summaries()`）来序列化全库 80,204 张卡的 JSON；改为直接从 `Snapshot` 内存字段按树统计数量与修订号，或仅对已有 `Summaries` 的树计算变更指纹，避免冷启动时一次性构造 8 万个 `serde_json::Value`。
   - 用轻量的 `broken_link_count()` 替代 `snapshot.lifecycle.broken_links()?.len()`（避免为计数而解析正文与行号）。
   - 用**仅含活跃锁的轻量摘要**（`active_locks` 与 `integrity` 状态摘要 + 锁计数代数）替代 `locks_fingerprint()` 中 3.01 MB 的 `tree_lock::export_with()` 历史导出与哈希。
2. **将 `/api/graph` 与 `/api/locks` 从 `boot()` / `refresh()` 解耦（`src/gui/app.js`）：**
   - 从 `refresh()` 启动路径彻底移除 `/api/graph` 与全库 `setNodes()` / `indexNodes()`；`spliceTrees()` 亦不再全库展平重建 8 万节点索引。
   - 从 `refresh()` 移除 `/api/locks`；抽屉与阅读器的锁标记改由 `overview.active_locks` 渲染，仅在打开锁管理面板（`lockPanel()`）时才按需请求完整 `/api/locks`（含已结束锁历史）。
   - 当 URL Hash 已指向某张卡片（`#/card/...`）时，允许 `boot()` 与 `overview` 并发启动 `route()`，卡片与树就绪即可先提交阅读器与焦点 Map，不再等待桌面抽屉或全库索引。
3. **迁移 `state.byAddress` 依赖方（`src/gui/app.js`, `src/gui.rs`）：**
   - 新增轻量 `GET /api/resolve?at=<target>`（返回 `{exists, address, workspace, title, kind, coord_id?, ancestor?}`），供 `go()`、`knownAncestor()` 与 Spread 校验使用；`[[` 自动补全与最近历史复用现有 `/api/search`。
   - 点击 Broken 胶囊时继续通过按需的 `GET /api/broken` 加载完整损坏列表。

### 工作流 B — 零瀑布流卡片切换与服务端热路径加速

1. **客户端“已制备树”LRU 缓存（`src/gui/app.js`）：**
   - 将单槽 `state.tree` 升级为计数有界 LRU（`MAX_PREPARED_TREES = 6`），键为 `(tree_id, archive_revision)`（并在单树 `fingerprint` 变动时按树失效）。
   - 缓存项中直接保存**已完成解析与映射**的 `{ rawTree, mapTree, outline, byCoordId, byHome, coordinatesByCard }`。
   - **同树内切换**（`1 → 22|yt → 22|kv → Back`）与**跨树往返**（`atkinson → scheiner → atkinson`）直接复用已制备对象——**零 `/api/tree` 请求、零 `cardMap()`、零 `ZtLayout.outline()` 重建**。
2. **消除 `/api/connection` 瀑布流（`src/gui.rs`, `src/connection.rs`, `src/gui/app.js`）：**
   - 在 `GET /api/card?places=1` 中直接内联轻量 `places` 坐标徽章列表；单张卡片通常仅有 1–3 个坐标，可通过 `coord::coordinate_path` 或单卡父链查询计算路径，**不再为单次点击加载整棵 6,766 行的 `TreeShape`**。
   - 当切换至尚未缓存的树且从地址前缀或 `overview` 已知树名时，**并发**发出 `/api/card` 与 `/api/tree`（仅在句柄重定向到另一棵树时回退补拉）。
   - 将 `/api/distant` 推迟至 `paintReader()` 完成后的异步微任务/下一帧发出，彻底移出切换关键路径。
3. **消除 `App::card()` 与 `tree_raw()` 中的服务端全库扫描（`src/ops.rs`, `src/gui.rs`, `src/connection.rs`）：**
   - **`Snapshot::sides()`（`src/ops.rs:2402`）：** 将遍历全部 80,204 张卡的 `self.cards.iter().filter(...)` 替换为基于 `self.by_address`（`BTreeMap`）的 `range(format!("{addr}|")..)` 前缀范围扫描（或每快照预建一次 `immediate_sides` 索引）。默认仅构造 `sides[0]` 的 `Value`，其余仅统计数量。
   - **`App::card()`（`src/gui.rs:1776–1798`）：** 直接读取 `Snapshot` 映射表长度作为 `inbound_count` / `reverse_count` / `term_use_count`，非全量模式下仅序列化前 `INBOUND_HEAD`（50）条，且 `inbound_near` 找满 17 个即提前终止。
   - **`tree_raw()`（`src/gui.rs:1511–1629`）：** `map_coordinates()` 与 `connection::tree_coordinates()` 复用同一次 `TreeShape` 加载，并剔除 `cards` 与 `coordinates` 之间重复的标题/地址冗余字段。

### 工作流 C — 算法与 DOM 渲染提速（`layout.js`, `app.js`, `sky`）

1. **将 `ZtLayout.focusLens` 降至 $O(|\text{shown}| + |\text{edges}|)$ 与 `edgeSplit` 降至 $O(d)$（`src/gui/layout.js`）：**
   - 在 `ZtLayout.edgeSplit(node, showTerms)`（`layout.js:300`）中用 `Set` 替代 `all.indexOf(target) === i`，消除 $O(d^2)$；`focusEdges()`（`layout.js:322`）同理改用 `Set` 查询。
   - 在 `ZtLayout.outline()`（`layout.js:30`）中为每个父节点的 `kids` 预计算 `prefixSize` 前缀和数组（`prefixSize[i+1] = prefixSize[i] + 1 + size(kids[i])`）。
   - 在 `ZtLayout.focusLens()`（`layout.js:122`）中：
     - 列宽计算仅遍历 `shown` 集合，而非扫描全树 `tree.order`（6,766 节点）。
     - `place()` 仅遍历窗口索引及链接命中的子节点，利用 `prefixSize` 差分在 $O(1)$ 内得出折叠计数与 `bundle.cards`，不再循环数千个隐藏兄弟并写入逐项 `bundleOf`；隐藏前驱的挂载检查改在父节点至多 2 个折叠区间上二分/线性判断。
     - `pathTo()`（`layout.js:80`）改用 `push` + `reverse()` 替代 `unshift`。
2. **增量更新 Rail 与面包屑（`src/gui/app.js`）：**
   - 以 `(workspace, catalogTreesKey, locksSummary)` 为键缓存 Rail DOM，同树或跨树切换卡片时**不再重建 85+ 个抽屉节点与右键菜单**，仅对新旧激活抽屉切换 `.on` 类名。
   - 顶栏面包屑直接读取 LRU 中缓存的 `byCoordId`，不再每次切卡临时构造 `Map`。
3. **阅读器 KaTeX 缓存、卡片 DOM 片段缓存与 CSS 隔离（`src/gui/app.js`, `src/gui/app.css`）：**
   - 增设按 `(tex, displayMode)` 键控的 KaTeX 结果 LRU（`MAX_KATEX = 2000`），避免重复渲染常见经济/数学符号。
   - 缓存最近 `8` 张已访问卡片的已渲染阅读器 DOM 片段（键为 `(card_id, archive_revision, authored_fingerprint)`），使 `Back`/`Forward` 与频繁往返切换接近零公式排版耗时。
   - 为 `.md > *` 正常流子块添加 `content-visibility: auto; contain-intrinsic-size: auto 80px;`（`src/gui/app.css`），让视口外的密集公式块跳过初始布局与绘制。
   - 超长生成表格（Term/Cited 列表）在插入 DOM 模板前先按前 50 行截断。
4. **轻量按需 Constellation（`src/gui/app.js`, `src/gui.rs`）：**
   - 将 `sky.build()`（`app.js:5299`）中的 `overview.trees.findIndex()` 替换为 $O(1)$ 的 `Map(tree -> index)`。
   - `sky.invalidate()` 仅置脏标记，推迟至 `state.mode === 'constellation'` 时再构建。
   - 去除 `sky.show()` 与 `sky.fit()` 的双重绘制。
   - 在从 `boot()` 移除 `/api/graph` 后，提供紧凑的按需 `GET /api/sky`（树圆盘、树间边聚合束、紧凑节点元组），仅在用户打开 Constellation 时加载。

### 工作流 D — 兼容性、分阶段实施与验证

- **离线导出（`src/gui/portable.js`, `src/gui/portable-rules.js`）：** 保持 `cards.json` 格式不变；`portable.js` 仍可在浏览器本地直接响应 `/api/resolve` 与 `/api/sky`。
- **MCP 与领域语义：** `src/mcp.rs`（`get_card`、`get_connection_tree`、`list_coordinates`、`ask_box`）及 `src/ops.rs` 现有公共行为保持完全兼容。
- **分阶段实施顺序：**
  1. *阶段一（纯前端、零接口风险）：* 客户端已制备树 LRU（`MAX=6`）跳过 `cardMap`/`outline` 重建、`layout.js` $O(|\text{shown}|)$ `focusLens` 与 $O(d)$ `edgeSplit`、Rail `.on` 增量切换、KaTeX 与卡片片段缓存、`sky` 的 `Map` 优化与延迟构建。
  2. *阶段二（服务端热路径）：* `Snapshot::sides()` 的 `BTreeMap` 范围查询、`App::card()` 真正有界序列化、`tree_raw()` 共享单次 `TreeShape`、内联轻量 `places` 坐标徽章、并发 `/api/card` + `/api/tree`。
  3. *阶段三（解除启动阻塞）：* 精简 `/api/overview`、按需 `/api/locks`、从 `boot()` 移除 `/api/graph`、新增 `/api/resolve`、解除 `route()` 对 `refresh()` 的阻塞。
  4. *阶段四（Constellation 按需接口）：* 紧凑按需 `/api/sky`。
- **验证手段：**
  - `cargo test --all-targets`（含既有单元测试及 `large_tree_tests.rs`、`browse_lag_tests.rs`、`gui_coordinates.rs`、`portable_export.rs`）。
  - 扩展 `node scripts/gui-bench/lens-bench.mjs`，校验即使在 `N = 6,766` 的树中 `focusLens` 访问节点数仍严格为 $O(|\text{shown}|)$。
  - 在隔离测试库上运行 `scripts/gui-bench/cold-card.mjs` 与 `scripts/gui-bench/probe.js`，验证：（a）`boot()` 期间零 `/api/graph` 与零 `/api/locks` 请求；（b）同树及已缓存 `A → B → A` 切换期间零 `/api/tree` 与零 `outline()` 重建；（c）热导航下不再出现 `>= 50 ms` 的主线程长任务。
