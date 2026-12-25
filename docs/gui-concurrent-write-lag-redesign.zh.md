# ZT GUI 并发写入高延迟问题调查、方案与算法重构设计

Owner: Xingtong Chen  
基线：`E:\zet`（提交 `21c925e9`，`zt 0.82.0`，线上档案 `D:\zt\zt.sqlite3` 大小 `1.70 GB` / WAL `28.4 MB`，`167,898–167,919` 张卡片：Human `8` 张、AI agent 约 `167.9k` 张，`174` 棵树［`3` 棵主题树、`146` 棵文献树、`25` 棵关联树］，`202,402` 个坐标，`938,382` 条链接出现记录，`392 MiB` 卡片存储文本，`0` 个活跃锁；后台存在持续提交的 `zt-digest` / `zt mcp --scope literature` 写入进程）  
配套新特性规格：[unified-attached-subtrees-proposal.zh.md](unified-attached-subtrees-proposal.zh.md) · [unified-attached-subtrees-proposal.en.md](unified-attached-subtrees-proposal.en.md)  
范围：`src/gui.rs`, `src/ops.rs`, `src/archive.rs`, `src/link_index.rs`, `src/read.rs`, `src/connection.rs`, `src/coord.rs`, `src/coord_lock.rs`, `src/card_style.rs`, `src/spread.rs`, `src/tree_lock.rs`, `src/entry.rs`, `src/export.rs`, `src/gui/app.js`, `src/gui/connections.js`, `src/gui/portable.js`, `src/gui/portable-rules.js`, `tools/zt-digest/src/audit.rs`, `src/gui/browse_lag_tests.rs`, `src/gui/large_tree_tests.rs`, `scripts/gui-bench/`

---

## 执行摘要

在 M1–M4（`4fdaf34c`，见 `docs/gui-style-and-literature-lag-redesign.zh.md`）落地之后，我们通过 Chrome Browser MCP 对运行在 `167.9k` 卡片档案上的真实 `zt` GUI（`http://127.0.0.1:4717/`）进行了交互点击与全链路性能采证，发现当后台 `zt-digest` / `zt mcp` 持续向 `D:\zt\zt.sqlite3` 写入时，系统会陷入一种极其严重的并发写入退化现象：

1. **普通点击出现分钟级卡死与 HTTP 400 失败：** 点击带位置信息的卡片（`GET /api/card?at=acemoglu2011skills&places=1`）卡住 **`185.1 秒`（3 分 5 秒）并最终返回 HTTP 400**（`"the archive kept changing while the Card's places were read; read it again"`）；`GET /api/tree?id=acemoglu2011skills` 耗时 **`116.9 秒`**；`GET /api/places` 耗时 **`79.4 秒` → HTTP 400**；`GET /api/search` 耗时 **`71.9 秒`**；不带 Places 的普通 `/api/card` 耗时 **`46.3 秒`**；`GET /api/broken` 耗时 **`27.8 秒`**；`POST /api/connection`（`list_connection_trees`）耗时 **`10.7–22.2 秒`**；`GET /api/overview` 反复耗时 **`8.0–22.9 秒`**。在约 6 分钟的浏览过程中，`zt` 守护进程（PID `59312`）额外消耗了 **`+262.9` 秒 CPU**（`741.9 s → 1,004.8 s`），私有内存占用高达 **`3.17 GB`**。
2. **根本架构缺陷：** **当前 GUI 感知单次外部写入的代价与整个档案的规模成正比（`O(N + E)` 加全量正文解析，单次重建 `11–14 秒`），** 同时核心读接口强制要求独立的 `Snapshot` 与新开 SQLite 事务具有完全一致的全局 `archive_revision`。只要后台写入间隔短于 `11–14 秒`，读请求就会在无截止时间的等待循环中不断追赶移动的版本号、占满全部 **4 个 `zt-gui` 工作线程**并饿死所有无关接口；而前端每 4 秒一次的 `watchForChanges()` 轮询又会触发 5 并发 `refresh()` 风暴与 3 次一致性重试，进一步放大雪崩。
3. **空闲状态下的大档案性能瓶颈仍然存在：** 即使没有任何后台写入，`GET /api/search?q=growth` 仍需 **`1.86–2.22 秒`**（且每次写入都会清空 `folded` 缓存）；在 **0 个活跃锁**的情况下，`GET /api/locks` 依然返回 **`3.02 MB`**（`559 ms` + `328 ms` 主线程长任务）；`GET /api/tree?id=atkinson2015lectures` 返回 **`10.86 MB`**（`2.13 秒` + `354 ms` 长任务）；`GET /api/sky` 返回 **`26.16 MB`**（`1.78 秒` + `445 ms` 长任务，JS 堆暴涨 `+55 MB`）。

本设计方案由以下过程共同收敛而成：
- 真实 Chrome Browser MCP 现场实测（`docs/gui-lag-investigation-2026-12-25.md`）；
- 我们构建的五支柱问题框架，以及 **Astra（`gpt-6.3-astra`，高推理强度）** 在只读模式下完成的源码审计与真实 SQLite 查询实测；
- 一轮结构化反驳与收敛辩论：我们**明确反驳并剔除了五项过度设计 / 过度定义**（内存影子图库 `GuiIndex`、侵入主库的 10 表触发器日志 `gui_changes` 与请求级补丁层、将整棵大树塞入卡片接口的复合端点 `reader=1`、无法加速二字中文查询的 FTS5 `trigram` 外部侧车库，以及回环 gzip / Sky Web Worker / 四线程池 503 协议 / 16 项 APM 遥测 / 6 个里程碑膨胀），同时**采纳了 Astra 基于实测数据提出的三项关键修正**（用轻量按树汇总缓存 `CatalogCache` 支撑 Overview、保持 `list_connection_trees` 与 Overview 解耦、保留 Reader 与 Map 之间按 `tree_rev` 作用域校验的跨响应一致性）。

### 核心架构原则

> **每个 GUI 请求在单个 SQLite 读事务中读取完成该请求所需的最小充分数据。高成本派生结果独立缓存，并依据其实际依赖关系失效。并发提交不得迫使已经取得一致视图的读取重新开始。**

`ops::Snapshot` 保留给 CLI、导出及真正需要全库语义的分析操作，但**彻底退出交互式 GUI 的必经读路径**。

---

## 1. 实证基线数据

### 1.1 并发后台写入下的 Chrome 现场实测（`browsermcp`）

直接采集自运行中的 `http://127.0.0.1:4717/`（`D:\zt`，`167,898` 张卡片，后台 `zt-digest` / `zt mcp --scope literature` 活跃写入），使用 `ResourceTiming`、`PerformanceObserver`（`longtask`）及无侵入 `window.fetch` 计时包装：

| 阶段 / 用户操作 | 接口 | 状态码 | TTFB (ms) | 总耗时 (ms) | 负载大小 | 现象说明 |
|---|---|---:|---:|---:|---:|---|
| 已有用户标签页（`~4`） | `GET /api/overview` | 200 | 11,511 | **11,513** | 109.5 KB | 全量 Snapshot 重建 |
| 已有用户标签页（`~4`） | `POST /api/connection` | 200 | 18,782 | **18,783** | 16.6 KB | 阻塞于 `read_cached(true)` |
| 已有用户标签页（`~4`） | `GET /api/card?at=~4%238&places=1` | **400** | 33,504 | **33,523** | **386 B** | 3 次追赶版本失败返回 400 |
| 后台 4 秒轮询 | `GET /api/overview` | 200 | 11,608 / 13,664 / 22,881 | **11.6–22.9 s** | 110.2 KB | 连续触发全量重建 |
| 自动 `refresh()` 风暴 | `POST /api/connection` | 200 | 10,671 / 22,217 | **10.7–22.2 s** | 16.3 KB | 查询完成后仍阻塞于 `read_cached(true)` |
| 自动 `refresh()` 风暴 | `GET /api/styles?bindings=1` | 200 | 12,264 | **12,272** | 550.4 KB | 仅内容变更仍重拉全库样式绑定，且被线程池饿死 |
| 点击 `acemoglu2011skills` | `GET /api/tree?id=acemoglu2011skills` | 200 | 6,505 / 116,885 | **6.5–116.9 s** | 1.37 MB | 版本追赶 + 线程池饿死 |
| 点击 `acemoglu2011skills` | `GET /api/card?at=acemoglu2011skills&places=1` | **400** | 185,141 | **185,141** | **86 B** | 等待超 3 分钟后返回 HTTP 400 |
| 打开搜索面板（预览卡） | `GET /api/card?at=atkinson2015lectures` | 200 | 19,575 / 46,267 | **19.6–46.3 s** | 196.4 KB | 不带 `places=1` 仍被 4 线程池饿死 |
| 打开搜索面板（查位置） | `GET /api/places?ats=atkinson2015lectures` | **400** | 79,394 | **79,395** | **81 B** | 3 次追赶版本失败返回 400 |
| 搜索 `"growth"`（`entry`） | `GET /api/search?q=growth&mode=entry` | 200 | 71,909 | **71,910** | 61.7 KB | 被 4 线程池严重阻塞 |
| 点击 `1 broken` 胶囊 | `GET /api/broken` | 200 | 27,790 | **27,796** | 358 B | 线程饿死 + 全库正文重解析 |

> **测量去噪说明：** Chrome 窗口被其他窗口遮挡时会将 `requestAnimationFrame` 降频至 `1 Hz`（`1000 ms/帧`），导致合成点击的 `event.duration` 虚高至 `1.5–3.5 s`（而 JS 点击处理器实际仅 `3–18 ms`）。本文所有结论均已排除遮挡态绘制节流干扰，完全基于真实网络 TTFB/总耗时、`longtask`、载荷字节数、守护进程 CPU/内存与 SQLite 实测耗时。

### 1.2 空闲基线（无并发 Snapshot 重建时）

| 用户操作 | 接口 | TTFB (ms) | 总耗时 (ms) | 负载大小 | JS 长任务 | DOM / 堆内存 |
|---|---|---:|---:|---:|---:|---|
| 打开 `atkinson2015lectures`（`7,368` 卡） | `GET /api/tree?id=atkinson2015lectures` | 1,702 | **2,131** | **10.86 MB** | **354 ms** | 3,073 DOM / 57 MB |
| 打开 `scheiner2022baghdad~1`（`4,910` 站点） | `GET /api/tree?id=...&view=stations` | 1,366 | **1,401** | **3.23 MB** | — | 4,781 DOM / 75 MB |
| 切换 `Constellation`（`167.9k` 卡） | `GET /api/sky` | 1,171 | **1,780** | **26.16 MB** | **445 ms** | 堆 `+55 MB`（`→114 MB`） |
| 点击 `Locks`（**0 个活跃锁**） | `GET /api/locks` | 147 | **559** | **3.02 MB** | **328 ms** | 渲染全部历史锁 DOM |
| 点击 `ROOT`（桌面视图） | *（前端渲染）* | — | — | — | **142 + 118 ms** | 4,613 DOM |
| 空闲搜索（`plain`，`"growth"`） | `GET /api/search?q=growth&mode=plain` | — | **1,859** | 41.8 KB | — | 冷建 `folded` + 线性扫描 |
| 空闲搜索（`entry`，`"growth"`） | `GET /api/search?q=growth&mode=entry` | — | **2,215** | 61.7 KB | — | 叠加 restatement / entry 全扫描 |

### 1.3 线上 SQLite 只读实测（`D:\zt\zt.sqlite3`，Astra 采集）

使用只读 SQLite 连接（`query_only=ON`、内存临时表，Node SQLite 3.50.4 绑定；用于衡量相对查询计划代价，而非 Rust 生产 p95）：

- **档案实况：** `167,919` 张卡片、`174` 棵树（`3` 主题、`146` 文献、`25` 关联）、`202,402` 个坐标、`938,382` 条链接行（`83,193` 个去重目标）、`20,530` 张术语卡、`1,941` 个模型主卡、`0` 张枢纽卡（Hub）、`0` 张 `is_restatement = 1`、`0` 个空 `card_title`；`1.70 GB` 数据库中卡片正文存储总量约 **`410,893,064` 字节（约 `392 MiB`）**。

| SQLite 操作 | 热缓存实测耗时 | 架构启示 |
|---|---:|---|
| 读取全部 174 个树根节点（含标题与正文） | **48 ms** | 树清单本身极轻 |
| 全库联表按树聚合（`GROUP BY tree_id`，168k 卡） | **2,072 ms**（冷态 `2,747 ms`） | **不适合 4 秒 Overview 心跳** → 必须按树维护 `CatalogCache` |
| 全库按工作区统计（168k 卡） | **704–706 ms** | 直接由 `CatalogCache` 汇总得出 |
| 解析去重链接目标与别名（`83,193` 个目标） | **约 808 ms**（另加术语目标 `351 ms`） | **断链统计必须移出交互泳道** |
| 现有分组查询 `list_connection_trees`（`25` 棵树） | **392–414 ms**（冷态 `1,567 ms`） | **不可并入 Overview 心跳** → 保持独立并选择性缓存 |
| 索引范围读取 `acemoglu2011skills`（`966` 卡，**含正文**） | **15.6–17.5 ms**（元数据 `4.3–5.1 ms`、出链 `4.5–5.3 ms`、坐标 `1.1–1.3 ms`） | 单树直接读 SQLite 极快 |
| 索引范围读取 `atkinson2015lectures`（`7,368` 卡，**含正文**） | **135–175 ms**（元数据 `37–46.6 ms`、出链 `75–76 ms`、坐标 `6.8–7.1 ms`） | 超大树直接读 SQLite 完全可行 |
| `SELECT row_id, text FROM cards WHERE is_restatement = 1`（无索引，返回 0 行） | **371–378 ms**（`SCAN cards`） | 需要稀疏部分索引 `cards_restatement_entries` |
| `SELECT ... FROM cards WHERE card_type='model' AND model_facet IS NULL`（无索引） | **约 550 ms** | 概念词表普及后可加部分索引 `cards_model_heads` |

---

## 2. 经代码核实的问题、Bug 与逻辑不一致清单

以下每一项均已在 `E:\zet` 源码中逐行核实：

### 2.1 P0 — 并发写入下的 Snapshot 重建死循环与版本追赶饿死（`src/gui.rs`）
1. **`fresh = false` 同样会亲自启动全量重建（`src/gui.rs:1231–1257`）：** 旧 Snapshot 复用仅在 `state.building == true` 时生效。每次外部提交之后，**第一个到达的任意请求**——哪怕是 `/api/overview`、不带 Places 的 `/api/card`、`/api/styles?bindings=1`、`/api/search`、`/api/broken` 或 `list_connection_trees`——都会被迫充当重建者，原地卡死 `11–14 秒`。
2. **持续版本追赶与请求饿死（`src/gui.rs:1215–1395`）：** `Snapshots::read_cached_cancellable` 在执行昂贵的 `Snapshot::load_cancellable` *之前* 完成探针复查。当写者在 11 秒重建中途提交新版本时，重建者最终装入的 Snapshot 一落地就已经过期（装入 `rev 100`，而数据库已到 `rev 102`）；被唤醒的等待读线程立刻发现 `PRAGMA data_version` 再次前进，于是马上开启下一轮 11 秒重建（`rev 102`），周而复始且毫无总超时上限。同时，丢弃 `coherent_version == false` 临时重建结果（`src/gui.rs:1351–1369`）是为了防止原始 SQL 碰撞（见 `browse_lag_tests.rs:337,420,481`），因此不能粗暴地强行发布不确定快照，必须从读路径彻底移除全量重建。
3. **“最多重试 3 次”无法限制总延迟：** `card?places=1`（`gui.rs:2994–3025`）、`places`（`2548–2583`）、`resolve?at=place:`（`2621–2669`）、`tree_query_raw`（`2138–2187`）与 `sky_raw`（`2722–2772`）都在比较独立 SQLite 事务与 `snapshot.revision()` 不等时循环调用 `snapshots.fresh()`。单次 `fresh()` 可能连续输掉多轮重建竞争，导致一次点击卡片竟耗时 **`185.1 秒`** 后仍报 HTTP 400。
4. **`list_connection_trees` 存在完全多余的重量级同步（`src/gui.rs:3748–3790`）：** 该接口在 SQL 查询前调用 `snapshots.read_cached(false)`，在 **SQLite 查询已经拿到完整一致结果之后** 又调用 `snapshots.read_cached(true)`，仅仅为了决定是否写入 `conn_list_cache`，硬生生把已完成的结果拖慢 `10.7–22.2 秒`。
5. **4 线程通用工作池被彻底饿死（`src/gui.rs:189, 228–282`）：** `REQUEST_THREADS = 4` 将极轻交互请求与 Snapshot 等待、Tree/Sky 单飞等待（`495–528, 593–615`）、Overview 互斥锁（`1459–1468`）、锁故障写入（`3528–3542`）及 `Ask`（`read.rs:2687–2694`）混跑。4 个线程一旦被占满，连 `/api/ping` 和热缓存 `/api/card` 都会堵在 TCP 接收队列里。此外，`gui.rs:1858–1860` 在写通道断开时会退回到请求线程执行写操作，而停机时的 `join()`（`288–298`）缺少对挂起等待的取消机制。

### 2.2 P0 — SQLite 并发、WAL 与版本戳盲区
1. **持锁执行 SQLite 操作与超长 WAL 读事务：** `Snapshots::version()` 和 `probe_version_if_same()`（`gui.rs:1400–1423`）在持有共享 Snapshot 互斥锁期间操作 SQLite（`rusqlite 0.32.1` 默认 `busy_timeout = 5,000 ms`）。全量重建还将 WAL 读事务持续占用 `11–14 秒`，钉住 WAL 读水位并阻碍 checkpoint 推进。
2. **复合原始 SQL + 正常写入的版本分类盲区（`src/link_index.rs:110–152`，`src/gui.rs:1297–1319`）：** 当一次原始 SQL 改写正文之后、在下次轮询之前又发生了一次样式写入（或 Spread 保存），`content_revision = archive_revision - appearance_writes` 保持不变而 `appearance_writes` 增加，GUI 会误判为 `ReloadStyles` / `Reuse` 从而保留过时的卡片正文。此外，`gui.rs:1240,1426–1430` 把 `PRAGMA data_version` 当作单调水位线使用，超出了 SQLite 仅保证“同连接变更检测”的语义。
3. **内置 SQLite 版本安全提示（独立维护项）：** `Cargo.lock` 锁定的 `rusqlite 0.32.1` / `libsqlite3-sys 0.30.1` 内置 **SQLite 3.46.0**，处于 SQLite 官方披露的极罕见 WAL-reset 竞态范围（`≤ 3.51.2`，修复于 `3.51.3`）。当前未观察到任何损坏，但建议作为独立维护项升级依赖。

### 2.3 P1 — 跨版本撕裂与隐性全库扫描 Bug
1. **Markdown 渲染期间逐链接新建数据库连接（`src/gui.rs:4057–4077`）：** `place_href()` 对每个符合条件的坐标链接调用 `crate::open_existing_db(root)`，既把更新的数据库状态混入旧 Snapshot 渲染结果，又为每条链接付出一次建连成本。
2. **锁面板跨事务读撕裂与 GET 抢占编辑锁（`src/gui.rs:3528–3542`，`tree_lock.rs:3711–3727`）：** `tree_lock::check(&conn)` 与 `tree_lock::export_with(&conn, &integrity)` 运行在不同事务中；`GET /api/locks` 还会抢占最长 20 秒的编辑锁记录故障，且在 **0 活跃锁**时依然序列化 **`3.02 MB`** 历史已解锁记录。
3. **普通 `resolve` 混用两个版本并吞错（`src/gui.rs:2689–2702`）：** 在 SQLite 中解析坐标路径后去旧 Snapshot 中查找身份，且 `if let Ok(...)` 会把底层坐标错误静默吞掉。
4. **`spread::follow()` 遗漏 `bump_spread_writes`（`src/spread.rs:80–107`）：** 移动或删除卡片自动更新 Spread 后未递增 `spread_writes`。此前仅因每次内容变更都全量重拉 Spread 才未暴露；解耦刷新后必须补齐。
5. **JSON 解码期间吞掉 AbortError（`src/gui/app.js:276`）：** `try { data = await response.json(); } catch {}` 会把响应体读取阶段被取消的请求伪装成成功的空对象 `{}`。
6. **前端刷新放大与样式耦合（`src/gui/app.js:743–761, 4092–4241, 11440–11454, 14395–14402`）：** `watchForChanges()` → `refresh()` 在每次内容版本递增时并发 5 个请求，并在 `sameRevision(listing, overview.revision)` 不一致时整波重试最多 3 次；`needsAppearanceBindings()` 依赖 `content_revision`，导致每次纯内容写入都重下 **550 KB** `/api/styles?bindings=1`（且 `effectiveStyleIds` 与 `takeAppearanceBindings` 同样绑定 `bindingsContentRevision`，需联动改造）。此外：搜索 ticket 在 110 ms 防抖*之后*才递增（`4496–4527`）、过期搜索报错仍会弹 `fail()`（`4523`）、预览请求未取消（`4800–4816`）、锁面板重试为无界 `while` 循环（`12004–12016`）、心跳 `heartbeat()` 可重叠并发（`14325–14344`）。
7. **空闲接口中的隐性全库扫描：**
   - `/api/broken`（`gui.rs:3288`、`link.rs:599–616`）每次重解析**全库所有卡片正文**，而非复用 `src/read.rs:2216–2300` 的 `links` 索引算法。
   - `Snapshot::lexical()`（`ops.rs:3695`）在判断词项是否命中*之前*，就对全库每张卡执行 `self.parsed[&card.address]`（每次搜索 `168k` 次 `BTreeMap` 查找），仅仅为了末尾的标题长度惩罚。
   - `entry::restatement_sections()`（`entry.rs:1113–1125`）在 `is_restatement = 1` 为 **0 行**的档案上仍全扫 `167,919` 份正文。
   - `SnapshotCore`（`ops.rs:2135–2163, 2662–2693`）：虽然 `Card.text` 已是 `Arc<str>`（克隆 `Card` 不复制正文内容），但仍同时保留 `address_index` 与 `by_address: BTreeMap<String, Card>` 两套索引，并将紧凑的整型入链向量（`2538–2541`）重新展开为三份克隆地址字符串的 `BTreeMap<String, BTreeSet<String>>`（`2662–2693`）。

---

## 3. 对过度设计与过度定义的反驳及收敛决策

两模型在正式定案前逐项辩论并砍掉了全部与核心算法无关的冗余设计：

| 方案项 | 最终裁定 | 依据 |
|---|---|---|
| **常驻内存影子图数据库 `GuiIndex`**（`cards`、`outgoing`、`incoming`、`aliases`） | **反驳并撤回** | SQLite 已事务化维护 `cards`、`links`、`card_identity`、`coordinates`、`trees`、`card_styles`、`locks` 全部索引。在守护进程内存中再同步一套影子图库会引入巨大一致性负担，却无法优雅解决 Overview 与搜索问题。 |
| **主库 10 表追加式触发器日志 `gui_changes` + 截断清理 + 请求级差分叠层（`G < H` / `G > H`）** | **反驳并撤回** | 会给每一次 `zt-digest` / `zt mcp` 批量写入叠加触发器开销，在无人打开浏览器的夜间批处理时持续膨胀 WAL，且引入清理/缺口恢复/迁移复杂度。改为 **`trees.tree_rev` 定长原地计数器（仅 174 行、`O(1)` 空间、零清理）**。 |
| **复合接口 `GET /api/card?at=...&places=1&reader=1`（在卡片接口里内嵌 10+ MB 整棵树）** | **反驳并撤回** | 把 20 ms 的卡片读取和 10+ MB 的整树序列化强耦合，迫使卡片读取掉入重泳道，且破坏 `portable.js` 简洁性。保持 Card 与 Tree 独立并行，卡片先到达先渲染，地图异步挂载。 |
| **将关联树列表合并进 `GET /api/overview?connections=1`** | **撤回（采纳 Astra 实测反驳）** | 实测分组查询 `list_connection_trees` 热态耗时 **`392–414 ms`（冷态 `1,567 ms`）**，远超 4 秒心跳预算。保持其独立，移除内部两次 Snapshot 调用，改为选择性缓存。 |
| **FTS5 `trigram` 外部侧车搜索数据库** | **反驳并撤回** | **致命算法缺陷：** SQLite FTS5 `trigram` 要求词项 `≥ 3` 个 Unicode 字符，**完全无法加速二字中文核心词**（`均衡`、`制度`、`增长`、`税收`、`货币`、`模型`、`行会`），且新增跨库水位同步复杂度。改为 **按树分片折叠文本缓存（`SearchShard`）+ 可选 512 字节中英双语签名过滤器**。 |
| **回环 HTTP gzip、Sky Web Worker、四线程池 + 503 重试协议、16 项 APM 遥测、6 个里程碑** | **反驳并撤回** | 回环 gzip 与 Sky Web Worker 在既有设计中已被明确否决；其余均属过度设计。收敛为 **双读泳道（Interactive + Heavy）+ 现有 Writer 泳道**、503 仅用于 SQLite 忙/不可用、聚焦 `scripts/gui-bench/` 基准与 **4 个里程碑（M5–M8）**。 |
| **每次 4 秒轮询全量 SQL 聚合 Overview** | **修正（采纳 Astra 实测反驳）** | 实测全库联表按树聚合耗时 **`2,072 ms`**。改为轻量 **`CatalogCache`**（仅约 174 条树摘要），按 `trees.tree_rev` 增量刷新（`O(T + Σ size(d))`）。 |
| **彻底取消 Card 与 Tree 跨响应校验** | **修正（采纳 Astra 反驳）** | 独立事务并行加载 Card 和 Tree 时，若卡片恰好跨树移动会产生无效组合。保留按 **`(card_id, home_tree_id, home_tree_rev)`** 的轻量作用域兼容校验（Reader 先渲染；若不兼容仅对账一次，绝不无限重试）。 |

---

## 4. 收敛后的高效算法架构

### 4.1 总体组件模型

GUI 弃用单一巨型 `Snapshots` 缓存，改为 **单事务 SQLite 作用域读取** 搭配 **6 个小型、独立、各司其职的缓存**（各自独立短锁，严禁在持锁期间执行 SQLite I/O 或 HTTP 发送）：

```rust
struct GuiReads {
    catalog: CatalogCache,     // 约 174 条按 (tree_id, tree_rev) 复用的树摘要
    trees: TreeCache,          // 有界序列化 Tree/Station 响应缓存（6 项 + 字节上限）
    connections: ConnListCache,// 选择性关联树列表缓存（彻底解除 Snapshot 依赖）
    sky: SkyCache,             // 单份按需构建的星图序列化缓存
    search: SearchCache,       // 懒加载按树分片折叠文本缓存（+ 可选双语签名）
    broken: BrokenCache,       // 缓存的索引式断链分类与计数
}
```

**发布不变量：** 每个读请求在单个 SQLite WAL 读事务中执行（`open_gui_reader`：独立连接、注册必要 SQL 函数、`query_only=ON`、有界 `busy_timeout`、延迟读事务）。首条 `SELECT` 钉住 MVCC 视图后，任何后续并发提交**都不会破坏本次读取的一致性**；结果始终直接返回给调用方，且仅在不倒退代际的前提下更新缓存。

### 4.2 定长按树版本计数器（`trees.tree_rev`）与统一 v6 子树模式

在 M6 中执行**单次合并的 v5 → v6 `trees` 表重建**（`SCHEMA_VERSION = 6`、`WRITER_EPOCH = 6`，在 `src/archive.rs:64` 补齐 `Some("5") => coord::register_writer_epoch(&conn, 5)?` 使带围栏的 v5 档案可平滑迁移，并将 `src/coord.rs:3374` 转储排序修正为 `ORDER BY attached_tree_id IS NOT NULL, role, public_key, tree_id`）：

1. **三类顶层树统一单层附属关联子树**（详见 [unified-attached-subtrees-proposal.zh.md](unified-attached-subtrees-proposal.zh.md)）：将 `trees` 表的 `CHECK` 约束与附属触发器从 `role = 'literature'` 泛化为全部顶层树（`attached_tree_id IS NULL`：文献树 `Hart1995~k`、主题/想法树 `0~k` / `1~k`、独立关联树 `~4~k`），保障 `(tree_id, role, attached_tree_id, subtree_num)` 不可变与 `next_subtree_seq` / `tree_rev` 单调递增；同时将 `next_subtree_seq` 与 `tree_rev` 均留在 `coord_lock_tree_change` 封印列之外（`src/coord_lock.rs:104`）。
2. **仅三项极简持久化失效字段：**
   - `trees.tree_rev INTEGER NOT NULL DEFAULT 0`（`O(|trees|) ≈ 174` 行，定长原地更新，零清理、零日志缺口、零逐行触发器）；
   - `metadata.tree_revision_writes`（随内容版本同步递增，校验 `tree_rev` 维护连续性）；
   - `metadata.connection_list_writes`（仅当影响 `list_connection_trees` 可见字段时递增，使无关未挂载文献/主题卡正文编辑保持 `ConnListCache` 热缓存与子树切换栏零闪烁）。
- **写端契约（`DirtyTrees { ids: BTreeSet<String>, all: bool, connection_list: bool }`）：** 在每个受支持写事务内同时采集**变更前与变更后**的脏树 UUID，并在既有版本递增边界统一原地刷新（`UPDATE trees SET tree_rev = tree_rev + 1 WHERE tree_id IN (SELECT value FROM json_each(?1))`，罕见结构大改动直接更新全部 ~174 行）。
- **跨树依赖失效规则（保证正确性）：**
  - *创建/删除空附属子树 `P~k`*：增删 `P~k` 并递增 `connection_list_writes`；**保持无关父树 `P` 地图热缓存**（切换栏与子树计数由 `ConnListCache` 驱动）。
  - *编辑卡片正文*：归属树（Filing Home）+ 所有挂载该 `card_id` 的宿主树（查 `coordinates_by_card`）。除非改动根标题、用途、锁或计数，否则不触动 `connection_list_writes`。
  - *出链变更*：旧目标与新目标规范归属树（含晋升句柄别名）及挂载投影（确保树 `Y` 的 `inbound` 准确失效）。
  - *坐标 / 关联边 / 传送门计数变更*：源/目标宿主树 + 受影响 crossing / elsewhere 宿主树 + `connection_list_writes`。
  - *移动 / 晋升 / 改名 / 压缩 / 模型与术语结构变更 / 锁变更*：精确受影响树（含文献改名时展示父键的子树）或保守置 `all = true`。
  - *纯样式写入 / 纯 Spread 写入*：**不递增 `tree_rev` 与 `connection_list_writes`**，分别由 `appearance_writes` 和 `spread_writes` 独立追踪。
- **旧版写者与原始 SQL 安全边界：**
  - 比较 `(C₁ - C₀) == (W₁ - W₀)`（`C = archive_revision - appearance_writes`，`W = tree_revision_writes`）；若不等，立即触发保守全量缓存重置。
  - **显式声明原始 SQL 边界：** SQLite `PRAGMA data_version` 能捕获孤立的原始 SQL 修改（所有已知版本号未动但探针变化时全量重置），但任何纯计数器方案都无法在数学上区分“两次轮询之间先做原始 SQL 篡改再做正常写入”的组合（且原始 SQL 本身就会破坏 `links` / `card_title` / `is_restatement`）。任意原始 SQL 写者必须参与失效协议或走既有修复/重建索引流程；GUI GET 请求永不静默修改主库。

### 4.3 各接口算法与复杂度

| 接口 | 收敛算法 | 复杂度（168k → 500k） | 泳道 |
|---|---|---|---|
| `GET /api/card?at=...&places=1` | 单事务 `card_in_tx()`：解析目标（保留已退役 UUID 优先于引文键及永久句柄规则）、读卡片与作用域邻域、有界 `links` 头（`50`）与 `inbound_near`（`16`）、`card_places_lightweight_with_styles`、锁标注，以及同事务预解析的 Markdown `place_href` 映射（消除逐链接开库）。 | `O(deg(card) + \|places\|)`，与 `N` 无关 | Interactive |
| `GET /api/places`, `GET /api/resolve` | 单事务直接查 `card_identity`、`coordinates`、`card_handles`、`card_styles`。零 `Snapshot` 调用与零重试。 | `O(\|targets\|)` | Interactive |
| `GET /api/styles?bindings=1` | 单事务直接调用 `card_style::read_archive_styles(&tx)` 并附版本戳。零 `Snapshot` 调用。 | `O(\|bindings\|)` | Interactive |
| `GET /api/overview` | 单事务 `CatalogCache`：读 `ArchiveStamp` 与 174 行 `(tree_id, tree_rev)`；复用未变 `TreeSummary`；仅对脏树重算（主题/文献树用 `read.rs:1720–1744` 索引范围查询，关联树用 Filing 连接）；工作区总数直接由树摘要累加；附异步 `BrokenCache` 的 `broken_count` + `broken_as_of`；改用不透明版本刷新令牌替代全库正文 SHA-256。 | `O(T + Σ size(d))`（日常仅 0–1 棵脏树） | Interactive |
| `POST /api/connection`（`list_connection_trees`） | 删除两处 `snapshots.read_cached`（`gui.rs:3748,3777`）。`attached_to` 接受任意顶层树（文献、主题 `0`/`1`、独立关联 `~4` 或 UUID）。以 `(archive_id, reset_gen, connection_list_writes)` + 规范化过滤条件缓存，非阻塞写入。 | 命中 `O(1)`；冷态约 `400 ms` 走 Heavy | Interactive（命中）/ Heavy（未命中） |
| `GET /api/tree[?view=stations]` | 单事务 `tree_in_tx()`：主题/文献树用地址范围索引（`[0/, 00)`/`[1/, 10)` 安全排除 `0~1`/`1~1`；966 卡 `16 ms`，7,368 卡 `135–175 ms`），所有关联树（`~4`、`~4~1`、`1~1`、`Hart1995~1`）用 Filing 连接，外树挂载/链接用 `json_each(?1)` 批量读取；保持 `view=stations` 轻量（绝不预加载 `elsewhere`/`crossings`）；`TreeCache` 按视图模式与 `(tree_id, tree_rev)` 缓存（6 项 + 字节上限）。 | `O(K + E_K)`（文献/主题地图含重叠外树投影） | Heavy（未命中）/ Interactive（命中） |
| `GET /api/broken` 与 Overview 断链数 | 抽离 `read.rs:2216–2300` 索引目标分类（`broken_targets` + 基于 `links_by_target` 保留重数/别名/术语主卡校验的 `broken_count`）。按 `content_revision` 缓存；Overview 返回最近完成计数及 `broken_as_of`，绝不阻塞交互泳道。 | 索引扫描 `links_by_target`，仅对真断链源卡解析正文 | Heavy |
| `GET /api/locks` | 默认 `GET /api/locks?summary=1` 走 `tree_lock::active_summary`（0 活跃锁时 `< 10 KB`）+ 精简历史头；展开历史 `<details>` 时再按 `GET /api/locks?id=<n>` 懒加载成员与钉住证据。故障落盘移交 Writer 泳道，最终检查与导出共用同一事务。 | `O(\|active_locks\|)` | Interactive |
| `GET /api/distant` | 作用域 `distant_in_tx()` 复用 `read.rs:2528–2543` 词表查询；`terms.is_empty()` 时跳过模型扫描（当前线上 0 Hub 卡直接跳过）；按需建稀疏部分索引 `cards_model_heads`；Bridge 子进程严禁在 SQLite 事务内执行。 | 仅限当前卡 + 词表（及必要时的模型主卡） | Heavy |
| `GET /api/sky` | 按需 SQL 投影（仅查 `cards` 元数据不读 `text`，加 `links` 与 `coordinates`），构建期使用临时密集 `u32` 映射，序列化缓存后即刻释放；前端合并连续失效。 | 仅用户点开时 `O(N + E)` | Heavy |
| `GET /api/search` | **按树分片折叠文本缓存（`SearchCache`）+ 可选双语签名过滤器**（详见 §4.4）。 | 写入仅重建单树分片；双语热查约 `10–60 ms` | Heavy |

### 4.4 中英双语搜索算法（`SearchCache`）

Astra 在线上 `167,919` 张真实卡片语料（紧凑折叠文本约 `309.2 MiB`）上实测对比了连续字节扫描与 **4,096 位（512 字节/卡）双语签名过滤器**（对基本汉字单字、相邻汉字二元组、ASCII 字母数字三元组各置 2 个确定性位）：

| 查询词（线上 `168k` 实测） | 通过签名筛选卡数 | 实际命中卡数 | 连续字节全扫 | 签名筛选 + 精确验证 |
|---|---:|---:|---:|---:|
| `growth`（英文） | 1,593 | 1,490 | 39–42 ms | **8–12 ms** |
| `均衡`（二字中文） | 10,184 | 9,625 | 202–213 ms | **32–36 ms** |
| `模型`（二字中文） | 22,265 | 21,010 | 157–172 ms | **48–59 ms** |
| `行会`（二字中文） | 2,398 | 402 | 108–111 ms | **11 ms** |
| `经`（单字中文） | 42,415 | 39,412 | 126–131 ms | **80–85 ms** |

**数据结构与精确语义保证：**
```rust
struct SearchShard {
    tree_id: String,
    tree_rev: u64,
    docs: Vec<SearchDoc>,                 // 分片内 address/title/body 偏移、title_chars、标记位
    bytes: Box<[u8]>,                     // 连续小写 UTF-8 缓冲区（字段隔离，防跨字段误匹配）
    signatures: Option<Box<[[u64; 64]]>>, // 可选 512 B/卡（168k 约 82 MiB；500k 约 244 MiB）
}
```
1. **写入不再清空全库搜索缓存：** 每个分片绑定归属树（Filing）`(tree_id, tree_rev)`（重归档的原生卡如 `1~1#4` 归入现归属树 `~4~1` 的分片，同时保留永久句柄别名可搜）。修改某棵树时仅重建脏分片，**所有未受影响的分片全部保持热复用**。（由于 `tree_rev` 亦承载跨树投影依赖，跨树链接/挂载改动可能保守刷新相关依赖分片；除非 M7 实测证明必要，否则不增设独立搜索版本列。）
2. **100% 保持既有搜索与 Entry 语义：**
   - 在 `SearchDoc` 中保存 `title_chars: u32`，直接消除 `ops.rs:3695` 每次搜索 `168k` 次 `self.parsed[&card.address]` `BTreeMap` 查找。
   - 新增稀疏部分索引 `CREATE INDEX cards_restatement_entries ON cards(row_id) WHERE is_restatement = 1;`（并在分片标记重述卡），将 `entry::restatement_sections()` 从 `168k` 全正文扫描降至 `O(|restatement_cards|)`。
   - **零漏报数学证明：** 签名过滤仅用于含受支持 gram 的词法候选路径（标点、数学符号、日文/扩展汉字自动走精确扫描）；所有通过签名的候选均经原有 Rust 精确子串评分器、单卡 5 次不重叠上限、标题/地址加权、稳定排序与 `entry::search` 词表/Hub/模型/别名/折叠规则校验。
   - **极简优先门禁：** 先基准测试 Rust `memchr::memmem` 在 `SearchShard.bytes` 上的纯扫描耗时；仅当二字中文实测超出延迟目标时才启用 512 字节签名数组（且在 500k 规模内存吃紧时优先淘汰签名而非折叠字节）。

### 4.5 泳道隔离与 SQLite 并发规范

| 泳道 | 线程数 | 职责范围 |
|---|---:|---|
| **Interactive（交互）** | 4 | `/api/ping`、`/api/overview`、`/api/card`、`/api/places`、`/api/resolve`、`/api/styles`、命中缓存的 `list_connection_trees`、`/api/locks?summary=1` |
| **Heavy（重读）** | 2 | `/api/tree`（未命中）、`/api/sky`、`/api/search`、`/api/broken`、`/api/distant`、`/api/ask`、冷态 `list_connection_trees`、`/api/export` 读准备 |
| **Writer（写入）** | 1 | 既有串行化 GUI 写操作 + 锁故障记录 |

- 重任务在执行前通过有界通道移交 `Request` 所有权，交互线程**永不同步等待重泳道完成**。
- 保留对相同重请求（Tree/Sky）的单飞去重，避免多个线程互相等待同一构建。
- HTTP `503` 严格仅用于 SQLite 忙超时或数据库暂不可用（参数错保持 `400`，冲突保持 `409`）。
- 精简 `zt-gui-warmup`（`gui.rs:339`）：停止启动全量 `Snapshot::load`，仅预热版本号、174 棵树的 `CatalogCache`、样式字典与活跃锁摘要（支持停机取消，绝不阻塞卡片读取）。

### 4.6 前端解耦、统一子树、一致性与请求取消（`src/gui/app.js`, `src/spread.rs`）

1. **拆解 `watchForChanges()`（`app.js:14424–14459`）：** 用独立增量判断取代 5 并发 `refresh()` 风暴及 3 次 `requireCoherent` 整波重试：
   - 样式变化（`appearance_writes` 或 `reset_gen` 变动）→ `syncAppearanceBindings()`
   - Spread 变化（`spread_writes` 变动，含修复后的 `spread::follow()` 在 `src/spread.rs:101` 的递增）→ `syncSpreadsIfNeeded()`
   - `connection_list_writes` 变动 → `refreshConnectionListing()`（更新按 `(archiveId, resetGen, connectionListWrites)` 维护的 `state.connListing`）
   - 当前打开卡片/树的 `tree_rev` 变化 → `reconcileSelection()`（其他无关树写入时**零**卡片和整树重拉！）。
2. **统一 `parentTreeContext()` 与去锁步子树切换栏（`app.js:3117–3366, 3522`）：**
   - 将 `literatureBook()` / `literatureContext()` 泛化为基于 UUID 的 `parentTreeContext()`，统一支持文献、主题（`0`、`1`）与独立关联树（`~4`），将 `state.conn`（关联渲染器）与 `isAttached`（附属子关联树）彻底分离。
   - 移除 `attachedSubtrees()`、`attachmentReady()` 与 `subtreeCounts()` 中脆弱的全局 `(state.connTreesContentRevision ?? state.connTreesRevision) === book.revision` 锁步判断。同代际后台刷新期间持续展示最近完整列表并保持 `+ New subtree` 可点击（仅在启动未完成、档案重置或父树已删时禁用；写端始终权威校验）。
   - 同步修复边栏跨工作区可见性（`app.js:3522`）、三区统一的 `subdrawers()` 嵌套与 `N sub` 徽章、面包屑/缩写 `~` 切分（`5103, 5672`）、空树删除判断（`3466`）与三类角色删除回退。
3. **联动修复样式绑定权威性（`app.js:743–761, 11440–11454, 14395–14402`）：** 用 `bindingsComplete` + `(bindingResetGen, appearanceWrites)` 替换 `bindingsContentRevision` 依赖；对删除/退役已着色卡片（`card_style.rs:108`）等结构性变更显式对账受影响身份或推进独立样式失效信号，同时保持“混合内容+样式事务不会误判为纯样式变更”。
4. **解耦 Reader 渲染与 Map 挂载（`app.js:3871–3943`）：** 跨树跳转仍并行发出 `/api/card?at=...&places=1` 与 `/api/tree`，但 **`/api/card` 返回后立即提交并渲染 Reader（约 20 ms）**；待 Tree 就绪（或命中 `preparedTrees`）时校验最小作用域元组 `(reset_gen, card_id, host_tree_id, host_tree_rev)`（站点视图附 `coord_id`，且外树挂载卡片的 `host_tree_rev` 来自响应的 `places` 投影）——若因并发移动不兼容，仅对账刷新 Map 一次，不阻断 Reader，也不无限重试。
5. **修复取消与错误处理 Bug：**
   - 在 `api()`（`app.js:276`）中透传 `AbortError`，并拒绝 `200` 响应中的非法 JSON。
   - 搜索 ticket 在输入瞬间（110 ms 防抖前）递增，取消过期搜索与预览请求，且被取消/过期请求不触发 `fail()`（`4496–4528, 4800–4816`）。
   - 限制 `resolve` 批量水合并发度（`3810–3815`）；将锁面板无界 `while` 循环改为有界代际校验（`12004–12016`）；合并连续 Sky 失效（`4064, 8211–8239`）；心跳 `heartbeat()` 改为单飞（`14325–14344`）。
   - 保持 `portable.js`（v2–v4 单树离线导出；修复 `connections.js:225` 与 `portable-rules.js:412` 分支后直系正则及 `linkFacts` 路径误判）完全兼容：`tree_rev`、`connection_list_writes` 与 `broken_as_of` 作为在线可选戳字段处理。

---

## 5. 可交付里程碑（M5–M8）与验证方案

### M5 — 消除并发写入读饿死（保持 Schema v5）
- **范围：** `src/gui.rs`, `src/read.rs`, `src/connection.rs`, `src/spread.rs`, `src/gui/app.js`, `src/gui/browse_lag_tests.rs`。
- **内容：** 落地 Interactive（4）+ Heavy（2）+ Writer（1）泳道与 `open_gui_reader`；实现单事务 `card_in_tx`（含同事务预解析 `place_href`）、`places`、`resolve`、`styles?bindings=1`；移除 `list_connection_trees` 中两处 Snapshot 调用（M6 前临时采用保守列表失效）；移除已迁移接口的全局版本重试循环；修复 `spread::follow()` 递增 `spread_writes`；前端解耦 Reader 与 Map 等待并修复 `app.js:276` JSON 取消吞错。
- **验收门禁：** 在持续后台写入（快于 1 次/秒）期间，Ping、Card+Places、Places、Resolve、Styles 与关联树列表实现 **0 次版本追赶 HTTP 400**、**0 次 Snapshot 重建等待**。

### M6 — 统一附属子树（v6）、作用域树读取、选择性刷新与精简锁面板
- **范围：** `src/archive.rs`, `src/coord.rs`, `src/coord_lock.rs`, `src/connection.rs`, `src/link_index.rs`, `src/ops.rs`, `src/gui.rs`, `src/tree_lock.rs`, `src/mcp.rs`, `tools/zt-digest/src/audit.rs`, `src/gui/app.js`, `src/gui/connections.js`, `src/gui/portable-rules.js`, `src/gui/large_tree_tests.rs`。
- **内容：** 单次合并 v5 → v6 迁移（`SCHEMA_VERSION = 6`、`WRITER_EPOCH = 6`、`archive.rs:64` 启动期注册纪元 5、`coord.rs:3374` 父优先转储排序），新增 `trees.tree_rev`、`tree_revision_writes`、`connection_list_writes` 与三类顶层树（文献、主题 `0`/`1`、独立关联 `~4`）统一单层附属；非递归 `Handle::parse` 与 JS 分支后直系正则修复；修复 MC3 自动重锚定（`literature_owns`）；`DirtyTrees` 契约；单事务 SQLite `tree_in_tx`（保持 `view=stations` 轻量无预加载 Crossings）+ `TreeCache` 字节上限；`CatalogCache` 驱动 Overview；异步 `BrokenCache`；统一 `parentTreeContext()` 切换栏、三区边栏嵌套/跨工作区可见性、解耦 `watchForChanges()` 与 `state.connListing`（去除全局锁步）、修复 `needsAppearanceBindings`/`effectiveStyleIds`；`GET /api/locks?summary=1` + 懒加载历史锁 + Writer 泳道记录故障。
- **验收门禁：** 三类父树全部通过生命周期、锁、转储回放与 GUI 测试；修改树 `X` 时无关树 `Y` 保持命中缓存、切换栏保持可交互、未挂载正文编辑不重建 `ConnListCache`、**0 次**多余 `/api/styles?bindings=1` 下载、**0 次**多余 Spread 下载、**0 次**全量 Snapshot 重建，0 活跃锁时锁面板响应 `< 10 KB`。

### M7 — 中英双语搜索加速
- **范围：** `src/ops.rs`, `src/entry.rs`, `src/archive.rs`, `src/gui.rs`。
- **内容：** 新增稀疏部分索引 `cards_restatement_entries`；实现懒加载按归属树 UUID 分片的 `SearchShard` 缓存并保存 `title_chars`（消除 `168k` 次 `BTreeMap` 查找）；修复 `entry.rs:1568,1603` 入口搜索归属树元数据；在 Rust 中实测连续字节扫描，按需启用 512 字节双语签名过滤器（汉字单字/二元组 + ASCII 三元组）；作用域化 Entry 词表与模型候选加载。
- **验收门禁：** 与 `Snapshot::find` 及 `entry::search`（除已文档化的归属树修正外）在 `growth`、`均衡`、`制度`、`增长`、`模型`、`行会`、`经`、晋升句柄（`Hart1995~1#4`、`1~1#4`、`~4~1#4`）、数学符号/标点及并发写入场景下逐项差分等价；未受影响分片保持热态。

### M8 — 全局视图（`Distant` / `Sky`）、预热精简与 168k/500k 压测验收
- **范围：** `src/gui.rs`, `src/entry.rs`, `src/export.rs`, `src/gui/app.js`, `src/gui/portable-rules.js`, `scripts/gui-bench/`。
- **内容：** 作用域 `distant_in_tx`（修复 `entry.rs:2430,3600,3812` Distant/Ask 归属树解析、按需加 `cards_model_heads` 索引、Bridge 子进程移出事务）；按需 SQL 构建 `Sky`（基于 `trees.root_card_id` 与临时 `u32` 索引）；精简 `zt-gui-warmup`；导出晋升句柄归属解析（`export.rs:77–84`）+ Portable v2–v4 回归测试；168k 与 500k 全三类角色持续并发写入压测。
- **验收门禁：** 交互式 GUI 路由零强制全量 `Snapshot::load`；portable 离线阅读器全部通过；168k 与 500k 持续写入压测达标。

### 工程验收指标（`168k` 卡片持续并发写入条件下）

| 操作 | 改造前实测 | 目标（持续写入下 p95） |
|---|---:|---:|
| `GET /api/ping`（重泳道打满时） | 被饿死 | **< 100 ms** |
| `GET /api/card?at=...&places=1` | 33.5–185.1 s → HTTP 400 | **< 200 ms（0 次 HTTP 400）** |
| `GET /api/overview`（无变更 / 单树变更） | 8.0–22.9 s | **< 50 ms / < 200 ms** |
| `POST /api/connection`（`list_connection_trees`，热缓存） | 10.7–22.2 s | **< 100 ms** |
| `GET /api/tree`（`7,368` 卡，热缓存 / 冷建） | 空闲 2.13 s / 写入期 116.9 s | **< 150 ms / < 1.5 s**（服务端） |
| `GET /api/search`（`growth` / 二字中文，热态） | 1.86–71.91 s | **< 200 ms / < 350 ms** |
| `GET /api/locks?summary=1`（0 活跃锁） | 559 ms / 3.02 MB | **< 100 ms / < 10 KB** |
| 无关写入导致的子树切换栏消失次数 | 锁步失配即隐藏 | **0** |
| 未挂载正文编辑触发无关 `ConnListCache` 重建 | 每次内容编辑 | **0** |
| 纯内容写入触发多余 `/api/styles?bindings=1` | 每次轮询 550 KB | **0** |
| 普通编辑卡片触发全量 `Snapshot` 重建次数 | 1+ 次（每次 `11–14 s`） | **0** |
| 受支持并发写入下的版本追赶 HTTP 400 | 频繁发生 | **0** |
