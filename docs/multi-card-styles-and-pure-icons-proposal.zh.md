# 多样式组合与纯图标样式：提案与技术设计

Owner: Xingtong Chen  
状态：提案（基于 `zt` 0.74.1 提交 `39a56b2a`，承接 `docs/card-styles-proposal.zh.md`）。本设计已完成两轮与 Astra `gpt-6.2-astra` 的深入讨论、细节补全与过度设计反驳。  
涉及范围：`src/card_style.rs`, `src/coord.rs`, `src/archive.rs`, `src/ops.rs`, `src/read.rs`, `src/connection.rs`, `src/mcp.rs`, `src/scope.rs`, `src/gui.rs`, `src/dump.rs`, `src/export.rs`, `src/session.rs`, `src/gui/app.js`, `src/gui/app.css`, `src/gui/connections.js`, `src/gui/portable-rules.js`, `skills/zt/SKILL.md`, `tests/`

---

## 摘要

本文档将 ZT 的**自定义卡片样式（`card_styles`）**（`0.73.0` 引入、`0.74.0`–`0.74.1` 增加印章）从“每张卡片至多一个样式”扩展为**卡片多样式无序组合与一等纯图标样式**：

1. **完全尊重 `0.73.0`–`0.74.1` 既有框架：** 保留统一的 `card_styles` 定义表（`style_id`、`workspace`、`name`、`fill`、`edge`、`svg`）、工作区隔离（`human` 与 `agent`）、基于不可变 `card_id` / `tree_id` 的绑定生命周期、`0.70.1` 主归档树素色卡纸规则、树锁（Tree Lock）兼容，以及与 `card_type`、`side`、`term` 的严格正交性。
2. **一等纯图标样式与丰富图标库：** 将仅含 `svg` 的定义（`fill = NULL, edge = NULL, svg IS NOT NULL`）正式作为**纯图标样式**，在素纸上绘制清晰的单色线框印章，并与带色印章样式（如*古埃及*蓝底金字印章）并行使用。将静态起始模板拆分为纯色**卡面模板**（`Revisit`、`Compare`、`Question`、`Core` 设为 `svg: null`）与按需创建的**起始图标模板库**（如*古埃及*、*人物传记*、*原始文献*、*制度与法律*、*经济与贸易*、*宗教与文化*、*地理场所*、*方法与模型*等）。
3. **卡片多样式无序组合与要素容量规则：** 卡片支持绑定无序的 `style_id` 集合（`PRIMARY KEY (card_id, style_id)`），展示顺序按 `style_id` 确定性排序（无需用户拖拽排序或维护顺序字段）。依据卡片物理通道容量区分不同样式要素：
   - **图标/印章样式（`svg IS NOT NULL`）可多选叠加：** 同一张卡片可同时挂载任意多个纯图标或带色印章样式（例如*古埃及* + *人物传记*），在首行主归档树印章之后并排呈现为统一印章组（若某张卡片印章与主归档树样式 `tree_style_id` 相同，仍自动去重隐藏）。
   - **卡面样式（`svg IS NULL`）单卡互斥：** 一张卡片只有一个卡面底色（`fill`）与一条右侧强调边（`edge`），因此每张卡片除多个印章外，至多绑定**一个**卡面样式。树（`tree_style_assignments`）继续保持单样式绑定。
4. **经两轮 Astra 讨论与反驳精简：**
   - **反驳过度设计 #1（`expected_style_ids` CAS 校验与确认弹窗）：** 否决 Astra 第一轮提出的 `Apply/Cancel` 草稿弹窗与 `expected_style_ids` 并发冲突恢复界面，改为**点击即生效、保持打开**的选择器（按点击序列化发送 `add_card_style`、`remove_card_style`、`set_card_surface`），保留单击挂载图标的效率，同时天然避免并发覆盖无关印章。
   - **反驳过度设计 #2（多样式下旧字段返回 `null` 的语义陷阱与冗余工具）：** 否决在卡片有 2 个以上样式时让旧标量字段 `style` / `style_id` 返回 `null` 的做法（这会误导读取方把多样式卡片误判为无样式），并将 4 个写工具精简为 3 个正交原语（`add_card_style`、`remove_card_style`、`set_card_surface`）；实时 ZT 全量切换为 `style_ids` + `styles` 字典，仅在离线导出阅读器（`portable-rules.js`）边界保留对旧版标量格式的后向兼容。
   - **修复既有漏洞与不一致：** 修复当前 `STARTER_STYLES` 全部带有 `svg` 导致 4 个起始样式全变印章、无法给卡面染色的 bug；统一 `[主归档树印章] [卡片印章...]` 顺序（修复阅读器中卡片印章反而在树印章之前的错位）；补充印章改卡面时的 `BEFORE UPDATE OF svg` 冲突保护；补齐搜索预览（Finder）和 `connections.js` 的样式透传；明确 `DUMP_VERSION = 3` 无需升版。

---

## 第一部分：产品提案

### 1. 概念模型：同一张 `card_styles` 表中的两种视觉角色

`card_styles` 仍保持 `{ style_id, workspace, name, fill, edge, svg }` 六个字段，不新增表或 `kind` 枚举列。样式在卡片上的表现完全由 `svg` 是否存在决定（沿用 `zt 0.74.1` 规则）：

| 派生角色 | 字段形态 | 在卡片上的视觉呈现 | 单卡容量 |
|---|---|---|---|
| **纯图标样式** | `svg IS NOT NULL`, `fill = NULL`, `edge = NULL` | 单色线框印章（`.zt-card-seal`，透明底，卡片上取 `var(--ink)`，树印章沿用 `currentColor`）。 | **多个**（无序集合） |
| **带色印章样式** | `svg IS NOT NULL`，设 `edge` 和/或 `fill` | 独立色块印章盒（`edge` 绘边框与图标；同时设 `fill` 时填充盒底；仅设单色时为该色线框印章），不染色卡片纸面（`0.74.1`）。 | **多个**（无序集合） |
| **卡面样式** | `svg IS NULL`，设 `fill` 和/或 `edge` | 卡片淡底色（`fill`，通过 `color-mix` 混入 `--stock`）和/或右侧 3 px 内嵌通高强调条（`edge`）。 | **至多 1 个** |

**为何这样划分能精准实现“有的样式元素可共存、有的不能”：**
- **图标/印章**各自占据首行独立方框，彼此互不覆盖；因此同时给卡片贴上*古埃及*（蓝底金字印章）、*人物传记*（纯图标线框印章）和*原始文献*（纯图标线框印章）完全清晰。
- **卡面底色（`fill`）与右侧强调边（`edge`）** 作用于整张卡片纸面。限制每张卡片至多绑定一个卡面样式，可防止多块底色混杂或右侧边条互相覆盖，同时允许任意一张卡片把**一个卡面样式**（如*待重读*）与**任意多个图标印章**（如*古埃及* + *人物传记*）自由组合。
- **顺序无关：** 绑定以集合 `(card_id, style_id)` 存储，按 `style_id` 升序确定性排列（修改样式名称不会导致印章位置跳动）。

### 2. 决定设计的典型场景

假设：
- 主题树 `0`（Conquests）未设树外观。
- 主题树 `1`（Egypt Notes）设有树外观 **Egypt**（`fill` = `#1e3a8a` 青金石蓝，`edge` = `#d4af37` 金色，`svg` = 金字塔图标）。
- 工作区内另定义了两个样式：
  - **Biography**（`fill = null, edge = null, svg = <人物传记图标>`）——**纯图标样式**。
  - **Revisit**（`fill = "#f7d6dc", edge = "#8b1e2f", svg = null`）——**卡面样式**。
- 卡片 `0/1` 记述了一位古埃及将领的生平。用户为卡片绑定 **Egypt**、**Biography** 和 **Revisit**，并将其两次挂载到关联树 `~7`。随后，用户将卡片的归档坐标移到 Egypt Notes 的 `1/1`。

| 视觉通道 | 在主归档树 Conquests 中 | 在关联树 `~7` 的两处挂载 | 改档到 Egypt Notes 的 `1/1` 后 |
|---|---|---|---|
| **卡面底色（`--zt-fill`）** | 淡玫瑰红（`Revisit`） | 淡玫瑰红（`Revisit`） | 淡玫瑰红（`Revisit`） |
| **右侧强调条（`--zt-edge`）** | 深红色（`Revisit`） | 深红色（`Revisit`） | 深红色（`Revisit`） |
| **顶部来源色带** | 无（主归档树内） | Conquests 来源色 | `~7` 的挂载使用 Egypt Notes 的金色和青金石蓝 |
| **首行印章组** | `[Egypt 卡片印章]` + `[Biography 线框印章]` | `[Egypt 卡片印章]` + `[Biography 线框印章]` | `[Egypt 主归档树印章]` + `[Biography 线框印章]`。主归档树印章隐藏重复的 **Egypt** 卡片印章。数据库仍保留全部 3 条卡片绑定。 |
| **清除 `Revisit`（恢复素面）** | 纸面恢复素色 `--stock`，两个印章继续显示 | 纸面退回 Conquests 来源底色，两个印章继续显示 | 在主归档树内，纸面恢复素色 `--stock`，两个可见印章继续显示 |

### 3. 交互设计与选择器体验

1. **点击即生效、保持打开的样式选择器：**
   - 打开卡片的**样式**菜单时，同一工作区样式库按视觉角色分为两组：
     - **图标与印章（`svg IS NOT NULL`）：** 可搜索的多选列表。勾选/取消勾选立即发送 `add_card_style` / `remove_card_style` 并重绘，菜单保持打开且保留搜索词与焦点；贴 2 个图标只需 2 次点击，且不会误覆盖并发添加的其他样式。
     - **卡面与边条（`svg IS NULL`）：** 单选组，首项为**素面（无卡面样式）**，其后为工作区内全部纯色卡面样式。点选后通过 `set_card_surface` 原子替换或清空卡面样式，绝不触动已挂载的印章。
   - **按需创建的双起始模板组：**
     - 点击未创建的**起始图标**，立即创建纯图标定义（`fill: null, edge: null, svg`）并绑定到当前卡片。
     - 点击未创建的**起始卡面**，立即创建纯色卡面定义（`fill, edge, svg: null`）并设为当前卡面样式。
   - 仅保留**关闭**按钮（或按 `Esc` 退出），选择器内部串联排队发送请求以保证快速连点按序提交。
2. **样式编辑器：**
   - 当 SVG 非空时，颜色标签动态显示为**印章底色 / 印章边框与图标**；SVG 为空时显示为**卡面底色 / 右侧强调条**。
   - 点击编辑器内的起始图标按钮，**仅填入 `svg` 文本**，保留用户当前填写的 `fill`/`edge` 颜色。
   - 若编辑样式时清空 `svg`（将印章转为卡面样式），而某张卡片已同时绑定了另一个卡面样式，服务端原子拒绝并给出 `surface_style_conflict` 提示（含受影响卡片数与示例地址），编辑器保持打开以便调整。
3. **树外观：**
   - 保持不变：每棵树至多绑定一个树样式（`tree_style_assignments`），树选择器仍为单选（选择“自动配色”清除）。

---

## 第二部分：技术设计

### 4. 数据库表结构、互斥触发器与迁移（`SCHEMA_VERSION = "4"`）

#### 表结构（`src/card_style.rs`）
`card_styles` 与 `tree_style_assignments` 表结构不变；将 `card_style_assignments` 主键由 `(card_id)` 改为 `(card_id, style_id)`：

```sql
CREATE TABLE card_style_assignments (
    card_id   TEXT NOT NULL,
    workspace TEXT NOT NULL,
    style_id  TEXT NOT NULL,
    PRIMARY KEY (card_id, style_id),
    FOREIGN KEY (card_id, workspace)
        REFERENCES card_identity(card_id, owner_workspace) ON DELETE CASCADE,
    FOREIGN KEY (style_id, workspace)
        REFERENCES card_styles(style_id, workspace) ON DELETE CASCADE
);

CREATE INDEX card_style_users ON card_style_assignments(style_id, workspace);
```

- **无需额外 `(card_id)` 索引：** 复合主键左前缀即 `card_id`，已覆盖单卡样式查询、清空及卡片注销清理触发器；`card_style_users` 覆盖引用计数、级联删除与全局编辑冲突检查。继续保留普通 rowid 表（`src/coord.rs:590` 的 `verify_coordinate_fks` 以 `i64` 读取 `rowid`）。
- **双边界卡面互斥约束：**
  1. **绑定写入边界（`card_style_assignments` 的 `BEFORE INSERT` 与 `BEFORE UPDATE`）：** 保留原有存活身份校验（`card_identity.status = 'live'`），并新增：若待写入 `NEW.style_id` 对应 `card_styles.svg IS NULL`，当同一 `NEW.card_id` 已存在另一条 `svg IS NULL` 的绑定时触发 `RAISE(ABORT, 'zt: a Card can have at most one surface style')`（排除 `(NEW.card_id, NEW.style_id)` 以保持幂等，并在 `UPDATE` 时排除 `(OLD.card_id, OLD.style_id)`）。
  2. **样式定义修改边界（`card_styles` 的 `BEFORE UPDATE OF svg`）：** 触发条件 `WHEN OLD.svg IS NOT NULL AND NEW.svg IS NULL`：若绑定了 `OLD.style_id` 的任意一张卡片上还存在另一条 `svg IS NULL` 的绑定，触发 `RAISE(ABORT, 'zt: removing SVG would give a Card two surface styles')`。
  - `card_style::update_style` 在同一 `BEGIN IMMEDIATE` 事务中先执行等价查询，遇到冲突时返回结构化 `surface_style_conflict`（附受影响卡片总数与最多 5 条示例 `{ address, conflicting_style }`）。

#### 迁移与写护栏（`SCHEMA_VERSION = "4"`, `WRITER_EPOCH = 4`）
在 `src/archive.rs`、`src/coord.rs` 与 `src/card_style.rs` 中：
1. **`archive::initialize_database`（`src/archive.rs:56`）：** 在启动前段校验即根据库内版本注册对应写世代（`Some("2")` 注册 `2`，`Some("3")` 注册 `3`），避免后续元数据写入被旧世代触发器拦断。
2. **`coord::check_generation`（`src/coord.rs:498`）：** 显式识别 `None`、`"2"`、`"3"`、`"4"`，遇到 `"1"` 或 `>= "5"` 直接报错退出、不改动库文件。
3. **`coord::ensure_schema`（`src/coord.rs:644`）：**
   - `None`（全新或前坐标库）：直接安装世代 `4` 表结构（保留已有前坐标库备份）。
   - `Some("2")`：在启动写锁下 `VACUUM INTO` + `PRAGMA quick_check` 备份（`pre-styles-v4`），移除 `WRITER_TRIGGERS`，直接安装世代 `4` 样式表与触发器，注册 `WRITER_EPOCH = 4`，写入世代 `"4"` 并校验外键。
   - `Some("3")`：先确认世代 `3` 三张样式表存在，备份（`pre-multi-styles-v4`），在单个 `BEGIN IMMEDIATE` 事务中：
     1. 删除 `WRITER_TRIGGERS`。
     2. **先显式删除 `card_identity` 上的 `card_style_retire_cleanup` 触发器，再重建 `card_style_assignments`**（防止旧表改名或删除时引发触发器悬空或引用错表）。
     3. 将三列绑定数据暂存至临时表，删除旧 `card_style_assignments`，创建新复合主键表、`card_style_users` 索引与全部触发器，迁回数据，校验行数、存活状态与 `verify_coordinate_fks`，重装全表 `writer_fence_sql`（`WRITER_EPOCH = 4`），切换连接写世代至 `4`，记录世代 `"4"` 并提交。
   - `Some("4")`：不仅检查三张表存在，还要通过 `PRAGMA table_info(card_style_assignments)` 校验复合主键确实包含 `(card_id, style_id)` 两列（`pk > 0` 计数为 2），再幂等补装触发器。
4. **只读打开兼容（`src/card_style.rs:192, 458, 481`）：** `list_styles`、`read_archive_styles`、`card_style_name` 放行 `Some("3") | Some(SCHEMA_VERSION)`，避免未升级的世代 3 库在只读打开时丢失全部样式。
5. **测试夹具更新：** 更新 `tests/support/writer.rs`、`tests/multi_coord_storage.rs`、`tests/multi_coord_acceptance.rs`、`tests/card_styles.rs` 与 `src/coord.rs` 中的世代断言，将未知未来世代夹具移至 `"5"`，并保留对 **epoch-2 与 epoch-3 写者拦截**的专项测试。

---

### 5. 后端接口、MCP 工具、读取投影与 `WriteScope`

#### 存储读取与投影（`src/card_style.rs`, `src/ops.rs`, `src/read.rs`, `src/connection.rs`, `src/gui.rs`, `src/session.rs`）
- 将 `ArchiveStyles.card_styles` 由 `BTreeMap<String, String>` 改为 `BTreeMap<String, Vec<String>>`，查询按 `ORDER BY card_id, style_id` 加载；`tree_styles: BTreeMap<String, String>` 保持单值。
- 实时 ZT 统一采用复数形式，**不在多样式卡片上返回容易误导的 `style: null`**：
  - **详情接口（`get_card`、`/api/card`）：** 输出 `style_ids: Vec<String>`（无绑定时为 `[]`）、`tree_style_id: Option<String>` 以及响应级 `styles` 字典 `{ "<style_id>": CardStyle }`（同时为 MCP `get_card` 补齐 `archive_revision`，与 HTTP `/api/card` 对齐）；附带的 `station`/`coordinate` 行携带相同的 `style_ids` 与 `tree_style_id`。
  - **列表/树/位置接口（`get_cards`、`get_tree`、`get_connection_tree`、`get_tree_coordinates`、`list_coordinates`、`/api/tree`、`/api/connection`、`/api/places`、批量 `/api/resolve?ats=...`、`Snapshot::summary`）：** 每条存活卡片/位置记录携带 `style_ids: [...]` 与 `tree_style_id`（缺失挂载为 `[]` / `null`），并附顶层去重 `styles` 字典。单目标请求 `/api/resolve?at=...&summary=1` 保留现有响应字段，省略顶层 `styles` 字典。`/api/overview` 在树摘要上附带 `tree_style_id`（overview 已有全量 `styles` 字典）。
  - **根卡与宿主树区分（`read::tree`）：** 显式区分根卡自身的 `style_ids` 与宿主树的 `tree_style_id`。
  - **终端会话（`src/session.rs:444`）：** `card_style_names(conn, row_id)` 返回按序排列的样式名称列表并安静展示（如 `[styles: Egypt, Biography, Revisit]`）。

#### 写操作（`src/ops.rs`, `src/mcp.rs`, `src/gui.rs`, `src/scope.rs`）
以 **3 个正交卡片绑定原语**取代原有的单样式 `set_card_style`（均运行于 `ops::style_transaction`，支持地址 / Handle / `place:<coord_id>` / `card_id` 解析，保持工作区隔离与树锁无关性）：

| MCP 工具 | HTTP POST 路由 | 参数与语义 |
|---|---|---|
| `add_card_style` | `/api/card/styles/add` | `(at, style_id)`（兼容 `target` 别名）。追加 `(card_id, style_id)`；已存在则幂等返回 `changed: false`；若试图为已有卡面样式的卡片再追加第二个 `svg IS NULL` 卡面样式，返回 `surface_style_conflict`（HTTP `409` / MCP 错误）。 |
| `remove_card_style` | `/api/card/styles/remove` | `(at, style_id)`。仅移除这一条绑定；目标合法但本未绑定时幂等返回 `changed: false`。 |
| `set_card_surface` | `/api/card/surface` | `(at, style_id: Option<String>)`（键必须提供；传 `null` 表示恢复素面）。在单个事务内原子设置唯一 `svg IS NULL` 卡面样式（替换原卡面或清空），不触动任何已绑定的 `svg IS NOT NULL` 印章样式；若传入带 `svg` 的样式则拒绝（`not_a_surface_style`）。 |

- 三个写接口统一返回 `{ card_id, address, style_ids, changed, archive_revision }`，仅在 `changed == true` 时单次递增 `archive_revision`。
- `create_card_style`、`update_card_style`、`delete_card_style`、`set_tree_style` 与 `list_card_styles` 保持现有语义（仅 `update_card_style` 增加卡面冲突校验）。
- **`WriteScope`（`src/scope.rs`）：** 用同一套卡片样式范围判定函数同时覆盖四个位置（`check` 的 Literature 分支、`check` 的 `--beneath` 分支、`check_literature`、`check_allowed`），确保 `--scope literature` 仅允许非 Hub 文献卡、`--allow`/`--beneath` 校验解析后的 `card_id` 在允许列表中（`--beneath` 锚点本身不授权）、受限范围拒绝库编辑与 `set_tree_style`。同时将三个新 POST 路由全部注册到 `gui::writes_on_post`（`src/gui.rs:197`）。

---

### 6. 归档转储（`zt dp`）与离线导出（`zt export`）

1. **转储（`src/dump.rs`, `src/coord.rs:2888`, `src/card_style.rs:439`）：**
   - **`DUMP_VERSION` 保持为 `3`！** `coordinates.json` v3 的 `appearance.card_styles` 本身就是 `{ card_id, workspace, style_id }` 对象数组（`src/dump.rs:561`）。
   - 修复 `card_style::dump_export`，直接按 `(card_id, style_id)` 顺序输出全部绑定行。
   - 在 `tests/connection_portability.rs` 中将转储格式版本与目标数据库存储世代解耦，补充“一张卡片带两个样式从 v3 dump 重建至世代 4 存储”的往返测试。
2. **离线导出（`src/export.rs`, `src/gui/portable-rules.js`）：**
   - `cards.json` 外层版本保持 `4`，将 `appearance.version`（`src/export.rs:1094`）由 `1` 升为 `2`。
   - 导出卡片与坐标节点上的 `style_ids: [...]` 数组以及 `appearance.card_styles: { "<card_address>": ["<style_id>", ...] }`；`appearance.tree_styles` 保持标量；`appearance.styles` 仅保留被实际引用的定义。
   - 在 `portable-rules.js` 中同时兼容 `appearance.version = 1`（旧版标量 `card_styles[addr]` / `row.style` / `row.style_id`）与 `appearance.version = 2`（`style_ids` 数组，且显式 `[]` 覆盖陈旧标量）。保持损坏字段降级提示且不阻断读卡；若带色印章的 `svg` 校验失败被丢弃，其残留颜色绝不能溢出染红卡面。在只读路由拦截中补齐三个新 POST 路径。

---

### 7. 前端渲染、纯图标配色、布局预算与缓存失效

1. **外观解析与优先级（`src/gui/app.js`）：**
   - 将卡片绑定解析为 `{ homeSeal, cardSeals, surfaceStyle, treeStyle, homeKey, homeTreeId, hue, foreign, isRoot, missing }`：
     - **`surfaceStyle`：** 绑定中唯一 `svg == null` 的样式（若有）。
     - **`cardSeals`：** 绑定中全部 `svg != null` 的样式（含纯图标与带色印章），按 `style_id` 升序排列，并**隐藏**与主归档树 `treeStyle?.style_id` 相同的那枚印章（仅视觉去重，数据库绑定保留）。
   - **渲染优先级：**
     - **卡面底色（`--zt-fill`）：** `surfaceStyle.fill` →（外来挂载或根卡时）`treeStyle.fill` → 外来挂载自动 `--tree-tint` → `--stock`（遵守 `0.70.1`）。卡片上的印章不会屏蔽卡片的 `surfaceStyle`、外来底色或根卡底色。
     - **右侧强调条（`--zt-edge`）：** 仅取 `surfaceStyle.edge`。
     - **顶部来源色带：** 仅限存活的外来挂载（取主归档树墨色）。
     - **缺失挂载：** 覆盖一切装饰通道。
2. **纯图标印章墨色（`src/gui/app.js:732`, `src/gui/app.css:3365`）：**
   - `styleSeal(style)` 仅在 `edge ?? fill` 存在时输出内联 `--seal-ink`（`--seal-body` 规则不变：`edge && fill ? fill : 'transparent'`）。
   - `app.css` 中 `.zt-seal` 默认 `--seal-ink: currentColor`（保护抽屉、卡堆、芯片里的树印章随上下文着色），`.zt-card-seal` 默认 `--seal-ink: var(--ink)`（确保无色纯图标卡片印章即使在 `--ink-soft` 浅灰的 `.node.slip` 纸条上也清晰锐利）。
3. **统一印章组与各视图容量预算：**
   - 把原本拆散在 `#coord-stamps` 内的 `homeSeal` 与 `applyCardAppearance` 的 `row.before(seal)` 合并为**同一个 `.zt-seals` 容器**（`Home` 印章居首，`cardSeals` 按 `style_id` 紧随其后），彻底修正当前阅读器中卡片印章排在树印章前面的错位。
   - **各视图容量预算（依据 `layout.js:133` 与 `app.css:499, 2002` 固定行高设计）：**
     - **阅读器（`.card-head`）：** 自动换行，完整展示所有印章及名称。
     - **地图聚焦卡（`.node.focus`, `304×136`）：** 按顶行可用宽度展示（超出可换行或折叠为 `+N`）。
     - **地图邻近卡（`.node.near`, `236×76`）与桌面卡（`.tcard`, `236×150`）（顶部边距线上方均仅 18 px 高）：** 最多展示 **Home + 2 枚卡片印章** + `+N` 胶囊（完整名称保留在提示/无障碍标签中）。
     - **地图窄条卡（`.node.slip`, `236×30`，单行）：** 最多展示 **Home + 1 枚卡片印章** + `+N` 胶囊，为坐标与标题留足空间。
     - **模型板（`.mbn-node`）：** 在具名 `b.head` 瓦片（含 `.shrunk` 收缩态）内渲染印章组，并在 `settle()` 后重新应用。
     - **搜索预览（`Finder` `showPreview.draw`）、抽屉预览（Pull-out）与研习台（Study Desk）：** 调用 `applyCardAppearance`，与地图/桌面/阅读器保持一致。
     - **关联树适配层（`src/gui/connections.js:261`）：** 透传 `style_ids`、`tree_style_id` 与 `styles` 字典，移除旧标量 `style`/`styleId` 复制。
4. **缓存失效（`src/gui/app.js`）：**
   - **`appearanceSignature`：** 对齐序列化**全部**有序卡片样式定义字段 + 树样式签名 + 主归档/外来/根卡/缺失状态，保证仅修改样式名称、颜色或 SVG 时也能立即触发 DOM 重绘。
   - **增量样式字典合并：** 分页与 `/api/places` 字典统一走 `rememberStyle` 增量合并，`replaceStyles` 仅用于全量 `/api/styles` 与 `overview`；校验异步 `placeRow` 与 Finder 预览响应的 `archive_revision`，防止 `placeRow` 重绘时抹掉 `.zt-seals`。
5. **拆分起始模板库（`src/gui/app.js:9498`）：**
   - **`STARTER_SURFACES`**（`svg: null`）：*Revisit*（`#f7d6dc` / `#8b1e2f`）、*Compare*（`#dbeafe` / `#1e40af`）、*Question*（`#fef3c7` / `#92400e`）、*Core*（`#dcfce7` / `#166534`）。
   - **`STARTER_ICONS`**（纯图标，`fill: null, edge: null`）：*Egypt*（古埃及）、*Biography / Person*（人物传记）、*Primary Source*（原始文献）、*Law / Institution*（制度法律）、*Economy / Trade*（经济贸易）、*Religion / Culture*（宗教文化）、*Place / Geography*（地理场所）、*Method / Model*（方法模型）及基础几何符号。

---

## 第三部分：Astra 讨论与反驳总结

| 议题 | Astra 第一轮提案 | 讨论与反驳后的最终方案 |
|---|---|---|
| **选择器并发与保存交互** | `Apply/Cancel` 模态草稿 + `expected_style_ids` CAS 校验与冲突重选提示。 | **已反驳并精简：** 改为点击即生效、保持打开的选择器与排队串行提交（`add_card_style` / `remove_card_style` / `set_card_surface`），无 CAS 样板代码且天然保留并发印章。 |
| **实时接口后向兼容策略** | 保留标量 `style`/`style_id`（有 2+ 样式时返回 `null`）+ 保留 `set_card_style`（多样式时报错 `multiple_card_styles`）并新增 3 个工具。 | **已反驳并统一：** 消除多样式返回 `null` 的语义谎言与 4 工具冗余；实时 ZT 统一切换至 `style_ids` + `styles` 字典与 3 个正交写原语，旧标量兼容仅保留于离线阅读器边界（`portable-rules.js`）。 |
| **卡面互斥与全局编辑** | 单卡至多 1 个 `svg IS NULL` 卡面样式，在绑定写入与 `BEFORE UPDATE OF svg` 触发器双边界拦截并返回 `surface_style_conflict`。 | **已采纳：** 精确匹配卡片正反纸面容量限制，同时保护全局 `update_card_style` 原子安全。 |
| **纯图标墨色与起始模板** | 提议全局改 `var(--ink)` 回退，并发现 `STARTER_STYLES` 含 `svg` 导致无法染面的 bug。 | **已细化：** 仅 `.zt-card-seal` 回退 `var(--ink)`，`.zt-seal` 保留 `currentColor` 以不破坏树抽屉/芯片配色；起始模板拆为 `STARTER_SURFACES` 与 `STARTER_ICONS`。 |
| **Dump 与导出版本号** | 确认 `DUMP_VERSION = 3` 无需升级；`cards.json` 保持外层 `4`、`appearance.version = 2`。 | **已采纳：** 与 `src/dump.rs:561` 和 `src/export.rs:1094` 现有结构严丝合缝，避免多余版本膨胀。 |

---

## 第四部分：实现验收门禁（开发完成后逐项核验）

1. **多样式与纯图标生命周期：** 为一张卡片同时绑定 *Egypt*（带色印章）+ *Biography*（纯图标线框印章）+ *Revisit*（卡面）；验证移动、改档（含改档入 *Egypt* 树后仅视觉隐藏重复印章而数据库保留 3 条绑定）、`~n` 多次挂载、`--keep-root`、整树删除、`zt del --all` 与卡片删除清理。
2. **卡面互斥与全局编辑护栏：** 验证 `add_card_style` 追加第二个卡面样式返回 `surface_style_conflict`（`409` / MCP 错误）；`set_card_surface` 原子切换或置 `null` 素面且不动印章；`update_card_style` 剥离共存印章的 `svg` 时原子报错并给出冲突示例，解除冲突后成功全局生效。
3. **迁移与写世代护栏（`3 → 4` 与 `2 → 4`）：** 测试全新世代 4 初始化、`2 → 4` 与 `3 → 4` 升级（含 `VACUUM INTO` 备份、先删 `card_style_retire_cleanup` 再重建及多绑定迁回校验）、epoch-2 与 epoch-3 写者拦截、未知世代 `5` 拦截、世代 4 错主键检测，以及未升级世代 3 的只读兼容。
4. **权限、树锁与 `WriteScope`：** 验证 3 个写工具均执行 `Access::AgentOnly`、`WriteScope`（`literature`、`--allow`、`--beneath` 锚点拒绝）以及与树锁的正交独立性。
5. **前端各视图、容量预算与局部重绘：** 覆盖浏览器/Node 渲染测试：`[主归档树印章] [卡片印章...]` 顺序、纯图标 `var(--ink)` 与树 `currentColor`、6+ 印章下 `.slip` / `.near` / `.tcard` 的 `+N` 溢出与阅读器换行、Finder 预览外观、模型板 `b.head` 瓦片，以及仅改样式定义时的 `appearanceSignature` 实时重绘。
6. **转储与离线导出一致性：** 验证多样式卡片经 `coordinates.json` v3 dump 重建后完整保留；验证 `cards.json` v4（`appearance.version = 2`）以及 `portable-rules.js` 对 v1 标量与 v2 数组导出（含空数组 `[]` 覆盖和非法 SVG 不泄漏着色）的双向兼容。
