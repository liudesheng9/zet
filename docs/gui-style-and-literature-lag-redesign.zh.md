# ZT GUI 样式、高亮与文献树卡顿排查、提案与重构设计

Owner: Xingtong Chen  
基线：`E:\zet`（commit `0785cce6`，真实归档 `D:\zt`，共 `149,700` 张卡片：`8` 张 Human、`~149.7k` 张 AI agent；含 23 部历史文献树及其挂载的 `~1` 原文关联子树；最大文献树为 `atkinson2015lectures` `6,766` 卡与 `scheiner2022baghdad` `4,406` 卡 / `7,835` 坐标）  
涉及范围：`src/gui.rs`、`src/ops.rs`、`src/card_style.rs`、`src/connection.rs`、`src/spread.rs`、`src/tree_lock.rs`、`src/hub.rs`、`src/gui/app.js`、`src/gui/layout.js`、`src/gui/connections.js`、`src/gui/portable.js`、`scripts/gui-bench/`

---

## 执行摘要

通过 Chrome Browser MCP 对运行中的 `zt` GUI（`http://127.0.0.1:4717/`）在 `149,700` 卡真实归档上进行实测分析发现：自上一轮性能优化（`80,204` 卡）以来，随着归档规模接近翻倍，以及**自由卡片样式（Free Card Styles）**与**挂载进文献树的 `~1` 原文关联树**全面引入，四个高频日常操作出现了严重卡顿：

1. **修改卡片样式每次点击卡顿 `13.5–15.2 秒`：** SQLite 实际样式写入（`POST /api/card/styles/add` 或 `remove`）仅耗时 **`59–62 ms`**，但随后触发 `GET /api/overview` 重建全库 `149.7k` 卡的 `Snapshot::load()`（耗时 **`11.7–13.2 秒`**），紧接着又触发 **`733–824 ms`** 的 `list_connection_trees` N+1 SQL 扫描、浏览器端清空全部已缓存树，以及 **`1.6–1.7 秒`（`11.2 MB`）** 的整树 `/api/tree` 重新下载。
2. **首次冷启动打开卡顿 `12–13 秒`（热缓存状态下仍需 `~650 ms`）：** 冷启动时首次 `GET /api/overview` 撞上同一堵 `12–13 秒` 全库 `Snapshot::load()` + 双重全文 SHA-256 墙；即便服务端 Snapshot 已热，启动时的 `list_connection_trees` 仍单独消耗 **`462 ms`**。
3. **打开大型文献树耗时 `1.9–2.8 秒`（`11.2–14.4 MB` JSON + `600–677 ms` 主线程阻塞）：** `scheiner2022baghdad`（`7,835` 个坐标）每次未命中缓存都要从零序列化 `14.42 MB`（TTFB `1,481 ms`），且在另一本书上改一个样式就会把本书缓存一并驱逐。
4. **树内点击与高亮造成 `149–358 ms` 主线程冻结：** 在已加载的 `scheiner2022baghdad` 内点击 `/2` 会阻塞主线程 `358 ms`（`267 + 91 ms`）——开启 Crossings 时 `paintEdges()` 在每一帧 `glide()` 动画和每次悬停都会遍历全部数千条穿行线，且 `content()` / `applyCardAppearance()` 会在仅高亮类变化时整卡重建 DOM。星图（Constellation，`/api/sky`）则耗时 **`3.19 秒`（`17.9 MB`）** 外加 **`1.13 秒`** 主线程阻塞。

本文基于实测数据、对项目高亮与样式系统的完整代码审计、我方提出的五支柱架构框架、**Astra（`gpt-6.3-astra`，high 推理强度）**的独立代码审查与方案填充，以及我方对 Astra 初稿中**六项过度设计与过度定义的明确反驳与裁剪**（Astra 已全部接受并补充关键并发保护），形成最终精简、可落地的重构方案，划分为**五大支柱**与**四个可交付里程碑（M1–M4）**。

---

## 1. 浏览器实测基线（Chrome Browser MCP 采集）

以下数据全部通过非侵入式 `PerformanceObserver`（`longtask`）与 `fetch` 计时包装，在 Chrome 中直接针对 `http://127.0.0.1:4717/`（`D:\zt`，`149,700` 卡）真实操作测得：

| 操作 | 服务端耗时与传输体量 | 主线程长任务（`>=50 ms`） | 端到端卡顿 |
|---|---|---|---|
| **为 `atkinson2015lectures` 添加 `Star` 印章** | `POST /api/card/styles/add` `59 ms` → **`GET /api/overview` `13,188 ms`（`13.2 s`）** → `POST /api/connection` `824 ms` + **`GET /api/tree` `1,726 ms`（`11.24 MB`）** + `/api/card` `30 ms`（`139 KB`） | `79 + 186 = 265 ms` | **`~15.2 秒`** |
| **移除 `atkinson2015lectures` 的 `Star` 印章** | `POST /api/card/styles/remove` `62 ms` → **`GET /api/overview` `11,657 ms`（`11.7 s`）** → `POST /api/connection` `733 ms` + **`GET /api/tree` `1,609 ms`（`11.24 MB`）** | `94 + 152 = 246 ms` | **`~13.5 秒`** |
| **首次打开（`#/`，服务端 Snapshot 已热）** | 静态资源 `145 ms`（`app.js` `741 KB`、`app.css` `248 KB`），`/api/overview` `5 ms`，**`/api/connection` `462 ms`**，`/api/spreads` `11 ms` | — | **热态 `~650 ms` / 冷态 `~12–13 秒`** |
| **打开 `scheiner2022baghdad`（`4,406` 卡 / `7,835` 坐标）** | **`GET /api/tree` `2,174 ms`（TTFB `1,481 ms`，`14.42 MB`）**，`/api/card` `59 ms`（`31 KB`） | `135 + 420 + 122 = 677 ms` | **`~2.8 秒`** |
| **打开 `atkinson2015lectures`（`6,766` 卡）** | **`GET /api/tree` `1,900 ms`（TTFB `1,404 ms`，`11.24 MB`）**，`/api/card` `25 ms`（`139 KB`） | `92 + 327 + 181 = 600 ms` | **`~2.5 秒`** |
| **打开附属 `~1` 原文子树（`scheiner2022baghdad~1`，`4,910` 坐标）** | `GET /api/tree?view=stations` `634 ms`（TTFB `496 ms`，`4.19 MB`） | `54 + 50 = 104 ms` | **`~0.75 秒`** |
| **在 `atkinson` 改样式后切回已看过的 `scheiner2022baghdad`** | **`GET /api/tree` `1,580 ms`（`14.42 MB` 被迫重新拉取！）**（若中间无写入则命中缓存、瞬时切换） | `140 + 220 = 360 ms` | **`~1.9 秒`** |
| **在已加载的 `scheiner2022baghdad` 内点击 `/2`** | `/api/card` TTFB `16 ms`（`15 KB`），总耗时被 JS 阻塞拉长至 `376 ms` | **`267 + 91 = 358 ms`** | **`~376 ms`** |
| **在 `scheiner2022baghdad` 内点击 `/2\|a`** | `/api/card` TTFB `16 ms`，总计 `166 ms` | **`85 + 64 = 149 ms`** | **`~166 ms`** |
| **在 `atkinson2015lectures` 内点击 `/1`** | `/api/card` TTFB `18 ms`，总计 `186 ms` | **`111 + 55 = 166 ms`** | **`~186 ms`** |
| **打开星图 Constellation（`149.7k` 卡）** | **`GET /api/sky` `3,189 ms`（TTFB `1,910 ms`，`17.90 MB`）** | **`149 + 985 = 1,134 ms`** | **`~4.3 秒`** |
| **返回 ROOT 桌面 / 切换到 AI agent 工作区** | — | `111 ms` / `67 ms` | **`~100 ms`** |

### `/api/tree?id=scheiner2022baghdad`（`14.42 MB`）载荷构成拆解

| JSON 字段 | 体积 | 构成说明 |
|---|---:|---|
| `cards` | `5.01 MB` | `4,406` 条主归档卡片完整摘要 |
| `coordinates` | `4.41 MB` | `7,835` 个坐标行（每行重复宿主权限、主归属树信息、样式 ID 与旧版 `placement_id` 别名） |
| `crossings` | `1.87 MB` | `~1` 原文树的投影站位、结构线、`exits` + `exits_by_coord` 及重复别名 |
| `coordinate_cards` | `1.73 MB` | `2,359` 张挂载进来的 `~1` 原文卡片完整摘要 |
| `elsewhere` | `1.40 MB` | `2,359` 条跨树出现记录（每条重复外部宿主元信息） |
| **合计** | **`14.42 MB`** | 每次未命中缓存均在服务端从零构造序列化 |

---

## 2. 项目高亮与自由卡片样式体系的完整理解

ZT 的视觉高亮分为**两套语义截然不同的层次**，但在当前实现中于缓存失效与 DOM 重绘两端强耦合在了一起：

### 2.1 持久外观层——自由卡片样式（`src/card_style.rs`、`src/ops.rs`、`src/gui/app.js`）
- **存储模型：** 每个工作区拥有独立的样式库（`card_styles`：`style_id`、`name`、可选 `#rrggbb` `fill`、可选 `#rrggbb` `edge`、可选已净化的 `svg`）。
  - **卡面样式（Surface，`svg IS NULL`）：** 为卡片纸面着色（`--zt-fill`）和/或绘制右侧色条（`.zt-edge-bar`、`--zt-edge`）。SQLite 触发器保证**每张卡片最多绑定一个卡面样式**（冲突返回 `409 surface_style_conflict`）。
  - **印章样式（Seal，`svg IS NOT NULL`，含双色为空的纯图标样式）：** 在卡片首行渲染为小型 `.zt-seal` 方框（`.zt-seals`），通过 `currentColor` / `--seal-ink` / `--seal-body` 继承色彩。每张卡片可绑定任意多个印章（`card_style_assignments`，主键 `(card_id, style_id)`）。
  - **树样式（Tree style，`tree_style_assignments`，主键 `tree_id`）：** 设定树墨色（`--tree-ink`）、抽屉/坐标章颜色、主归属树印章（`.zt-home-seal`）以及外部挂载卡的来源色带（`.zt-origin-stripe`）与根卡填充。
- **身份不变量：** 卡片样式绑定永久 `card_id`（UUID），跨移动、改归档与次坐标挂载保持跟随；树样式绑定永久 `tree_id`。树锁（Lock）与锚钉（Pin）不限制外观修改。
- **渲染路径（`app.js:736–925`）：** `cardAppearance()` 解析 `surfaceStyle`、`cardSeals`（与主归属树印章相同时自动去重）、`treeStyle`、`hue` 与 `foreign`；`applyCardAppearance()` 清除并重建 `--zt-fill`、`--zt-edge`、`.zt-edge-bar`、`.zt-origin-stripe`、`.zt-seals`、`aria-description` 与 tooltip，并按细节层级限制印章数（`slip`: 1、`near`/`tcard`: 2、`focus`: 6、阅读器不限）。

### 2.2 瞬时导航与关系高亮层（`src/gui/app.js`、`src/gui/layout.js`、`src/gui/connections.js`）
- **聚焦透镜角色：** `ZtLayout.focusLens()` 为可见节点分配角色（`role-focus`、`role-path`、`role-linked`、`role-context`）、细节层级（`focus`、`near`、`slip`）以及关联状态类（`in`、`out`、`on-table`、`in-span`、`pending-target`）。
- **边与穿行线高亮（`paintEdges()`，`app.js:5708–5819`）：** 绘制树结构线、指针链接弧（`e-link out|in`，最近 `ARC_LIMIT = 10` 条实绘，其余淡化为 `faint`）、术语边（`e-term` 虚线）、树连接（`e-cross conn hot`）、穿行投影（`CONN.visibleCrossings()`）以及悬停预览弧（`e-link peek`、`e-term peek`）。
- **两层冲突如何导致当前卡顿：**
  1. **服务端：** 持久样式被揉进全局 `Snapshot`、`archive_revision` 与 `Snapshot::fingerprint()`，导致切换一个印章就让全部 `149.7k` 张已解析卡片和全部树缓存失效。
  2. **客户端：** 瞬时高亮类（`role-*`、`in`、`out`）被写进了 `content()` 的 DOM 重建签名（`el.dataset.sig`），导致指针移动时，内容未变的相邻卡片也会触发 `el.replaceChildren()` + `applyCardAppearance()`，并反复调用 `buildSafeSvg()` 解析 XML！

---

## 3. 已验证的根因与代码缺陷审计（结合 Astra 核验结果）

以下所有根因与缺陷均已在 `E:\zet`（`0785cce6`）源码中逐一核实：

### 3.1 服务端瓶颈与缺陷
1. **每次写入都会触发全库 `149.7k` 卡 `Snapshot::load()` 重建（`src/gui.rs:756–957`、`src/ops.rs:2173–2378`）：**
   - 只要 SQLite `PRAGMA data_version` 变化，`Snapshots::read()` 就会丢弃整份 `Snapshot` 重建，且 `App::answer_write()` 会更新 `state.wanted`，强制下一次读等待重建完成。
   - **核实后的准确开销（含 Astra 对解析次数的修正）：** 一次冷 `/api/overview` 会执行全库 `load_cards()` 读入全部正文、全库 `parse_card_text()` 一次、**两次**全库 `LinkBody::parse()`（构建入链索引 + `lifecycle.broken_link_count()`）、内存中同时持有**四份**正文拷贝（`cards[i].text`、`by_address[addr].text`、`parsed[addr].body`、`lifecycle.cards[i].body`），以及**两次**全库正文 SHA-256（`snapshot.fingerprint()` 与 `snapshot.tree_prints()`）。重建期间旧的 `Arc<GuiSnapshot>` 仍存活，峰值内存与分配器压力翻倍。
2. **被忽略的 Spread 保存触发全库重建缺陷（`src/spread.rs:49–67`）：**
   - `spread::compare_and_save()` 仅写 `metadata` 表的 `gui_spreads`，不递增 `archive_revision`，但会推进 SQLite `PRAGMA data_version`——导致在桌面（Table）放卡或拖卡也会触发同样的 `12–13 秒` 全库重建！
3. **树锁完整性检查的一致性竞争与隐藏全库扫描（`src/tree_lock.rs:2820–2845`、`3502–3697`；`src/gui.rs:1532–1572`）：**
   - `App::overview()` 在拿到 `Snapshot` 之后另开新连接调用 `tree_lock::active_summary()`，并发写入时可能混用修订 `R` 的 Snapshot 与修订 `R+1` 的锁摘要。
   - 存在活动树锁时，`active_summary()` → `check()` 会调用 `stored_cards()`，从 SQLite 再次读取全库全部卡片正文。
4. **`list_connection_trees` 的 N+1 SQL 查询（`src/connection.rs:3972–4065`）：**
   - 对全部 `25+` 棵关联树（累计 `~60k+` 坐标）逐棵循环，每棵执行 `>5` 条 SQL（`host_locked`、`root_title`、`coordinates JOIN card_identity` 的 `COUNT/COUNT(DISTINCT)`、`coordinate_edges` 计数、父树查询），在启动和每次 `refresh()` 时白耗 **`462–824 ms`**。
5. **无缓存且高度冗余的 `/api/tree` 构造（`src/gui.rs:1813–2001`、`src/connection.rs:1139–1165`、`4585–4810`）：**
   - 由于启动已移除 `/api/graph`，`Snapshot.summaries` 通常未初始化，`tree_cards_raw()` 每次请求都要对全部 `4,406–6,766` 卡重跑 `snapshot.summary(card)`（重解析链接、构造并丢弃中间对象、提取摘要）。
   - `connection::edge_value()` 对每条连接边的两个端点逐一查库并解析标题，构成隐藏 N+1。
   - `projections()` 对平面上卡片涉及的每棵外部树都加载完整 `TreeShape`，包括根本不参与 `crossings_of()` 的主题树/文献树。
   - `card_places_lightweight()`（`src/connection.rs:4590`）每次 `/api/card?places=1` 都重新从 SQLite 读取全套 `ArchiveStyles`，而非复用 Snapshot 内已有样式。
6. **每次读卡全库扫描 Hub 卡（`src/gui.rs:2458`、`src/hub.rs:720–733`）：**
   - `hub::hubs_of()` 每次 `/api/card` 都线性扫描全部 `149.7k` 张卡片，未在 Snapshot 上懒缓存已有的 `hub::hub_index()`。
7. **`tree_prints()` 与 `fingerprint()` 的语义不一致（`src/ops.rs:2450–2616`）：**
   - `tree_prints()` 仅哈希主归档树内卡片内容与锁，不包含样式、坐标拓扑、外部挂载与穿行；而 `fingerprint()` 包含全局修订与样式。因此不能简单删除客户端的 `sameRevision()`，必须将内容修订与外观变更清晰解耦。
8. **星图 `/api/sky` 重复解析与原生关联卡父节点缺陷（`src/gui.rs:2185–2249`）：**
   - 每次调用均对 `149.7k` 卡重跑 `LinkBody::parse()`；且通过 `parent_location(card.address)` 推导父节点，对拥有永久句柄的原生关联卡（如 `Book~1#17`）失效，导致其全部挂在根节点下。

### 3.2 客户端瓶颈与缺陷
1. **`api()` 中的无条件全局清空陷阱（`src/gui/app.js:283`）：**
   - `api()` 在除 `'spreads'` 外的所有 POST 成功后都会调用 `invalidateArchiveReads()`，在样式选择器拿到返回值之前就已经把 `preparedTrees` 清空！
2. **每次样式点击后的全量 `refresh()`（`src/gui/app.js:3780–3960`、`10874–10954`、`11154–11173`）：**
   - `openStylePicker` → `enqueue()` 丢弃了接口已返回的 `{card_id, style_ids, archive_revision}`，直接调用 `await refresh()`，连锁触发 `/api/overview`、`clearCardCache()`、`prunePreparedTrees()`（因 `!sameRevision` 清空所有已缓存树）、`list_connection_trees`、`/api/spreads` 与整树 `/api/tree` 重下载。
   - `renderedBody()`（`app.js:8158`）的缓存键包含 `card.archive_revision`，改一个印章就会令 8 卡 Markdown/KaTeX 渲染缓存全部失效！
3. **每帧动画与悬停全量扫描穿行线（`src/gui/app.js:5708–5819`、`src/gui/connections.js:467–493`）：**
   - 开启 `Crossings`（`state.crossEdges === true`，持久化于 `localStorage` 的 `zt-cross-edges`）后，`CONN.visibleCrossings()` 每次都返回 `index.all`（全部 `2,400–4,000` 条穿行线），在 `glide()` 每一帧动画及每次悬停中重复扫描；此外 `glide()` 尾帧画完边后立刻调用 `cull()` 又重画一次。
4. **仅高亮变化触发整卡 DOM 重建与重复 `buildSafeSvg()`（`src/gui/app.js:168`、`812–888`、`5317–5484`）：**
   - `content()` 与 `stationContent()` 在检查 `el.dataset.sig` 之前就先算 `cardAppearance()`、`placesOf()`、`placesKey()`、`appearanceSignature()` 和 `JSON.stringify(exits)`，并把 `n.role`、`linkedIn`、`linkedOut` 塞进签名，导致高亮变化就触发 `el.replaceChildren()` + `applyCardAppearance()` + XML 重新解析 SVG。
   - 连续快速点击会不断重置共享的 400 ms `settleMarks()` 定时器，导致 `leaving` DOM 节点堆积。
   - `applyTreeInk()`（`app.js:900–908`）只在有显式颜色时设置 `--tree-ink`，恢复自动配色时未移除旧 CSS 变量。
   - **重复挂载入链截断缺陷（`app.js:5907–5911`）：** 外部挂载卡回退过滤被服务端截断为前 50 条的 `card.inbound`，会静默丢失第 50 条之后的同树入链来源。
5. **星图前端冗余开销（`src/gui/app.js:7458–7795`）：**
   - `unpackSky()` 把紧凑数字索引还原为地址字符串并分配 `149.7k` 个富对象；`pick()` 每次鼠标移动都线性扫描全部 `149.7k` 个点。

---

## 4. 对 Astra 过度设计与过度定义的反驳与裁剪

在审阅 Astra（`gpt-6.3-astra`）初版 2,300 行设计稿后，我方针对其中**六项过度设计或过度定义**提出了明确反驳并再次与 Astra 讨论收敛；Astra 全部接受了这六项精简，同时补充了若干关键并发与一致性保护措施（已并入第 5 节）：

| # | Astra 初版提案 | 反驳理由（为何属于过度设计 / 过度定义） | 最终采纳的精简替代方案 |
|---|---|---|---|
| **1** | **双线格式 `/api/tree?format=compact`（`format: 2` 位置整数元组数组）**、双解码器（`decodeCompactTree` / `decodeLegacyTree`）及 `normalize_legacy == normalize_compact` 等价性测试套件 | 双倍维护服务端序列化器与前端解码器，破坏 DevTools 可读性，增加与便携导出（Portable Export）漂移风险。在本机 `127.0.0.1` 回环上，服务端 TTFB 从 `1.48 s` 降至 `<100 ms` 后，传输 `4–6 MB` 干净 JSON 仅需 `~20–30 ms`，位置元组省不出可感知的墙钟时间。 | 保留**单一可读 JSON 格式**并就地瘦身：将常量提升到 `homes[tree_id]` 与宿主级权限字段，移除 GUI 响应中的重复 `placement_id` 别名和样式字段（保持 MCP `get_tree_coordinates` 兼容），连接边改用轻量端点 ID，配合服务端缓存。 |
| **2** | **9 因子 `projection_fingerprint` + `GET /api/tree?known=<fingerprint>`（`{unchanged: true}`）条件协议** + 服务端跨树局部依赖追踪 | 95% 以上的缓存误驱逐源于外观修改推进全局 `archive_revision`。引入 `content_revision = archive_revision - appearance_writes` 后，所有外观修改已能 **0 网络请求**保留全部 `preparedTrees`。 | 服务端树缓存 `(tree_id, view)` 与客户端 `preparedTrees` 均直接按 **`content_revision`**（配合归档 ID 与代次）判定有效性；真实内容编辑时采取保守失效，并将序列化内容体与易变的 `archive_revision` 外壳分离缓存。 |
| **3** | **独立的 SQL `read_catalog()` + 两阶段“待定（pending）”`overview` UI 状态机**（冷启动先返回待定断链/锁状态，再靠 4 秒轮询补齐） | 用户核心场景是直达卡片链接（`#/card/...`）或点开文献树，依然绕不开 `Snapshot`。两阶段 pending 状态会复制目录 SQL，并引入半成品锁完整性/断链提示的 UI 状态机复杂度。 | 先做好 `Snapshot::load()` 本体优化（`Arc<str>` 共享正文、单遍解析链接、单遍摘要哈希、同事务复用锁校验），并在 **`gui::start()` 启动时异步预热 Snapshot 与 overview**（复用现有单构建者缓存）。仅当实测内容编辑后重建仍超标时再评估 SQL 目录直读。 |
| **4** | **改动交互语义的 400 节点链接透镜上限与新展开控件（§6.5）；10 字段 `el.ztRender` 子版本引擎；双层 `placesOf` 缓存** | Chrome 实测 `358 ms` 卡顿现场屏幕仅 `40–60` 个 `.node`，并非无界透镜所致，不应在缺乏证据时改动地图交互规范。10 字段子版本与双层位置缓存也过于繁琐。 | 保持现有透镜语义。将高亮类（`role-*`、`in`、`out`、`on-table`）移至 `el.dataset.sig` 检查**之前**；用 CSS 控制 `.zt-origin-stripe` 显隐；将 `applyCardAppearance()` 与结构重建解耦并缓存安全 SVG 模板；为 `placesOf()` 增加单坐标快路径并用 `overviewTreesById.get()` 替换 `treeName()` 线性查找。 |
| **5** | **从 `/api/sky` 剥离全部非根标题 + 悬停异步 `/api/resolve` 拉取；5 个 TypedArray 重写；先期强制双 Canvas 分层** | 悬停异步拉取标题会导致“先显地址再闪烁补标题”的体验倒退；在实测单 Canvas 分组绘制之前，强制引入 5 个 TypedArray 和双 Canvas 属于过早优化。 | `/api/sky` 保留标题、直接复用 `SnapshotCore` 预计算边（0 额外解析）、按 `content_revision` 缓存、修复原生关联卡父节点；客户端保持普通数组数字索引、增加**两阶段树圆盘 `pick()`** 与 rAF 悬停合并。仅当实测悬停重绘仍超 `16 ms` 时再引入底图 Canvas。 |
| **6** | **9 阶段路线图（P0–P8，含高风险 P8 `link_index::Changes` 卡片编辑内存增量补丁）、15 行拍脑袋 p95 毫秒指标表与 13 个 `probe.js` 埋点** | 内存增量修补反向链接、术语头、Hub/Model 索引与断链计数极易出错，而文字编辑远不如浏览和改样式频繁；15 个武断 p95 门禁和 13 个定制埋点过于脆弱。 | 砍掉 P8；压缩为 **4 个可独立交付里程碑（M1–M4）**，以 **12 条确定性结构断言** + **6 项面向用户体感的端到端预算**作为验收基准。 |

---

## 5. 最终整合架构与详细技术设计

### 5.1 总体架构图

```mermaid
flowchart LR
    subgraph DB["SQLite (zt.sqlite3)"]
        ST["metadata: archive_id, archive_revision (R), appearance_writes (A), spread_writes (S)"]
        DATA["cards, coordinates, links, locks, card_styles, gui_spreads"]
    end

    subgraph Daemon["zt GUI 服务端 (src/gui.rs)"]
        PROBE["Snapshots（1 条探针连接 + 四字段 ArchiveStamp）"]
        CORE["Arc&lt;SnapshotCore&gt;\n（按 content_revision = R - A 缓存）"]
        APP["Arc&lt;ArchiveStyles&gt;\n（仅在 ΔA > 0 时轻量重载）"]
        TCACHE["TreeCache LRU (4-6)\n(tree_id, view) -> 纯内容 JSON"]
        SKYCACHE["SkyCache\n（按 content_revision 缓存）"]
        WARM["gui::start() 异步预热\n（Snapshot + overview）"]
    end

    subgraph Browser["浏览器前端 (src/gui/app.js)"]
        ASTORE["Appearance Store\n（definitions、按 card_id/tree_id 绑定）"]
        PLRU["preparedTrees LRU (6)\n（content_revision 一致即持续有效）"]
        MAP["Map 渲染器\n（仅扫可见端点 crossingCandidates、\n纯类名切换高亮、\n安全 SVG 模板缓存）"]
    end

    ST --> PROBE
    DATA --> CORE
    DATA --> APP
    WARM --> PROBE
    PROBE --> CORE
    PROBE --> APP
    CORE --> TCACHE
    CORE --> SKYCACHE
    APP -->|"/api/styles?bindings=1 与 POST 增量返回"| ASTORE
    TCACHE -->|"/api/tree（瘦身可读 JSON）"| PLRU
    ASTORE --> MAP
    PLRU --> MAP
```

---

### 5.2 支柱一：四字段 `ArchiveStamp`、解耦 `SnapshotCore` 与单遍高速重建

#### 5.2.1 四字段 `ArchiveStamp`（隔离内容、外观与 Spread）
保留 `metadata` 表中的 `archive_revision`（`R`）作为权威事务修订号，仅新增两行整数元数据（不建新表、不建新索引）：
- `appearance_writes`（`A`）：在 `ops::style_transaction()`（`src/ops.rs:396`）内，**仅当 `changed == true` 时**与 `bump_revision(&tx)` 在同一事务中递增（7 个样式写操作统一覆盖，同步推进 `R` 与 `A`）。
- `spread_writes`（`S`）：在 `spread::compare_and_save()`（`src/spread.rs:49`）内，**仅在实际落盘变更时**于 `store(&tx, &doc)` 之后同事务递增（绝不在 `spread::follow()` 内递增，后者已随卡片结构写推进 `R`；幂等重试与冲突均不递增）。

定义：
```rust
struct ArchiveStamp {
    archive_id: String,
    revision: u64,          // R
    appearance_writes: u64, // A
    spread_writes: u64,     // S
}
// content_revision = R.checked_sub(A)
```

| 写入类型 | ΔR | ΔA | ΔS | 下一次读取时服务端动作 |
|---|---:|---:|---:|---|
| 卡片/树/样式定义修改（有变化） | `+1` | `+1` | `0` | **仅重载 `ArchiveStyles`（`~1–5 ms`），直接复用 `Arc<SnapshotCore>`** |
| 无变化样式操作 / `409` 冲突 | `0` | `0` | `0` | 零操作 |
| Spread 保存（`POST /api/spreads`，有变化） | `0` | `0` | `+1` | **保留 `SnapshotCore` 与 `ArchiveStyles`，仅推进探针版本** |
| 外部混合样式 + Spread 写入 | `+1` | `+1` | `>=1` | **仅重载 `ArchiveStyles`，复用 `Arc<SnapshotCore>`** |
| 卡片编辑、锁、坐标、移动、删除 | `>=1` | `0` | `0` | 重建 `SnapshotCore`（单遍高速路径） |
| 未解释的 `data_version` 变化（`ΔR=0, ΔA=0, ΔS=0`，如直接 SQL） | `0` | `0` | `0` | **保守全量重建 + 递增 `reset_gen` 通知前后端清空衍生缓存** |

**精确分类与并发规则（`src/gui.rs` `Snapshots::read()`）：**
1. 保留现有持久探针连接（`PRAGMA data_version`）、单构建者互斥锁 + `Condvar`、以及 `wanted` 读己所写水位线（保持“先采探针版本、再开读事务”，防止较老数据被打上更新的探针版本）。
2. 当 `data_version` 变化时，在**单个** SQLite 读事务中读取完整 `ArchiveStamp` 并分流：
   - `archive_id` 变更、计数器回退或 `R < A` → 全量重置（`reset_all`）。
   - `new.content_revision() != old.content_revision()` → 在同一读事务内重建 `SnapshotCore`、`ArchiveStyles` 与锁摘要。
   - `new.appearance_writes > old.appearance_writes` → 仅重载 `ArchiveStyles`，通过 `Snapshot::with_styles(stamp, styles)` 共享 `Arc::clone(&core)`。
   - `new.spread_writes > old.spread_writes` → 保留当前 `Arc<GuiSnapshot>`，更新缓存的 `stamp` 与 `probe_version`。
   - 其余情况（未走协议的直接 SQL 修改）→ 保守全量重建，清空服务端 `TreeCache` / `SkyCache`，并递增内存 `reset_gen` 随 `/api/overview` 下发，令浏览器重置 `archiveReadGeneration`。
3. **写入边界声明：** 在 ZT 受支持的 CLI/MCP/GUI 写入协议下，所有内容/锁/坐标写入均会递增 `R`。直接原始 SQL 与合法样式/Spread 写合并发生的极端情况属于受支持协议边界之外；孤立的原始 SQL 修改（包括热缓存版 `browse_lag_tests.rs:405`）由保守回退分支完整兜底。

#### 5.2.2 解耦 `SnapshotCore` 与单遍高速构建（`src/ops.rs`、`src/tree_lock.rs`、`src/hub.rs`）
将 `Snapshot` 拆分为：
- `core: Arc<SnapshotCore>`：不可变卡片集合（`text: Arc<str>` 消除 `cards`/`by_address`/`parsed`/`lifecycle` 四重正文拷贝）；单遍解析信封与 `CardLinks`（在**单次** `LinkBody::parse` 中同时产出出链、入链/反向链/术语链集合、关系词与 `broken_count`，而非两遍以上）；`filings`、`cards_by_tree`、`card_by_id`；懒缓存 `hub_index`（根治每次 `/api/card` 全库扫描 `149.7k` 卡的 `hub::hubs_of()`）；锁视图；以及每张卡一次计算好的 32 字节帧化 SHA-256 `CardDigest`（使 `fingerprint()` 与 `tree_prints()` 仅哈希摘要而非两遍哈希数百 MB 全文——绝不改动锁封印或 Reply 的原文指纹算法）。
- `styles: Arc<ArchiveStyles>`：样式定义与绑定表，通过 `Snapshot::with_styles()` 低成本替换。
- **同事务锁摘要（`src/gui.rs`、`src/tree_lock.rs`）：** 在构建 `SnapshotCore` 的**同一读事务**中计算 `active_summary`（消除 `R` 与 `R+1` 混读竞态），并在验证活动锁时复用 Snapshot 卡片数据（同时保留对异常元数据的原始存储防御检查），避免 `stored_cards()` 再次全库读正文。
- **启动异步预热（`src/gui.rs` `gui::start()`）：** 监听回环端口后立即在后台线程调用现有单构建者 `Snapshots::overview()` 预热 Snapshot 与 overview（不引入第二套缓存，首个浏览器请求直接共享在途构建）。

---

### 5.3 支柱二：客户端定点样式修补与缓存一致性（`src/gui/app.js`）

1. **在 `api()` 中豁免 7 个外观路由（`app.js:283`）：**
   - 将 `card/styles/add`、`card/styles/remove`、`card/surface`、`tree/style`、`styles/create`、`styles/update`、`styles/delete` 与 `spreads` 同样归类为非结构写入：
     - 成功后**不调用** `invalidateArchiveReads()`。
     - 写入前**不阻塞**在 `spreads.flush()`（样式变更不会移动或删除 Spread 成员）。
2. **浏览器集中式外观存储（`app.js`）：**
   - 卡片外观严格按永久 `card_id` 解析，主归属树外观按 `home_tree_id` 解析（绝不用可复用地址做键）：
     ```js
     const appearance = {
       revision: null,
       definitions: new Map(),  // style_id -> style
       cardBindings: new Map(), // card_id -> string[]（显式空数组 [] 必须覆盖旧内嵌值！）
       treeBindings: new Map(), // tree_id -> string | null（显式 null 必须覆盖！）
       deleted: new Set(),      // 已删除 style_id，防止迟到旧响应复活
     };
     ```
   - `effectiveStyleIds(card, occurrence)` 必须以 `appearance.cardBindings.has(cardId)`（而非真值判断）优先返回最新绑定；`treeBindings` 同理。
3. **定点本地提交与局部重绘（`openStylePicker`、`openStyleEditor`）：**
   - 用 `commitAppearance(result)` 取代样式写入后的 `await refresh()`：
     - 直接消费 POST 响应返回的 `{card_id, style_ids, archive_revision, content_revision, appearance_writes}`，就地更新 `appearance` 存储。
     - 跨重叠对话框使用单一 Promise 队列串行化外观写入；保留“新建预设样式成功但绑定失败”时的定义保留语义；仅在 `content_revision` 跳变或出现冲突/跳号时通过 `GET /api/styles?bindings=1` 对账。
     - 仅重绘当前屏幕上匹配该 `card_id` / `tree_id` / `style_id` 的可见元素（地图 `els` 中已绘制节点、阅读器卡片头、侧栏抽屉、子树标签、桌面/模型板/学习桌卡片）。**零 `/api/overview`、零 `list_connection_trees`、零 `/api/tree` 重下载、零 `preparedTrees` 驱逐。**
   - 修复 `applyTreeInk()`（`app.js:900–908`）：清除树样式恢复自动配色时，调用 `el.style.removeProperty('--tree-ink')`。
4. **外部样式变更与多标签 Spread 同步（`watchForChanges()`、`GET /api/styles?bindings=1`）：**
   - `/api/overview` 返回 `{revision, content_revision, appearance_writes, spread_writes, reset_gen, ...}`。
   - 在现有 4 秒轮询中：
     - `reset_gen` 或 `content_revision` 变化 → 走常规 `refresh()`（更新目录与 `preparedTrees`）。
     - `content_revision` 未变但 `appearance_writes` 增加 → 仅拉取 `GET /api/styles?bindings=1`（稀疏字典 `{styles, card_styles, tree_styles}`），替换 `appearance` 并局部重绘可见元素——**完整保留所有 `preparedTrees` 与 `renderedCards`！**
     - `content_revision` 未变但 `spread_writes` 增加 → 仅拉取 `/api/spreads` 并走现有带冲突保护的 `spreads.take()`，不触发全量 `refresh()`。
5. **将 `preparedTrees` 与 `renderedBody()` 从外观修订中解耦：**
   - `preparedTrees` 只要满足 `entry.generation === archiveReadGeneration && entry.content_revision === state.contentRevision` 即持续有效（写操作预览/确认、分页、导出与锁校验仍保留严格 `archive_revision` 一致性）。
   - `renderedBody()`（`app.js:8158`）缓存键改为 `${card.card_id}:${card.content_revision}:${card.authored_fingerprint}:${card.workspace}`，切换印章不再清空已排版好的 KaTeX/Markdown DOM！
   - **`~1` 挂载示例：** 归属 `scheiner2022baghdad~1`、并在 `scheiner2022baghdad` 中被挂载 3 次的卡片 `X` 添加 `Star` 印章 → 仅更新 `appearance.cardBindings.set(X.card_id, [...])` → 当前可见的所有出现点立刻同步显示，视口外出现点滚入时按最新外观渲染，全程 `0` 次 Snapshot 重建、`0` 次整树下载。

---

### 5.4 支柱三：分组 SQL `list_connection_trees` 与瘦身缓存的 `/api/tree`

1. **`list_connection_trees` 单条分组 SQL 化（`src/connection.rs:3972–4065`）：**
   - 用单条 CTE 分组查询取代逐树 `>5 × N` 次查询：分别按 `t.tree_id` 对 `coordinates JOIN card_identity` 与 `coordinate_edges` 做分组聚合（避免笛卡尔乘积放大），再 `LEFT JOIN` 父树 `public_key`、根卡 `card_title`（带 `text` 回退）与活动 `locks`。
   - 保持 `IS NOT` 挂载计数（含已退役身份）、根节点不计入 native/mounted、无标题根句柄规则、Unicode 过滤、作用域权限与排序语义完全不变。
   - 对 GUI 所有者列表结果按 `content_revision` 与查询参数缓存（样式/Spread 写入时直接跳过重算与客户端重拉）。
2. **单一可读瘦身 `/api/tree`（不引入位置元组，`src/gui.rs`、`src/connection.rs`、`src/gui/app.js`）：**
   - 保持**单一可读键值 JSON 结构**（不建 `format=2` 位置数组、不建双解码器；保持 MCP `get_tree_coordinates` 契约不变）：
     - **提升常量：** 顶层下发紧凑的 `homes: { [tree_id]: { key, role, hue, can_style_tree } }` 字典与宿主级 `can_edit_coordinate`，不再在 `7,835` 个坐标行上重复序列化。
     - **裁剪 GUI 响应冗余字段：** 移除重复的 `placement_id` / `from_placement_id` / `to_placement_id` 别名；有 `exits_by_coord` 时省去冗余 `exits`；移除每行 `style_ids` / `tree_style_id`（交由外观存储解析）；按需省略 null/默认摘要字段。
     - **轻量连接边与外部树形：** 替换 `edge_value()` 的逐端点查库 N+1，改发轻量端点 ID（与 `station_tree_raw()` 对齐）；仅为必要外部树构建完整 `TreeShape`（避免对非关联树做多余整树形加载）。
     - **复用单遍 `SnapshotCore` 数据：** 直接从预计算 `CardLinks` 与缓存摘要生成树节点（`/api/tree` 期间零 `LinkBody::parse`）。
     - **在 `/api/card?places=1` 与 `/api/places` 中调用 `card_places_lightweight_with_styles()`**，直接传入 Snapshot 样式，避免单卡读取反复查样式表。
   - **服务端 `TreeCache` LRU（`src/gui.rs`）：**
     - 按 `content_revision` 缓存最近 `4–6` 个 `(tree_id, view)` 的**纯内容**序列化 JSON（带按 key 单飞复用，且构建与发送均在全局 Snapshot 锁外执行）。
     - 响应时仅拼接轻量易变外壳（`archive_revision`、`content_revision`、`appearance_writes`），确保样式变更后缓存树不会广播过期事务修订号。
   - **便携导出兼容（`src/export.rs`、`src/gui/portable.js`）：** 离线便携导出 v2–v4 保持不变，`normalizeCoordinateTree()` 对旧别名与内嵌样式自动兼容回退。

---

### 5.5 支柱四：流畅的树内点击、高亮与悬停（`src/gui/app.js`、`src/gui/connections.js`）

1. **仅限可见端点的 `crossingCandidates()` 并集（`src/gui/connections.js`、`src/gui/app.js:5766–5803`）：**
   - 在 `crossingIndex()` 构建时为每条线写入单调 `line.order`。
   - 开启 `Crossings`（`state.crossEdges === true`）时，不再遍历全量 `index.all`（`2,400–4,000` 条线），而是仅遍历当前已绘制节点 **`drawnIds`（`els.keys()`，约 30–60 个节点）**，从已有的 `index.byEnd` 收集去重候选线、按 `sourceTreeId` 过滤并按 `line.order` 排序。
   - 完整保持现有的 `els.has(from) || els.has(to)` 单端可见规则、焦点/悬停端点优先、重复坐标选择与泳道（lane）分配——已通过 Astra 1,200 组确定性用例验证等价（典型透镜下候选线从 `3,429` 条降至 `~18` 条）。
2. **拆分“边选择”与“逐帧几何更新”（`paintEdges()`）：**
   - 拆分为：
     - `prepareVisibleEdges()`：仅在透镜变化、可见集变化、开关变化或悬停变化时执行（一次性算好可见边、端点、泳道、类名与 tooltip）。
     - `paintEdgeGeometry(plan, geometry)`：在 `glide()` 动画帧中仅更新端点坐标确实发生移动的 `<path d>`，并消除 `glide()` 尾帧与 `cull()` 的重复绘边。
3. **纯类名切换高亮与安全 SVG 模板缓存（`app.js:168`、`812–888`、`5317–5484`）：**
   - 在检查 `el.dataset.sig` **之前**先用 `setClass()` 更新瞬时高亮类（`role-*`、`in`、`out`、`on-table`），并从 `el.dataset.sig` 中移除 `n.role`、`linkedIn`、`linkedOut`，使普通指针移动不再对内容未变的卡片执行 `el.replaceChildren()`。
   - 外部站位的 `.zt-origin-stripe` 改为持久子节点并通过 CSS 类控制显隐，不再由 `applyCardAppearance()` 反复增删。
   - 使用 `sealTemplates: Map<style_id, SVGElement>` 缓存校验通过的 SVG 模板（复用 `cloneNode(true)`，仅在该样式 SVG 变更时失效），消除每次渲染印章时的重复 XML 解析。
   - 新导航开始时主动清理上一轮残留的 `leaving` 节点，防止快速连续点击时 DOM 堆积。
4. **高频热点微优化：**
   - 为 `placesOf()` 增加单坐标主归档卡快路径（`occurrence?.places === 1`，覆盖绝大多数卡片），跳过数组合并与排序。
   - 将 `treeName()` 对 `overview.trees` 的线性查找改为 `state.overviewTreesById.get()`。
   - 修复重复挂载入链截断缺陷（`app.js:5907–5911`）：外部挂载卡的同树入链来源直接从已准备好的宿主树索引获取，不再依赖 50 条截断的 `card.inbound`。

---

### 5.6 支柱五：精简高效的星图 Constellation（`src/gui.rs:2185–2249`、`src/gui/app.js:7458–7795`）

1. **服务端（`App::sky()`）：**
   - 直接遍历 `SnapshotCore` 预计算边（**`0`** 次额外 `LinkBody::parse()`），响应中保留标题（悬停瞬显、无闪烁），并在 `SkyCache` 中按 `content_revision` 缓存序列化结果（不受样式/Spread 写影响）。
   - 修复原生关联卡（`Book~1#17`）父节点：沿其主归档坐标祖先链向上找到最近的同树主归档祖先（若直系父节点皆为外部挂载，则回退到树根）。
2. **客户端（`app.js` 中的 `sky`）：**
   - 直接在普通 JS 数组上使用数字索引（避免 `unpackSky()` 还原 `149.7k` 条地址字符串和富对象克隆）。
   - **两阶段树圆盘 `pick()`：** 先按每棵树的包围圆 `(cx, cy, r + hitRadius)` 过滤，再仅扫描命中的树内点（保持重叠圆盘下的最近点语义）。
   - 悬停事件合并到 `requestAnimationFrame`，并按树/样式分组批量绘制圆点。（仅当优化后实测悬停重绘仍超 `16 ms` 时再考虑离屏底图 Canvas。）

---

## 6. 四阶段可交付实施计划（M1–M4）

| 里程碑 | 实施内容 | 核心可交付收益 |
|---|---|---|
| **M1 — 外观与 Spread 隔离** | 四字段 `ArchiveStamp`（`R, A, S`）；拆分 `SnapshotCore` + `ArchiveStyles`；在 `api()`（`app.js:283`）豁免 7 个外观路由；浏览器 `appearance` 存储（`card_id`/`tree_id`）；定点样式修补与局部重绘；`GET /api/styles?bindings=1` 与 `spread_writes` 轮询同步；`preparedTrees` 与 `renderedBody` 改按 `content_revision` 校验；修复 `applyTreeInk` 清除与 `card_places_lightweight_with_styles` 复用 | 卡片/树样式切换从 **`13.5–15.2 s` 降至 `≤150 ms`**；桌面 Spread 保存触发 **`0`** 次 Snapshot 重建；改一本书的样式不再驱逐其他已缓存书 |
| **M2 — Snapshot 加速、启动预热与目录查询** | 单遍 `LinkBody::parse` 与 `Arc<str>` 共享正文；单遍 `CardDigest` SHA-256；同事务锁摘要并消除重复 `stored_cards()`；`gui::start()` 异步预热 Snapshot + overview；分组 SQL `list_connection_trees` + 缓存；Snapshot 懒缓存 `hub_index` | 冷启动与真实内容编辑后重建耗时**下降 `≥70%`**；`list_connection_trees` 从 **`462–824 ms` 降至热态 `<30 ms` / 未缓存 `<150 ms`** |
| **M3 — 瘦身缓存 `/api/tree` 与流畅树内交互** | 单一可读瘦身 `/api/tree`（提升 `homes`、删重复别名与样式、轻量 `edge_value`）；服务端 `(tree_id, view)` 内容修订 LRU；可见端点 `crossingCandidates`；拆分 `prepareVisibleEdges` / `paintEdgeGeometry`；高亮类移出 `el.dataset.sig` + CSS `.zt-origin-stripe`；缓存安全 SVG 模板；有界 `leaving` 清理；`placesOf` 单坐标快路径；修复重复挂载入链截断 | 打开大书从 **`2.1–2.8 s` 降至缓存态 `<150 ms` / 首次显著提速**；树内普通点击从 **`149–358 ms` 降至 `<50 ms`**，悬停与平滑动画无卡顿 |
| **M4 — 精简星图 Constellation** | `App::sky()` 复用预计算边；基于主归档坐标修复原生关联卡父级；`content_revision` 星图缓存；客户端数字索引；两阶段树圆盘 `pick()`；rAF 悬停合并 | 星图首次可用 **`≤1.5 s`**，普通悬停 **`≤16 ms`**，零额外全库链接解析 |

---

## 7. 验收与验证清单

### 7.1 确定性结构发布门禁（Rust 与 JS 单元 / 集成测试）
1. **外观写入零全库开销：** 增删印章、设置/清空卡面、设置/清空树样式、编辑/删除样式定义时，全库 `SnapshotCore` 重建 **`== 0`**、全库链接解析 **`== 0`**、`/api/tree` 下载 **`== 0`**、`list_connection_trees` 调用 **`== 0`**、`/api/spreads` 调用 **`== 0`**、Markdown 重建 **`== 0`**。
2. **Spread 写入零重建：** 保存/调整 Spread（`POST /api/spreads`）触发 **`0`** 次 `SnapshotCore` 重建与 **`0`** 次 `ArchiveStyles` 重载；多标签通过 `spread_writes` 仅同步 `/api/spreads`，不触发全量 `refresh()`。
3. **外部与混合写入一致性：** 外部 MCP/CLI 样式写入及混合样式 + Spread 写入复用同一个 `Arc<SnapshotCore>`；真实卡片、锁或坐标写入正确使 `content_revision` 缓存失效。
4. **未走协议的原始 SQL 恢复：** 热缓存下的原始 SQL 修改（`ΔR=0, ΔA=0, ΔS=0`）触发完整保守重建，清空服务端 `TreeCache`/`SkyCache` 并递增 `reset_gen` 驱动客户端重置缓存。
5. **竞态与身份安全：** 迟到的旧响应不能复活已删除样式、覆盖更新修订，或作用于被删除后地址复用的另一张 `card_id` 卡片。
6. **多坐标保真：** 归属 `Book~1` 且在 `Book` 中多次挂载的卡片，修改卡片样式或主归属树样式后所有可见出现点即时同步更新；清空树样式后 `--tree-ink` 正确移除。
7. **高亮零冗余重建：** 仅高亮类变化（`role-*`、`in`、`out`）重建 **`0`** 张未变卡片界面；同树点击触发 **`0`** 次 outline 或穿行索引重建。
8. **穿行筛选等价性：** 可见端点 `crossingCandidates()` 在端点选择、顺序、泳道、出口数与源树过滤上与全量扫描 100% 等价。
9. **星图保真：** `App::sky()` 执行 **`0`** 次 `LinkBody::parse()`，原生关联卡（`Book~1#17`）正确挂载到最近同树主归档祖先下。
10. **便携导出兼容：** 离线便携导出 v2–v4 完整保持渲染、导航与外观行为。
11. **锁与冲突回归：** 全部现有锁完整性、`409 surface_style_conflict`、`409 spread_conflict` 与读己所写测试通过。
12. **基准脚本修正：** 更新 `scripts/gui-bench/lens-bench.mjs`，补齐真实链接邻域与文献坐标摘要（修复当前传 `null` 摘要的盲区）。

### 7.2 面向用户体感的端到端性能预算（在约 `150k` 卡隔离副本上分别记录冷/热指标）

| 交互场景 | 当前实测基线（`149.7k` 卡） | 目标预算 |
|---|---:|---:|
| 卡片或树样式切换 | `13.5–15.2 s` | **`≤150 ms`** |
| 在他书改样式后切回已打开文献树 | `1.9 s`（重拉 `14.42 MB`） | **`≤150 ms`**（`0` 字节传输） |
| 缓存命中的大型文献树服务端响应（`/api/tree`） | `1.3–1.5 s` TTFB | **`≤100 ms`** TTFB |
| 树内普通点击 | `149–358 ms` 长任务 | **无 `≥50 ms` 主线程长任务** |
| 冷启动与内容编辑后重建 | `12–13 s` | **较基线下降 `≥70%`** |
| 星图首次可见与悬停 | `4.3 s` / 全点扫描 | **首次 `≤1.5 s` / 悬停 `≤16 ms`** |
