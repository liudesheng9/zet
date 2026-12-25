# 跨文献树、主题（想法）树与关联树的统一附属关联子树——提案与实现设计

Owner: Xingtong Chen  
基线：`E:\zet`（提交 `21c925e9`，`zt 0.82.0`，坐标模式版本 `5`，写者纪元 `5`）  
英文版：[unified-attached-subtrees-proposal.en.md](unified-attached-subtrees-proposal.en.md)  
融合的高延迟性能重构设计：[gui-concurrent-write-lag-redesign.zh.md](gui-concurrent-write-lag-redesign.zh.md) · [gui-concurrent-write-lag-redesign.en.md](gui-concurrent-write-lag-redesign.en.md)  
基础文档：[literature-connection-subtrees-proposal.zh.md](literature-connection-subtrees-proposal.zh.md), [multi-coordinate-cards-proposal.md](multi-coordinate-cards-proposal.md), [connection-trees-free-proposal.md](connection-trees-free-proposal.md)

---

## 执行摘要

在当前 ZET v5（`zt 0.82.0`）中，**文献树**（`Hart1995`）已支持挂载任意多棵附属关联子树（`Hart1995~1`、`Hart1995~2`……），让读者围绕同一本书构建多套理解视图。但**主题/想法树**（`0`、`1`、`12`）与**独立关联树**（`~4`）目前仍被仅限文献的 `CHECK` 约束、仅限文献的触发器、`split_once('~')` 句柄解析器以及文献专属的 GUI 状态（`literatureBook` / `literatureContext`）排除在外。

本文给出统一扩展方案，使**全部三类顶层树——文献树、主题（想法）树与独立关联树——拥有完全一致的附属关联子树模式、地址语法、生命周期规则与 GUI 体验**，并通过**单次合并的 v5 → v6 数据库迁移直接纳入并发写入 GUI 性能重构的里程碑 M6**（见 [gui-concurrent-write-lag-redesign.zh.md](gui-concurrent-write-lag-redesign.zh.md)）：

1. **严格单层顶层附属（`attached_tree_id IS NULL`）：** 任意顶层树——文献树（`Hart1995`）、主题/想法树（`0`、`1`、`12`）或独立关联树（`~4`）——均可挂载任意多棵附属关联子树（`Hart1995~k`、`0~k`、`1~k`、`~4~k`，原生卡片句柄 `<parent>~<k>#<m>`）。附属子树自身不可再嵌套子树（拒绝 `~4~1~2`、`1~1~2`、`Hart1995~1~2`），从数学上杜绝附属成环并保持三区一致体验。
2. **统一后端存储（`trees` v6）：** 不新增附属子树表、不新增 HTTP/MCP 路由族。直接复用 `trees` 表上的 `attached_tree_id`、`subtree_num` 与 `next_subtree_seq`，将 `CHECK` 约束与触发器从 `role = 'literature'` 泛化为 `attached_tree_id IS NULL`，并在同一次 v5 → v6 重建中一并加入 M6 的 `trees.tree_rev` 列，避免对 `trees` 表进行两次重建。
3. **统一 GUI 体验（`parentTreeContext()`）：** 用角色中立、基于 UUID 的 `parentTreeContext()` 取代仅限文献的上下文和把 `state.conn` 误当“正在查看子关联树”的逻辑。三类顶层树共用同一套 **子树切换栏**（`[主题 1] [~1 …] [+]`、`[文献 Hart1995] [~1 …] [+]`、`[关联 ~4] [~1 …] [+]`）、快捷 **加入子树 / 从卡片或桌面新建子树**、**边栏抽屉单层嵌套 + `N sub` 计数徽章**（跨工作区子树在其所属工作区的关联抽屉直接可见）以及删除回退逻辑。
4. **性能优先融合与克制范围：** 仅通过 `metadata` 中的一个标量计数器 `connection_list_writes` 解除子树切换栏与边栏计数的全局版本号锁步依赖；保持 `GET /api/tree?view=stations` 轻量（绝不预加载高扇出的 `elsewhere`/`crossings`）；保持 Portable v4 单树导出；并一并修复在与 **Astra（`gpt-6.3-astra`，高推理强度）** 两轮只读审计中经源码与实验确认的全部 P0/P1 缺陷。

---

## 1. 层级策略与统一地址语法

### 1.1 严格单层附属不变量

> **一棵树可以挂载附属关联子树，当且仅当 `attached_tree_id IS NULL`。**

| 父树角色 | 父树 `public_key` | 父树根卡片 | 子树根（`public_key`） | 子树导航根 | 子树原生句柄 |
|---|---|---|---|---|---|
| 文献树（Literature） | `Hart1995` | `Hart1995` | `Hart1995~1` | `Hart1995~1/0` | `Hart1995~1#4` |
| 主题/想法树（Topic） | `0` | `0/0` | `0~1` | `0~1/0` | `0~1#4` |
| 主题/想法树（Topic） | `12` | `12/0` | `12~1` | `12~1/0` | `12~1#4` |
| 独立关联树（Connection） | `~4` | `~4` | `~4~1` | `~4~1/0` | `~4~1#4` |

- **为何坚持严格单层（禁止递归 `~4~1~2`）：** 两棵附属子树之间的关系完全可以通过挂载根传送门、共享卡片和 `coordinate_edges` 表达。严格单层附属彻底消除附属成环风险（注意区分合法的双向卡片挂载图环），使子树切换栏和边栏抽屉在三类树中完全同构，保持句柄语法有界，且兼容简洁的父优先排序（`ORDER BY attached_tree_id IS NOT NULL`）。
- **主题 `0` 合法：** 源码已确认 `src/archive.rs:1142–1144, 1492–1536` 与 `src/coord.rs:279–286` 允许 `display_num >= 0`，因此 `0`、`0/0`、`0~1`、`0~1#4` 均合法，而 `~0` 与 `~0~1` 非法。禁止对数字主题键使用真值判断（truthiness）。

### 1.2 精确非递归语法（Rust 与 JavaScript）

```text
positive       = [1-9][0-9]*
topic          = "0" | positive
citation       = 现有合法引文键（排除 Windows 保留名）
standalone     = "~" positive
parent         = citation | topic | standalone
connection     = standalone | parent "~" positive
handle         = connection [ "#" positive ]
coordinate     = connection "/" ( "0" | regular_path )
regular_path   = positive ( "|" (positive | [a-z]+) )*
```

- **Rust `Handle::parse`（`src/coord.rs:104–114`）：** 当前 `tree_key.split_once('~')` 遇到 `~4~1` 会切出 `("", "4~1")` 而失败。改为 `rsplit_once('~')` 加**非递归**前缀校验：
  ```rust
  let (prefix, number) = tree_key.rsplit_once('~')?;
  handle_number(number)?; // 正十进制 <= i64::MAX
  if prefix.is_empty() {
      // 独立关联树（~4）
  } else if let Some(n) = prefix.strip_prefix('~') {
      handle_number(n)?; // 附属于独立关联树（~4~1）
  } else if crate::valid_topic_id(prefix) {
      prefix.parse::<i64>().ok()?; // 附属于主题树（0~1, 12~1）
  } else {
      crate::literature::validate_citation_key(prefix).ok()?; // 附属于文献树（Hart1995~1）
  }
  ```
  严禁递归调用 `Handle::parse` 校验 `prefix`（否则会暗中放行任意嵌套）。明确拒绝 `~`、`~0`、`~01`、`00~1`、`01~1`、`~0~1`、`1~0`、`1~~1`、`1/2~1`、`1~1~2`、`~4~1~2`、`Hart1995~1~2`、`~4#1~1`、`1~1#0`、`1~1#4/1`、`CON~1` 及 `[[1~1/2]]`（站点路径仍不可引用）。
- **JavaScript 语法缺陷修复（`src/gui/connections.js:225–246`、`src/gui/portable-rules.js:412–429`）：**
  Astra 实测发现两个 JS 模块当前正则中的路径段 `(?:\|[a-z]+)*` 会错误拒绝“分支后继续直系”的合法路径（如 `~4/2|a|1`、`Hart1995~1/2|a|1`）。两处统一更新为：
  ```javascript
  const CONNECTION_ADDRESS =
    /^(?<handle>(?:(?<key>[A-Za-z][A-Za-z0-9_-]{0,127})|(?<topic>0|[1-9]\d*)|~(?<parent>[1-9]\d*))?~(?<tree>[1-9]\d*))(?:#(?<card>[1-9]\d*)|\/(?<path>0|[1-9]\d*(?:\|(?:[1-9]\d*|[a-z]+))*))?$/;
  ```
  仅在 `connectionAddress()` 内保留 `BigInt` 对 `MAX_I64` 的上限校验；`app.js` 排序与显示保持普通数值 `subtree_num`。
- **SQLite ASCII 范围扫描安全（已实测）：** `[1/, 10)` 排除 `1~1`（`~` = 126 > `0` = 48）；`[0/, 00)` 排除 `0~1`；`[~4#, ~4$)` 排除 `~4~1#4`（`~` = 126 > `$` = 36）；`[1~1#, 1~1$)` 隔离 `1~1#4` 与 `1~10#4`。
- **独立关联树编号恢复修复（`src/connection.rs:1215–1239`）：** 将 `handle GLOB '~[0-9]*' AND instr(handle, '#') = 0`（会误匹配 `~4~1`）收窄为 `local_seq = 0 AND handle GLOB '~[1-9]*' AND substr(handle, 2) NOT GLOB '*[^0-9]*'`。
- **其余经核实的地址分类修复：**
  - `src/coord.rs:588–603`（收窄退役主题判断）与 `src/coord.rs:2340`（`secondary_coordinate_at` 改为连接坐标判定）；
  - `tools/zt-digest/src/audit.rs:266–289`：将 `target.starts_with('~')` 改为包含 `~` 的连接句柄识别，避免漏掉已晋升的 `Hart1995~1#4` 与 `1~1#4` 别名。（已核实 `tools/zt-check/src/text.rs:146–147`、`scope.rs` 及 `zt-digest` 其余模块已全局排除 `~`。）

---

## 2. 模式 v6、合并迁移、生命周期与锁规则

### 2.1 统一 `trees` v6 表结构（与性能重构 M6 合并为单次重建）

在 M6 中**一次性**推进 `SCHEMA_VERSION`（`5 → 6`）与 `WRITER_EPOCH`（`5 → 6`），在同一次 `trees` 重建中同时落地通用附属与 `tree_rev`：

| 角色 | `display_num` | `attached_tree_id` | `subtree_num` | `next_subtree_seq` | `tree_rev` |
|---|---:|---|---:|---:|---:|
| 文献树（`literature`） | `NULL` | `NULL` | `NULL` | `≥ 1` | `≥ 0` |
| 主题树（`topic`） | `≥ 0`（整数） | `NULL` | `NULL` | `≥ 1` | `≥ 0` |
| 独立关联树（`connection`） | `≥ 1`（整数） | `NULL` | `NULL` | `≥ 1` | `≥ 0` |
| 附属关联树（`connection`） | `NULL` | 父树 `tree_id` | `≥ 1`（整数） | `1` | `≥ 0` |

- **精简附属触发器（`src/coord.rs:450–475`）：**
  - `trees_attachment_insert`（`BEFORE INSERT`）：要求 `NEW.attached_tree_id <> NEW.tree_id` 且父树存在并满足 `attached_tree_id IS NULL`。
  - `trees_attachment_update`（`BEFORE UPDATE`）：禁止修改 `tree_id`、`role`、`attached_tree_id`、`subtree_num`，禁止修改非文献树的 `public_key`，并保证 `next_subtree_seq >= OLD.next_subtree_seq`、`tree_rev >= OLD.tree_rev`。
- **Astra 捕获的两项 P0 迁移与转储发布阻塞项：**
  1. **启动期注册纪元 5（`src/archive.rs:62–68`）：** 必须补齐 `Some("5") => coord::register_writer_epoch(&conn, 5)?`，否则 v6 二进制无法打开并迁移带写者围栏的 v5 档案！
  2. **转储父优先排序（`src/coord.rs:3374`）：** 当前 `ORDER BY role <> 'literature', role, public_key` 会把 `0~1`、`1~1` 排在 `0`、`1` 之前，导致启用附属触发器回放失败。改为 `ORDER BY attached_tree_id IS NOT NULL, role, public_key, tree_id`。
- **兼容性保护：** 保持 `has_tree_attachment_columns()`（`coord.rs:1517–1529`、`connection.rs:4043–4062`）仅检查 3 个附属列；`(tree_id, tree_rev)` 独立查询，不破坏 v5 只读与旧版状态检查。
- **持久化元数据仅新增 2 个标量计数器：** `tree_revision_writes` 与 `connection_list_writes`。

### 2.2 创建、种子初始化、锁、删除、MC3 重锚定与权限范围

- **父树解析（`src/connection.rs:1242–1254`）：** 将仅限文献的过滤替换为 `tree.filter(|tree| tree.attached_tree_id.is_none())`。精确接受顶层 `public_key`（`"Hart1995"`、`"0"`、`"1"`、`"~4"`）或顶层 `tree_id` UUID（保留 UUID 优先）；拒绝空/纯空白字符串、卡片路径（`"1/0"`、`"1/2"`、`"~4#1"`）及子关联树（`"1~1"`、`"~4~1"`）。严禁复用 `coord::resolve_tree`（其数字简写会把 `"1"` 歧义解析为 `~1` 而非主题 `1`）。同步更新 `src/mcp.rs:1855–1936` 工具描述。
- **锁独立性（`src/coord_lock.rs:104–141`）：**
  - `coord_lock_tree_change` 封印 `(tree_id, role, workspace, public_key, display_num, root_card_id, purpose, next_local_seq, created_at, attached_tree_id, subtree_num)`，将 **`next_subtree_seq` 与 `tree_rev` 同时留在封印列之外**（SQLite 实测已确认：对已加锁父树推进这两个计数器合法，但改任何封印列或混合更新均被拒绝）。
  - `coord_lock_native_insert`（`GLOB '*~*#*'`）与 `coord_lock_native_move_in` 已原生保护 `1~1#4` 与 `~4~1#4`。
  - 附属关系不自动产生 pin，也不继承锁状态。
- **删除与 `--keep-root`：**
  - 删除任意顶层父树（`zt del --at Hart1995`、`zt del --at 1/0`、`zt del --at ~4`）在存在附属子树时**三类角色统一拒绝**（移除 `src/archive.rs:3017–3019` 的 `card.is_lit` 与 `src/coord.rs:1615–1639` 的 `TreeRole::Literature` 限制），预览列出全部阻断子树并在提交时复查。
  - `--keep-root`（CLI 已支持三类树根）保留父树 `tree_id`、根坐标、附属子树与 `next_subtree_seq`。
  - **修复 P0 MC3 自动重锚定漏洞（`src/coord.rs:2769–2823, 3027–3040`）：** `connection.rs:683–706`（`literature_owns`）允许文献树挂载其附属子树（`Hart1995~1`）中的原生卡片；删除 `Hart1995~1` 时自动重锚定到无关关联树会破坏 `literature_owns` 约束。改为在自动重锚定时复用 `literature_owns` 校验，确定性选择合法存活关联宿主，无合法宿主时拒绝并提示先重归档或取消挂载；同时修复 `coord.rs:3226–3247` 按当前 Filing Home 而非签发句柄定位宿主站。
- **工作区与 MCP 范围（`src/scope.rs`）：** 三类父树均允许跨工作区创建附属子树（受 `Access::ensure_writable(child.workspace)` 约束）；`zt mcp --scope literature` 继续允许读取并拒绝写入任何附属子树。
- **精简 `coord::check`（`src/coord.rs:1179–1226`）：** 仅校对 SQL `CHECK` 未覆盖的跨行不变量：父树存在且为顶层、`parent.next_subtree_seq > MAX(subtree_num)`、根句柄记录匹配且**末尾序号等于 `subtree_num`**（防止 `public_key = 1~8` 与 `subtree_num = 1` 不一致），以及 `literature_owns` 准入合法。

---

## 3. 统一 GUI 设计（`src/gui/app.js`, `connections.js`, `app.css`, `portable-rules.js`）

### 3.1 角色中立 `parentTreeContext()`（消除 `state.conn` 语义混淆）

保留 `state.conn` 专门用于关联树站点渲染与工具，新增统一的 UUID 族锚点：

```javascript
function parentTreeContext() {
  const host = state.conn?.tree ?? state.tree;
  if (!host?.tree_id) return null;
  const parentId = host.attached_tree_id ?? host.tree_id;
  const parent = treeSummaryByUuid(parentId);
  return {
    id: parentId,
    key: parent?.tree ?? (host.attached_tree_id ? host.attached_to : host.tree),
    role: parent?.kind ?? parent?.role ?? (host.attached_tree_id ? CONN.roleOf(host.attached_to) : host.role),
    root: parent?.root ?? (parent?.kind === 'topic' ? `${parent.tree}/0` : host.attached_to),
    hostId: host.tree_id,
    isAttached: host.attached_tree_id != null,
  };
}
```

将 `app.js` 中所有把 `state.conn` 误当“子关联树”的逻辑全部切换为 `parentTreeContext()`：
- 切换栏可见性（`app.js:3279`）：显式使用 `isAttached`（无子树的独立关联树 `~4` 保持简洁不显示空切换栏；有子树时显示 `[关联 ~4] [~1 …] [+]`）。
- 激活标签（`3281`）：显式使用 `hostId`。
- 卡片快捷挂载（`3444–3447`）：移除对 `state.conn` 的无条件排除；同时读取 `state.homeExtras?.places` 与 `state.conn?.places`（`2243–2251`），优先传 `card_id` 给 `place_card`；在打开新建对话框时即捕获目标 `workspace`（`3046–3051`）。
- `Tree ▾` 菜单（`5304–5310`, `12508–12533`）：三类树统一开放，仅顶层树（`!isAttached`）提供 `New subtree`。修复空树删除判断（`3466`），改用权威 `total_coordinates === 1 && connections === 0`。
- 面包屑与坐标缩写（`5103–5134`, `5672–5676`）：用 UUID 父树元数据替换 `indexOf('~')` / `split('~')[0]`。
- 删除回退（`3471–3478`, `4192–4200`）：删除当前 `~4~1` 回到 `~4`；删除 `1~1` 回到 `1/0`；删除 `Hart1995~1` 回到 `Hart1995`；删除兄弟子树留在原地。

### 3.2 边栏抽屉、桌面、Crossings 与 Portable v4

- **边栏抽屉与桌面（`app.js:3519–3542, 4938–5041, 5410–5510`）：**
  - **同工作区父子树：** 在**主题区、文献区、独立关联树区**均复用同一 `subdrawers()` 缩进嵌套子行（`~1`、`~2`……）与全工作区 `N sub` 徽章。
  - **跨工作区子树：** 修复 `app.js:3522`（原 `&& !t.attached_tree_id` 导致跨工作区子树在自身工作区边栏消失），使其在自身工作区的关联树抽屉平铺展示（绝不伪造外工作区父分组）。在 `syncConnectionDrawers` / `renderRail` / `renderDesk` 签名中纳入父树标题与挂载计数变化。
- **Crossings（性能优先策略）：**
  - **文献与主题地图**保留完整 Crossings 与来源过滤（全部或任一附属子树 `~1, ~2, …`），并修正重复卡片出口匹配。
  - **关联树站点视图（`GET /api/tree?view=stations`）在 M6 保持轻量，不预加载 `elsewhere`/`crossings`**，避免触发 `projections_for_gui` 对大型重叠树的高扇出拖慢。关联树已提供 `places` 多重位置徽章（`×2`、`×3`）、`coordinate_edges` 与子树切换栏。
- **Portable v4（`src/export.rs`, `src/gui/portable-rules.js`）：** 维持单树 v4 导出（`export::folder_name` 已保留 `~`）；导出原生句柄前先按规范卡片与当前 Filing Home 解析所属树（`export.rs:77–84`）；同步更新 `portable-rules.js` 语法（`412–429`）、`nearestAncestor`（`700–721`）与 `linkFacts`（`1175–1190`，拒绝将 `B~1/2` 站点路径误判为句柄）；离线模式隐藏子树切换栏。

---

## 4. 与 M5–M8 并发写入高延迟性能重构的融合

本特性直接融入 [gui-concurrent-write-lag-redesign.zh.md](gui-concurrent-write-lag-redesign.zh.md)，零重复建设：

1. **M6 单次合并 v5 → v6 迁移：** 在同一次 `trees` 重建中落地 `trees.tree_rev` 与三类顶层树通用附属（`SCHEMA_VERSION = 6`、`WRITER_EPOCH = 6`、启动期注册纪元 5）。
2. **选择性关联列表失效（`connection_list_writes`）：** `ConnListCache` 以 `(archive_id, reset_gen, connection_list_writes)` 为代际，普通未挂载文献/主题正文编辑不递增 `connection_list_writes`，保持 `list_connection_trees` 热缓存与切换栏零闪烁。
3. **移除 `app.js:3134–3154` 全局版本锁步门禁：** 用 `(archiveId, resetGen, connectionListWrites)` 维护 `state.connListing`。同代际后台刷新期间保留最近完整列表展示，且只要父树存活即保持 `+ New subtree` 可点击（仅在首次启动未完成、档案重置或父树已删时禁用；写端始终权威校验）。
4. **最小作用域 Reader↔Map 一致性校验：** 采用 `(reset_gen, card_id, host_tree_id, host_tree_rev)`（站点视图附 `coord_id`，且外树挂载卡片的 `host_tree_rev` 来自响应中的 `places` 投影而非 `home_tree_rev`）。Reader 立刻渲染；仅当并发移动导致不兼容时对账一次 Map。
5. **Search / Distant / Ask / Sky 对齐（M7–M8）：** `SearchShard` 按归属树 `tree_id` UUID 分片（准确表述为未受影响分片保持热态）；M7/M8 一并修复 `src/entry.rs`（`1568, 2430, 3600, 3812`）改用 Filing Home 而非签发句柄前缀；`Sky` 直接由 `trees.root_card_id` 识别树根，不伪造附属父边。

---

## 5. 反驳的过度设计与过度防御清单（已与 Astra 全部收敛）

评审中识别并经双方确认剔除的五项过度设计 / 过度防御：

1. **反驳——递归多层子树（`~4~1~2`）：** 无实际需求；严格单层顶层附属无环且保持 UI、转储与语法简洁一致。
2. **反驳——冗余防御性 SQLite 触发器（防 `INSERT OR REPLACE` 触发器、插入触发器内校验 `parent.next_subtree_seq > NEW.subtree_num`、`typeof(next_local_seq)`）：** 生产代码不存在 `INSERT OR REPLACE INTO trees`，插入触发器耦合计数器会令测试/恢复夹具脆弱；计数器与序号一致性交由 `coord::check` 校验即可。
3. **反驳——在 `app.js` 中为单树超过 `2^53` 棵子树全面改用 `BigInt` 排序与后缀解析：** `BigInt` 仅保留在 `CONNECTION_ADDRESS` 语法校验（`MAX_I64`）；UI 排序与展示保持普通数字 `subtree_num`。
4. **反驳——在 M6 的 `GET /api/tree?view=stations` 中预加载 `elsewhere` 与 `crossings`：** 会触发 `projections_for_gui` 重叠大树扇出，直接把延迟重新引入关联树视图。
5. **反驳——双重列表门禁（刷新期闪烁禁用 `+`）+ 9 字段 Reader↔Map 元组 + Portable v5 多树打包：** 精简为单状态 `(archiveId, resetGen, connectionListWrites)`、最小 `(reset_gen, card_id, host_tree_id, host_tree_rev[, coord_id])` 校验与单树 Portable v4。

---

## 6. 验证与回归测试计划（并入 M6–M8）

1. **三类父树参数化生命周期测试（`Hart1995`, `0`, `1`, `12`, `~4`）：** 按键与 UUID 创建、数值排序（`~1..~12`）、拒绝嵌套附属（`1~1~1`、`~4~1~1`、子 UUID）、主题 `0`（`0~1`、`0/0`）、原生句柄（`P~1#1`）、分支后直系路径（`P~1/2|a|1`）、重归档/晋升句柄永久性、父树删除阻断与提交期复查、`--keep-root` 保留、MC3 自动重锚定校验、文献改名稳定性。
2. **v6 迁移、锁与转储：** v2/v3/v4/v5 直接升级（验证启动期注册纪元 5）、已锁父树推进 `next_subtree_seq` 与 `tree_rev` 同时拦截封印列改动、`coord_lock_native_insert`/`move_in` 保护 `1~1#4` 与 `~4~1#4`、开启附属触发器验证父优先转储回放、`coord::check` 校验根句柄序号与 `subtree_num` 一致。
3. **GUI 与并发压测门禁：** 0 子树 vs. 有子树的独立关联树、挂载在 `~4~1` 内的外部卡片保持切换栏停留在 `~4`、跨工作区子树在边栏可见、三类角色删除回退、`zt-digest/src/audit.rs` 晋升别名解析，以及 168k 与 500k 持续并发写入下实现**零切换栏消失、零无关 `ConnListCache` 重建、零版本追赶 HTTP 400**。
