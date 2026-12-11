# ZET 文献附着关联子树设计方案（Proposal）

Owner: Xingtong Chen

| 字段 | 详情 |
|---|---|
| **状态** | **设计方案（Design Proposal）**（已完成与 Astra 的两轮评审与审计；尚未修改任何代码、数据库结构或正式卡片盒） |
| **日期** | 2026-12-11 |
| **仓库基线** | `E:\zet` 检出版本 `bffb509c`（`zt 0.75.0`，坐标库代际 `4`，写入纪元 `4`） |
| **设计评审与审计** | 由 **Astra**（`gpt-6.2-astra`，高推理力度，标准档；会话 `01a26401-c77b-7a22-a56c-3677e1a71931`）完成两轮代码级审查，由主智能体全程监督并驳回过度设计（§7） |
| **英文版** | [literature-connection-subtrees-proposal.en.md](literature-connection-subtrees-proposal.en.md) |
| **前置与相关文档** | [multi-coordinate-cards-proposal.zh.md](multi-coordinate-cards-proposal.zh.md)、[connection-trees-free-proposal.md](connection-trees-free-proposal.md)、[coordinates.md](wiki/coordinates.md)、[gui.md](wiki/gui.md) |

---

## 0. 核心摘要

### 需求动机

在当前的 ZET（`zt 0.75.0`）中，文献树（`<citation-key>`，如 `Hart1995`）只承载原书自身的封闭阅读序列（`Hart1995/1`、`Hart1995/1|a` 等）：外来卡片无法放入其中（`MC3`），它呈现的是原著单线展开的结构。而关联树（`~n`，Connection tree）则处于全局编号池（`~1`、`~2`……）中，在左侧抽屉栏、工作台以及文献树视图内部均与具体文献相分离；在文献树视图中，关联树仅在恰好共享卡片时以微弱的 `Crossings` 投影线出现。

为了让读者能在**同一文献树的视图内部**构建并查看**多棵独立的理解用关联子树**（例如论证重构图、实证对照图、定理依赖导读、或在 AI 摘要文献上附着人类自己的阅读梳理树），文献树需要支持**无限棵（任意多棵）附着其上的关联类型子树**：

1. **简洁且锚定文献的坐标策略（`<citation-key>~<k>`）：** 附着关联子树采用 `public_key = <citation-key>~<k>`（`k = 1, 2, 3, ...`，按父文献树单调递增分配且永不复用），子树根卡地址为 `<citation-key>~<k>`，根导航坐标为 `<citation-key>~<k>/0`，内部原生卡片句柄为 `<citation-key>~<k>#<m>`。**子树内部**的坐标策略与其余所有树**完全一致**（标准 Folgezettel 直续/旁支稀疏 `slot`：`/1`、`/1|a`、`/2` 等）。
2. **后端数据库统一承载（`trees` + `coordinates`）：** 不另建平行子树表。附着子树在 `trees` 表中是一等的 `role = 'connection'` 行，通过 `attached_tree_id` 与 `subtree_num` 关联至父文献 `tree_id`，完整复用 `coordinates`、`coordinate_edges`、`card_identity`、`card_handles`、`coord_lock` 与 `card_styles`。
3. **GUI 文献树视图原生体现：** 进入任意文献树（或任一附着子树）时，文献视图顶部展示**子树切换栏（Subtree Switcher）**（`Book · Hart1995 | ~1 论证 | ~2 实证 | + 新建子树`），支持从文献卡片或桌面直接**一键加入子树（Add to subtree…）**，支持在文献导图上按指定附着子树筛选 `Crossings` 投影线，并保留关联树的全部完整能力（挂载全库任意卡片、同树重复坐标、原生 `idea`/`event`/`finding` 卡片、树内连线与独立树锁）。
4. **保持克制，驳回过度设计：** 便携导出保持单树 v4（不重造 v5 多树打包格式），父文献子树计数器直接放在 `trees.next_subtree_seq` 并采用列级触发器（不用动态 `metadata` 计数行与自定义导出序列化），左侧抽屉栏保持各自工作区整洁（不造跨工作区伪书架分组）（§7）。

---

## 1. 子树坐标与命名策略

### 1.1 地址语法规范

| 形态 | 语义与角色 | 可用于 `[[…]]` 引用？ | 示例 |
|---|---|---|---|
| `<citation-key>` | 父文献根卡及文献树标识 | 是 | `Hart1995` |
| `<citation-key>~<k>` | 第 `k` 棵附着关联子树根卡及 `public_key`（`k >= 1`） | 是（永久句柄） | `Hart1995~1` |
| `<citation-key>~<k>/0` | 该关联子树的根导航坐标 | 否（`[[…]]` 拒绝；请用 `[[Hart1995~1]]`） | `Hart1995~1/0` |
| `<citation-key>~<k>/<path>` | 子树内部的直续与旁支导航坐标（与其余树完全相同） | 否（请用 `[标签](place:<coord_id>)` 或卡片地址） | `Hart1995~1/1`、`Hart1995~1/2\|a` |
| `<citation-key>~<k>#<m>` | 该附着子树签发的第 `m` 张原生卡片句柄（`m >= 1`） | 是（永久句柄） | `Hart1995~1#4` |
| `place:<coord_id>` | 指向某一个具体坐标出现的稳定书签 | Markdown 链接 `[label](place:<uuid>)` | `place:550e8400-...` |

**为何 `<citation-key>~<k>` 简洁、无歧义且与功能特征一致：**
- **功能与语义一致：** 在 ZET 中，`~` 本就是关联树的标志符号（`~7`），`<citation-key>` 则是文献树的标识。两者组合为 `<citation-key>~<k>`，直观表达「附着于文献 `<citation-key>` 的第 `k` 棵关联子树」。
- **零语法碰撞：** `literature::validate_citation_key`（`src/literature.rs:132`）严格限制 Citation key 仅允许 `^[A-Za-z][A-Za-z0-9_-]{0,127}$`（并排除 Windows 保留字）。`~`、`/`、`|`、`#`、`@`、`+` 均不可能出现在任何 Citation key、主题号或 Folgezettel 路径段中。
- **无限扩展能力：** `k` 为规范正十进制整数（`1, 2, 3, ...`，`k >= 1`，无前导零，仅受 SQLite `i64::MAX` 上限约束），单棵文献树可拥有任意多棵附着子树。
- **严格校验边界：** 前缀复用 `validate_citation_key`，`k` 与 `m` 复用正整数解析器 `positive`；拒绝 `~0`、`~01`、多层嵌套附着（`Hart1995~1~2`）、多余 `#`、混合句柄与路径写法（`Hart1995~1#4/1`）以及在 `[[…]]` 中引用可移动的站位坐标 `[[Hart1995~1/1]]`。

### 1.2 为何文献更名时保留已签发句柄前缀（Immutable Prefix Policy）

关于 `Hart1995~1` 中的 `<citation-key>` 前缀随时间如何变化，本方案采取一项明确契约：**前缀记录子树创建时刻父文献的 Citation key；而“这棵子树归属哪本文献”的实时关系由父文献的不可变 UUID（`attached_tree_id`）而非字符串前缀来决定。**

当后续通过 `edit_metadata` 对文献更名（例如纠正拼写 `Smtih2024` → `Smith2024`，或消歧为 `Hart1995` → `Hart1995a`）时：
- 已存在的 `Smtih2024~1` 仍通过 `attached_tree_id` 绑定在该文献下，依然正常出现在 `Smith2024` 的文献视图切换栏中，其已签发根句柄 `Smtih2024~1` 与原生句柄 `Smtih2024~1#4` 保持不变。
- 此后在 `Smith2024` 下新建的下一棵子树获得 `Smith2024~2`（`k` 为签发序号，删除子树后允许留空序号）。
- 若存在附着子树，`edit_metadata` 的确认预览会附带一行客观说明（例如 `"1 attached Connection tree keeps its issued Handle Smtih2024~1"`），无需二次确认门禁。
- 在 GUI 的 `Smith2024` 视图切换栏中，标签按当前书籍与序号展示为 `~1 Notes`、`~2 Comparisons`，悬浮提示与阅读器头部显示其持久句柄（`Smtih2024~1 · attached to Smith2024`）。

**为何不随文献同步重命名已签发句柄：**
1. **破坏 `card_handles` 永久契约（`src/coord.rs:294,409`）：** `card_handles` 对 `handle` 设为主键、对 `card_id` 设为唯一，且装有禁止任何 `UPDATE`/`DELETE` 的触发器。按 ZET 域契约（`CONTEXT.md:125`），`address_for_filing`（`src/connection.rs:2858`）在卡片改归档到 `~8`、甚至原关联树被删除后仍保留原句柄；重命名无法安全篡改 `card_handles` 或外部导出文档/笔记中已写下的引用。
2. **跨工作区权限冲突（`src/workspace.rs:88`）：** 有权修改 `agent` 工作区文献元数据的智能体（`edit_literature_metadata`），在 `Access::Agent` 下无权更名人类工作区的附着子树或改写人类卡片里的链接文本。
3. **树锁与钉住证据一致性（`src/coord_lock.rs:416`、`src/ops.rs:908`）：** 已锁定子树的 `lock_coordinate_seals` 与 pin 基线不能在父文献改名时被静默篡改。（但若某已锁定子树钉住了受改名影响的文献卡片，或持有受链接改写影响的已锁定卡片，仍会按现有 pin/Link 规则阻止文献改名；附着关系本身不产生额外 pin。）

---

## 2. 后端数据库结构、序号分配与迁移

### 2.1 `trees` 统一表扩展

附着子树完全复用 `trees`、`cards`、`card_identity`、`card_handles`、`coordinates`、`coordinate_edges`、`retired_coordinates` 与 `card_styles`。附着元数据落在 **`trees`** 表上：

| 树种类 | `role` | `display_num` | `attached_tree_id` | `subtree_num` | `next_subtree_seq` |
|---|---|---|---|---|---|
| 文献树 | `'literature'` | `NULL` | `NULL` | `NULL` | `>= 1`（单调下一序号 `k`） |
| 主题树 | `'topic'` | `>= 0`（主题号） | `NULL` | `NULL` | `1`（不用） |
| 独立关联树（`~n`） | `'connection'` | `>= 1`（全局号） | `NULL` | `NULL` | `1`（不用） |
| 附着关联子树（`<key>~<k>`） | `'connection'` | `NULL` | 父文献 `tree_id` | `>= 1` | `1`（不用） |

核心约束与索引：
- **新增列：**
  - `attached_tree_id TEXT REFERENCES trees(tree_id) DEFERRABLE INITIALLY DEFERRED`（延迟自外键，`NO ACTION`）
  - `subtree_num INTEGER`
  - `next_subtree_seq INTEGER NOT NULL DEFAULT 1 CHECK(next_subtree_seq >= 1)`
- **四分支完备 `CHECK`：**
  - `(role = 'literature' AND display_num IS NULL AND attached_tree_id IS NULL AND subtree_num IS NULL)`
  - `OR (role = 'topic' AND display_num IS NOT NULL AND display_num >= 0 AND attached_tree_id IS NULL AND subtree_num IS NULL AND next_subtree_seq = 1)`
  - `OR (role = 'connection' AND attached_tree_id IS NULL AND display_num IS NOT NULL AND display_num >= 1 AND subtree_num IS NULL AND next_subtree_seq = 1)`
  - `OR (role = 'connection' AND attached_tree_id IS NOT NULL AND display_num IS NULL AND subtree_num IS NOT NULL AND typeof(subtree_num) = 'integer' AND subtree_num >= 1 AND next_subtree_seq = 1)`
  *（注意：显式要求 `subtree_num IS NOT NULL AND typeof(subtree_num) = 'integer' AND subtree_num >= 1` 至关重要，因为 SQLite 允许 `NULL` 通过简单的 `CHECK(subtree_num >= 1)`。）*
- **索引：**
  - 保留 `trees_role_num ON trees(role, display_num) WHERE display_num IS NOT NULL`。
  - 新增 `CREATE UNIQUE INDEX IF NOT EXISTS trees_attached_num ON trees(attached_tree_id, subtree_num) WHERE attached_tree_id IS NOT NULL;`
  - 新增 `CREATE INDEX IF NOT EXISTS trees_by_attached ON trees(attached_tree_id) WHERE attached_tree_id IS NOT NULL;`
- **父树角色与不可变性触发器：** 单靠自外键无法约束目标行必须为 `'literature'`，因此通过 `BEFORE INSERT` / `BEFORE UPDATE` 触发器（配合 Rust 写路径校验）保证：
  1. `attached_tree_id` 必须指向 `role = 'literature'` 的行（天然禁止自附着及“子树的子树”多层嵌套）；
  2. 已签发子树的 `attached_tree_id` 与 `subtree_num` 不可修改，且被附着文献行的 `role` 不可变更为非 `'literature'`；
  3. 文献行上的 `next_subtree_seq` 严禁回退（`NEW.next_subtree_seq >= OLD.next_subtree_seq`）。

### 2.2 兼容树锁的序号分配与碰撞规避

1. **列级作用域的 `coord_lock_tree_change` 触发器（`src/coord_lock.rs:104`）：**
   当前 `coord_lock_tree_change` 在 `BEFORE UPDATE ON trees WHEN {old_tree}` 下拦截整行任意更新。将其改为仅保护 `trees` 的全部封印列与身份列，允许在已锁定的文献树上单独推进 `next_subtree_seq`：
   ```sql
   CREATE TRIGGER IF NOT EXISTS coord_lock_tree_change
   BEFORE UPDATE OF
       tree_id, role, workspace, public_key, display_num, root_card_id,
       purpose, next_local_seq, created_at, attached_tree_id, subtree_num
   ON trees
   WHEN {old_tree}
   BEGIN SELECT RAISE(ABORT, 'zt: card is in a locked tree'); END;
   ```
   *（经 Astra 在 SQLite 实测验证：更新 `tree_id`、`created_at` 或混合更新 `SET next_subtree_seq = 2, purpose = purpose` 均被锁拒绝；仅更新 `next_subtree_seq` 可安全通过，既不削弱文献树锁与 `snapshot_v2` 坐标封印，也允许在已锁书籍上新建阅读子树。）*
2. **原子分配与历史句柄避让（`create_tree_tx`）：**
   - 在即时写事务内解析 `attached_to`（支持文献 `public_key` 或 `tree_id` UUID，校验 `role = 'literature'`）。
   - 读取父文献行的 `next_subtree_seq`，逐次跳过任何在 `card_handles`（关键：若旧书删除后重用同一 Citation key 建新书，`card_handles` 仍永久保留曾签发的 `Hart1995~1`）或 `trees.public_key` 中已存在的拼写，检查 `i64::MAX` 溢出，仅执行更新 `next_subtree_seq = k + 1` 的单列 `UPDATE`，随后插入根卡片（`cards.location = public_key`、`is_lit = 0`、`is_topic = 0`、`bibtex = NULL`），调用 `coord::register_root_card_tx` 并写入 `card_handles` 行 `(public_key, card_id, tree_id, 0)`。
   - 预览与回滚事务不消耗序号；`op_key` 重放返回已提交结果，不重复分配。
3. **修复既有分配器缺陷（`src/connection.rs:1181,1526`）：**
   - **修复 Bug：** `next_connection_number` 当前查询 `MAX(CAST(substr(handle, 2) AS INTEGER)) FROM card_handles WHERE instr(handle, '#') = 0`，会把 `A999~1` 错误解析为 `999` 从而污染全局 `~n` 分配。须将该扫描限定为独立根句柄（`handle GLOB '~[0-9]*' AND instr(handle, '#') = 0`）。
   - **修复 Bug：** `allocate_native_handle` 当前强依赖 `tree.display_num`，会导致所有附着子树创建首张原生卡片时失败。改为基于 `tree.public_key` 格式化（`format!("{}#{local}", tree.public_key)`），统一兼容 `~7#4` 与 `Hart1995~1#4`。

### 2.3 数据库迁移与转储（Dump）

- 将 `coord::SCHEMA_VERSION`（`4` → `5`）与 `coord::WRITER_EPOCH`（`4` → `5`）递增（保留已有 v2/v3/v4 升级路径）。
- 因 SQLite 无法用 `ALTER TABLE` 放宽旧表 `trees` 的 `CHECK` 约束，需沿用 ZET 标准表重建流程重建 `trees`（导入时先写父文献行再写附着行，重建前后校验 `card_style_assignments`/`tree_style_assignments` 与树锁证据，重装写入纪元函数与触发器，并执行 `PRAGMA foreign_key_check`）。
- **转储（`src/coord.rs:2968`、`src/dump.rs:553`）：** `coord::dump_export` 已使用 `SELECT * FROM trees` 并按列名生成 JSON 字段，`attached_tree_id`、`subtree_num` 与 `next_subtree_seq` 自动进入现有坐标转储；恢复时按父树先于子树顺序写入，无需动态 `metadata` 计数序列化。
- **一致性检查（`coord::check`）：** 扩展检查附着子树父节点为 `'literature'`、`subtree_num >= 1`、`card_handles` 根句柄存在且父节点 `next_subtree_seq > MAX(subtree_num)`。

---

## 3. 代码库全量审计：语法解析、护栏、锁、作用域与摘要工具链

通过对 `src/`、`tools/zt-check/` 与 `tools/zt-digest/` 的系统排查，发现多处隐含假定“关联树必然以 `~` 开头或拥有 `display_num`”。以下位置须统一收口至共享解析器及 `card_identity.filing_coord_id → coordinates.tree_id → trees`：

| 模块与位置 | 已核查的风险 / 旧假设 | 所需改动 |
|---|---|---|
| **核心语法与树解析** (`src/coord.rs:69,1286`) | `TreeRole::of_address`、`Handle::parse`、`Coordinate::parse`、`resolve_tree` 仅认 `~<n>`。 | 让 `Handle` 与 `Coordinate` 同时识别 `~<n>` 与 `<citation-key>~<k>`（保留独立树数字简写及 UUID 解析）。保持 `is_card_address` 拒绝 `<key>~<k>/<path>`。 |
| **归档辅助与结构写入** (`src/archive.rs:1140,3283`、`src/place.rs:45`、`src/tree_ops.rs:107`) | `archive::tree_id("Hart1995~1#4")` 会错误返回 `"Hart1995~1#4"`；`is_tree_root`、`is_tree_member` 等依赖旧前缀切分。 | 统一接入共享 `Handle`/`Coordinate` 解析与归档查找（`read::resolve`），禁止对关联树运行普通 Location 算术。 |
| **读取、统计与星图** (`src/read.rs:1087,1199`、`src/ops.rs:2652,3282`、`src/gui.rs:1874`) | `read::trees` 用 `GLOB '~[0-9]*'` 发现关联树并用 `starts_with('~')` 计数；`App::sky` 若未识别 `Hart1995~1` 为树根会报错 `"filing tree ... has no root"`。 | 基于 `trees` 与 `TreeRole::of_address` 枚举根并按 `filing_coord_id` 计数；`list_trees` 默认仍返回 Topic + Literature，请求 Connection 或全部时包含附着子树。 |
| **链接、写入门禁与学术结构** (`src/link.rs:468`、`src/gate.rs:1025`、`src/card_type.rs:73`、`src/model.rs:295`、`src/math.rs:318`) | 多处通过 `starts_with('~')` 区分关联树与文献树；`gate` 按首字符 `~` 判断原生卡片来源书；`model`/`math` 按首字符 `~` 排除关联树原生卡。 | 改为调用 `Handle::parse` / `TreeRole::of_address` / Home `role`。在 `Hart1995~1` 挂载 Model/Math/Term/Cited/Hub 卡片绝不赋予该子树学术成员资格。 |
| **SQL 锁兜底触发器** (`src/coord_lock.rs:129-139`、`src/tree_lock.rs:147,1696,3079`) | `coord_lock_native_insert` 仅匹配 `LIKE '~%#%'`；`coord_lock_native_move_in` 仅匹配 `GLOB '~*#*' OR LIKE '~%/%'`；`tree_lock` 检查 `starts_with('~')`。 | 结合 `card_handles`/`trees.role = 'connection'` 或扩展匹配模式，确保 SQLite 触发器对 `Hart1995~1#4` 与 `~1#4` 实施完全等价的锁拦截。 |
| **SQLite 范围扫描** (`src/read.rs:285,1014,1199`、`src/archive.rs:2307`) | 已在 SQLite 实测验证安全：`[Hart1995/, Hart19950)` 不命中 `Hart1995~1`（ASCII 中 `~`=126、`/`=47、`0`=48），`[Hart1995~1#, Hart1995~1$)` 精确隔离 `Hart1995~1#4` 与 `Hart1995~10#4`。 | 保留既有闭开区间扫描，切勿改用 `LIKE 'Hart1995%'`（否则还会误伤含合法 `_` 的 Citation key）。 |
| **Session、Seed 与 Extract** (`src/session.rs:2915`、`src/session/command.rs:485`、`src/dependencies.rs:760`、`src/connection.rs:2722`) | Session 路由与列表假定 `~` 开头；`seed` 与 `extract` 直接调用 `create_tree_tx`。 | Session 解析改走共享 `Handle`；为 `create_tree_tx` 与 `seed_connection_tree` 增加可选 `attached_to` 参数（未传时保持创建独立关联树）。 |
| **`zt-check` 与 `zt-digest`** (`tools/zt-check/src/text.rs:146`、`scope.rs:35`、`tools/zt-digest/src/...`) | **严重隐患：** `BOOK_CARD`（`^[^\d\|~][^/\|]*$`）与 `BOOK_ANCHOR`（`^[^\d\|~][^/\|]*/\d+$`）仅在**首字符**排除 `~`，会把 `Hart1995~1` 和 `Hart1995~1/2` 误判为文献笔记！`zt-digest` 亦有同类首字符 `~` 分支。 | 修正正则（禁止 `~` 出现在 `BOOK_CARD`/`BOOK_ANCHOR` 任意位置），同步更新 `zt-digest` 地址判定（保留模型编译器计划语言中 `D11~2` 分片标识语义不变）。 |

---

## 4. 工作区、准入、删除、树锁与写入作用域规则

| 操作 / 规则 | 设计规范 |
|---|---|
| **工作区归属（Workspace）** | 附着子树可归属于 `human` 或 `agent` 任一工作区，独立于父文献树的工作区，受 `Access::ensure_writable(child.workspace)` 约束。因此人类可在 AI 摘要生成的 `agent` 文献上建立受保护的 `human` 个人阅读子树（`zt mcp` 无法改写），开放作用域的智能体也可创建 `agent` 子树。 |
| **卡片准入与改归档（Refile）** | 与独立关联树完全一致：可挂载全库任意存活卡片（含同卡多坐标与作为单站门户的树根），可撰写原生 `idea`/`event`/`finding` 卡片并记录 `coordinate_edges`。改归档遵循 `ensure_same_tree_kind_boundary`：子树原生卡可在所属工作区内的主题树与关联树间改归档，不得移入文献树。 |
| **树锁独立性** | 锁定 `Hart1995` 封印其自身卡片与坐标，但**允许**在其上新建附着子树 `Hart1995~k`（§2.2）或编辑未锁定的子树。锁定 `Hart1995~1` 封印其自身结构，并按现有 v2 锁与 `pin`/漂移规则钉住所挂载的外部卡片（含 `Hart1995` 中的卡片）。附着关系本身不隐含锁或 pin。 |
| **整本删除父文献（`zt del --at Hart1995`）** | **若仍存在任何附着子树，则拒绝整本删除。** 在 `archive::plan_delete` 预览中列出阻塞子树（标识、工作区、锁状态），并在应用提交时再次校验。不做隐式级联删除，不增设 `--force` 开关：由用户先显式处置各附着子树。 |
| **清空父文献内容（`zt del --at Hart1995 --keep-root`）** | **允许执行**（受正常锁与 pin 约束）。保留父文献 `tree_id`、附着子树、序号及 `next_subtree_seq`。被删除的原书卡片在挂载了它们的附着子树中转为遗失坐标（Missing Coordinate），并在删除计划中如实预览；若存在活跃 pin 则拒绝删除。 |
| **删除单棵附着子树（`zt del --at Hart1995~1`）** | 沿用现有 `coord::classify_tree_filings` 关联树删除分类：子树根 `Hart1995~1` 退役；外部挂载卡片在原书留存；原生卡片若有符合条件且位于关联树的存活坐标则自动改锚（若仅存主题树坐标则提示先显式改归档），否则随子树退役。已签发永久句柄与 `subtree_num` 永不复用。 |
| **MCP 文献写入作用域（`zt mcp --scope literature`）** | 允许只读读取附着子树，但**拒绝写入任何附着子树**（包括 `agent` 工作区下的附着子树），覆盖建树、种子生成、挂载、按 `card_id`/句柄/`place:` 编辑、删除、样式修改及间接链接改写（`scope::ensure_literature_host_allowed`）。 |

---

## 5. 后端 API 与 MCP 接口

直接扩展现有连接/关联树接口（`src/connection.rs`、`src/mcp.rs`、`src/gui.rs`），不增设冗余路由族：

1. **摘要字段扩展（`tree_summary_with_lock`，由 `list_connection_trees` 与 `get_connection_tree` 共用）：**
   - 始终返回 `"attached_tree_id": string | null`、`"attached_to": string | null`（父文献**当前**的 `public_key`）与 `"subtree_num": number | null`。
   - 修复 `list_connection_trees(sort = "recent")`（`src/connection.rs:3741`）：改为按 `created_at DESC, tree_id DESC` 排序，避免附着子树因 `display_num IS NULL` 导致逆序失效。
   - 为 `list_connection_trees` 增加可选过滤参数 `attached_to`（文献 `public_key` 或 `tree_id` UUID）；传入时按 `subtree_num ASC` 数值顺序返回该书的全部附着子树；不传时保持返回全库关联树目录。
2. **创建与种子生成（`create_connection_tree`、`seed_connection_tree`）：**
   - 两者的参数与 MCP Schema（`src/mcp.rs:1778`）均新增可选 `attached_to`（文献 `public_key` 或 `tree_id` UUID）。
   - 返回对象包含 `tree`、`tree_id`、`role`、`workspace`、`attached_tree_id`、`attached_to` 与 `subtree_num`。
   - `seed_connection_tree` 将 `attached_to` 与 `workspace` 纳入确认计划，使带卡片新建子树在单事务内原子完成。
3. **GUI `POST /api/connection` 与修订号一致性：**
   - GUI 复用 `POST /api/connection`（`list_connection_trees`、`create_connection_tree`、`seed_connection_tree`、`place_card`、`edit_connection_tree`、`get_connection_tree`）。
   - `state.connTrees` 记录其列表的 `archive_revision`；仅当列表修订号与当前宿主树修订号一致时才渲染切换栏并开放新建操作，消除页面冷启动或直达深链接时的竞态错位。

---

## 6. GUI 设计：文献树视图、子树切换栏、Crossings 与便携导出

### 6.1 文献树视图内部（`src/gui/app.js`、`src/gui/index.html`、`src/gui/app.css`）

1. **上下文锚点 = 当前展示的宿主树（`attached_tree_id`）：**
   - 无论当前停留在文献树本身（`state.tree.kind === 'literature'`）、原书普通卡片，还是某棵附着关联子树（`state.conn.tree.attached_tree_id != null`），**子树切换栏**始终锚定该文献树的 `tree_id`。
   - **关键边界：** 当用户在 `Hart1995~1` 中点击一张挂载进来的外部卡片（例如主题卡 `3/2`）时，`readStationCard` 从 `3/2` 的归属地读取正文，切换栏**仍停留在 `Hart1995`（保持高亮 `~1`）**，左侧抽屉栏保持当前宿主工作区；编辑标题/正文按 `can_edit_card`（归属地权限）校验，而移动站位、编辑位置短注、挂载或树操作按 `can_edit_coordinate`（宿主子树权限）校验。点击显式的“在归属树打开（Open at Home）”才离开当前文献语境。
2. **子树切换栏（Subtree Switcher Bar）：**
   - 渲染于 Map 舞台顶部栏位（在 `renderStage` 进入 `connView` 早退路径前渲染，`src/gui/app.js:4193`；在 Table、Constellation 与便携离线模式中隐藏）：
     `[Book · Hart1995]  [~1 论证结构]  [~2 实证对照 (human)]  [… / 搜索筛选]  [+ 新建子树]`
   - 严格按 `subtree_num` 数值升序排列（`~1, ~2, ..., ~10`）。
   - 展示所有可读的附着子树（跨工作区子树佩戴 `human` / `agent` 徽章）。
   - 无标题子树显示为 `~<k> (untitled)`（同步更新 `src/gui/app.js:2025` 的 `untitledRoot` 正则以识别 `<key>~<k>`）。
   - 支持横向滚动，并在子树较多时提供轻量的搜索过滤浮层。
3. **文献视图内的快速挂载与新建：**
   - **从原书卡片（Map 右键菜单 / Reader 操作栏）或 Table 桌面：**
     - *“加入子树…（Add to subtree…）”* → 选择已有 `Hart1995~k`（默认以 `edge: "direct"` 挂在其根坐标 UUID 下作为主干起点，或挂在指定站位之后），复用 `place_card` 的位置短注审查与 `already_placed` 提示。
     - *“以此卡新建子树”* / *“从桌面卡片新建子树”* → 调用附带 `attached_to: book.tree_id` 的 `seed_connection_tree`（单事务原子建树并挂载）。
     - 切换栏上的 *“+ 新建子树”* → 调用 `create_connection_tree` 立即生成空附着子树（在 Owner 模式下查看 `agent` 文献时允许选择建在 `human` 或 `agent` 工作区）并直接跳转打开。
4. **Crossings 按子树筛选与出口坐标 Bug 修复（`src/gui/connections.js`、`src/gui/app.js:4819`）：**
   - 在文献主树 Map 上，保留 `#cross-toggle` 的焦点/全图开关，并增设紧凑的**来源筛选器**（默认 `All crossings` 显示全部跨书与附着投影，或单独筛选某一棵附着子树 `~1`、`~2`……）。
   - `CONN.crossingIndex` 仍基于完整 `crossings` 对象缓存以保持车道偏移（`14 px`）稳定，仅在绘制前按所选树 UUID 过滤 `visibleCrossings` 输出；切换文献或删除当前选中子树时重置筛选。
   - **修复出口坐标身份错位：** `exits_by_coord` 以**交叉树站位 UUID** 为键，而文献 Map 节点持有的是**文献出现位置 UUID**。应将文献节点 UUID 与 `stations[].target_coord_ids` 匹配，读取对应站位的 `exits_by_coord` 计数并直接跳转到该站位（若同一卡片在交叉子树中出现多次，则弹出选择）。

### 6.2 抽屉栏、工作台、路由、树菜单与删除回退

- **抽屉栏与工作台（`renderRail`、`renderConnectionDrawers`、`renderDesk`、`connectionZone`）：**
  - 文献抽屉与桌面书堆保留在各自工作区内，并在表面显示全部可读附着子树的汇总徽章（如 `2 subtrees`）；将该计数纳入 `treesSig` 与 `deskSignature`，确保在 `agent` 文献上新建 `human` 子树时文献徽章实时刷新。
  - 每棵附着关联树仍在**各自所属工作区**的关联树列表/区域中以 `<key>~<k>` 呈现（提示中附带父文献当前标题，并纳入 `syncConnectionDrawers` 签名），使跨工作区建立的 `human` 子树在 `human` 工作区依然一目了然。
- **前端路由与地址解析（`connections.js`、`app.js`）：**
  - 更新 `connections.js::treeOf` 与 `roleOf`（当前仅匹配 `^~\d+` 与 `startsWith('~')`），确保 `Hart1995~1`、`Hart1995~1#4`、`Hart1995~1/2` 均正确解析至树 `Hart1995~1` 与角色 `'connection'`。
  - 更新 `app.js::addressTree`、`go` 与 `route`（`/^~\d+$/`、`/^~\d+#\d+$/` 以及 `app.js:2876-2885` 的 `listed.home.startsWith('~')`），优先采用服务端返回的 `tree_id`、`home_tree_id`、`home_role` 与 `filing_coord_id`。
- **菜单与树锁（`app.js:10323,10734`、`lock.js:434`）：**
  - 修复 `app.js::lockKind` 对 `<key>~<k>` 的角色识别，正确显示为 `"Connection tree"`。
  - `Tree ▾` 菜单精确作用于当前选中的文献书或当前附着子树（导出、加锁/解锁、编辑 `purpose` 调用 `edit_connection_tree`、删除树）。
- **删除与刷新回退（`app.js:2723,3220`）：**
  - 删除或刷新前记录当前展示的**宿主 `tree_id` 与 `attached_tree_id`**。
  - 若当前站位被移除，重新打开宿主树根；若当前附着子树被删除，自动回退至其存活父文献树（通过 `attached_tree_id` 从最新 overview 解析当前 `public_key`）；若仅删除了兄弟子树，则保持原地不动，不打断阅读。

### 6.3 便携导出（`src/export.rs`、`src/gui/portable-rules.js`）

- 保持**单树 Portable v4 导出**（`zt export Hart1995` 导出文献树本身；`zt export Hart1995~1` 导出该附着关联子树）。
- 修复 `export::folder_name`（`src/export.rs:117`）保留字面量 `~`，避免 `Hart1995~1` 与合法 Citation key `Hart1995-1` 映射成同一文件夹名发生覆盖冲突。
- 更新 `export::write`、`portable-rules.js`（`treeKey`、`roleOf`、`nearestAncestor`、`linkFacts`）以及 `connectionAnswer`（校验请求树与打包树一致，防止离线请求不存在的 `Absent~5` 时误返当前打包树）。在 `PORTABLE` 模式下隐藏子树切换栏。

---

## 7. Astra 评审总结与被驳回的过度设计

Astra 对 Rust 核心、SQLite 模式与触发器、`zt-check`、`zt-digest`、`export.rs` 及前端 JS 进行了两轮只读代码审计（会话 `01a26401-c77b-7a22-a56c-3677e1a71931`）。

### 7.1 采纳的 Astra 高价值缺陷发现
1. **`next_connection_number`（`src/connection.rs:1181`）：** `MAX(CAST(substr(handle, 2) AS INTEGER))` 会把 `A999~1` 解析为 `999` 从而破坏全局 `~n` 分配，须限定为 `GLOB '~[0-9]*'`。
2. **`allocate_native_handle`（`src/connection.rs:1526`）：** 强依赖 `display_num` 会使附着子树首张原生卡创建失败，改为基于 `tree.public_key` 生成。
3. **SQL 锁触发器漏网（`src/coord_lock.rs:129-139`）：** `coord_lock_native_insert` / `move_in` 仅识别 `~` 开头字符串，会导致 `<key>~<k>#<m>` 绕过 SQLite 底层锁防护。
4. **`zt-check` 正则误判（`tools/zt-check/src/text.rs:146`）：** `BOOK_CARD` / `BOOK_ANCHOR` 仅在首字符排除 `~`，会把 `Hart1995~1` 与 `Hart1995~1/2` 误认作文献笔记。
5. **GUI 路由、出口坐标与导出冲突：** `treeOf` / `roleOf` / `listed.home.startsWith('~')` 导致 `Hart1995~1#4` 跳转失败；`folder_name` 使 `Hart1995~1` 与 `Hart1995-1` 同名碰撞；`exits_by_coord` 与文献 `coord_id` 键空间错位；`list_trees(sort="recent")` 因 `display_num IS NULL` 排序失效；`portable-rules.js::connectionAnswer` 在离线包内误答外来树查询。

### 7.2 明确驳回并裁剪的三项 Astra 过度设计
1. **驳回：Portable Export v5 多树打包格式。** Astra 第一轮提议将文献树连同全部附着子树打包为全新的 v5 格式、引入包级站位 ID 并重写离线路由与切换器。**驳回理由：** `CONTEXT.md:80` 与 `connection-trees-free-proposal.md:90` 已明确 `zt export` 为**单树便携导出**。保持 v4 单树边界、仅修复 `folder_name` 冲突与 `portable-rules.js` 识别逻辑即可完备且零冗余。
2. **驳回：动态 `metadata` 计数键（`subtree_seq:<uuid>`）与自定义转储序列化器。** Astra 第一轮为绕开 `coord_lock_tree_change` 整行锁定触发器，将 `next_subtree_seq` 拆出 `trees` 写入 `metadata` 并要求新增 dump 计数器读写。**驳回理由：** `trees` 表本就存有 `next_local_seq`；直接将 `next_subtree_seq` 放在 `trees` 上，并将 `coord_lock_tree_change` 精确限定于 11 个被封印的列（`tree_id, role, workspace, public_key, display_num, root_card_id, purpose, next_local_seq, created_at, attached_tree_id, subtree_num`），即可自动跟随 `SELECT * FROM trees` 完成转储且锁安全性等价。
3. **驳回：在人类抽屉栏制造“跨工作区书目引用分组”。** Astra 第一轮建议在人类工作区的文献区中为挂有人类子树的 `agent` 文献额外生成伪引用分组。**驳回理由：** 保持文献区抽屉严格按所属工作区隔离（仅附带全工作区统计的附着子树数量徽章），每棵附着子树正常列于自身工作区的关联树抽屉/工作台中，而进入文献树视图后切换栏展示该文献全部可读附着子树，结构更清晰、状态签名更简单。

---

## 8. 实施验收测试矩阵（Acceptance Gate）

1. **并发与跨工作区序号分配：** 在同一文献上同时创建 `human` 与 `agent` 附着子树；验证 `k` 单调唯一、预览/回滚不消耗序号、`op_key` 幂等重放、文献删建重用 Citation key 时自动跳过 `card_handles` 历史占位，且 `A999~1` 不影响独立 `~n` 分配。
2. **Citation key 更名与句柄永久性：** 将 `Smtih2024` 更名为 `Smith2024`，把 `Smtih2024~1#4` 改归档至 `~8` 后删除 `Smtih2024~1`，验证 `[[Smtih2024~1#4]]` 仍可打开存活卡片，且即使新文献重用 `Smtih2024` 也无法抢占已签发句柄。
3. **树锁与 SQL 底层触发器：** 在已锁定文献树上成功新建附着子树；验证 `coord_lock_tree_change` 仍拦截所有封印列（含 `tree_id`/`created_at` 与混合更新）；验证 `coord_lock_native_insert`/`move_in` 与 v2 pin 在 Rust 与裸 SQL 路径上均正确拦阻。
4. **删书与 `--keep-root`：** 验证存在附着子树时整本删书被拒绝（含预览后新建子树使确认失效）；验证 `--keep-root` 保留附着子树并将受删原书卡片的挂载转为遗失坐标。
5. **写入作用域与摘要工具链：** 验证 `zt mcp --scope literature` 通过地址、句柄、UUID、书签、批处理或间接链接改写均无法修改任何附着子树；验证 `zt-check` 与 `zt-digest` 将 `Hart1995~1`、`Hart1995~1#4` 识别为关联树而非文献笔记。
6. **GUI 与 Portable v4 端到端：** 在包含 `~1`、`~2`、`~10`、无标题子树、同卡多挂载及跨工作区子树的文献中，验证切换栏数值排序、挂载外部卡时保留文献宿主上下文、按子树筛选 `Crossings` 与 `target_coord_ids` 出口跳转、删子树回退父文献，以及单树 v4 导出（`Hart1995` 与 `Hart1995~1` 目录不碰撞，离线查询 `Absent~5` 正确拒绝）。
