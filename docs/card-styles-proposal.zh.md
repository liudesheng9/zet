# 自定义卡片样式：提案与技术设计

Owner: Xingtong Chen  
状态：已在 zt 0.73.0 实现（2026-12-10）。设计已基于提交 `71252fac41e1975a754a34fd734f14adc712fc67` 与 Astra `gpt-6.2-astra` 完成两轮讨论、细节补全与过度设计反驳。  
涉及范围：`src/archive.rs`, `src/coord.rs`, `src/connection.rs`, `src/ops.rs`, `src/read.rs`, `src/scope.rs`, `src/mcp.rs`, `src/gui.rs`, `src/dump.rs`, `src/export.rs`, `src/session.rs`, `src/gui/app.js`, `src/gui/app.css`, `src/gui/connections.js`, `src/gui/portable-rules.js`, `tests/`

---

## 摘要

本文档提出并完整设计 **自定义卡片样式（`card_styles`）**：一套存放于 SQLite 表中、可由用户与智能体自由定义和修改的 ZT 卡片与树视觉标注层。

1. **自由定义、一处修改全局生效：** 用户可以自由创建命名样式，按需组合**卡面底色（`fill`）**、**强调边色（`edge`）**和**小型单色 SVG 图标（`svg`）**。修改一次样式定义，所属工作区内所有绑定该样式的卡片与树会立即同步更新。
2. **与关联树自动来源着色融为一体：** 目前 `src/gui/connections.js` 通过只存于前端内存、按打开顺序避让撞色的 FNV-1a 哈希（`treeHue`）为关联树（`~n`）中挂载的外来文献/主题卡片分配颜色。本设计将自动来源着色（改为基于永久 `tree_id` UUID 的确定性配色）与可选的**树外观（`tree_style_assignments`）**统一纳入同一套样式体系，同时严格遵守 ZT 的 `0.70.1` 规则（`docs/connection-trees-free-proposal.md` §7）：普通卡片在自己的主归档树（Home）内默认保持素色卡纸，除非卡片本身设置了专属样式。
3. **与术语卡、旁支卡及卡片类型严格正交：** 卡片样式属于纯展示层，绝不改动 `cards.card_type`（`idea`、`event`、`finding`、`model`、`hub`、`term`、`cited`）、坐标边 `edge`（`root`、`direct`、`side`）、`model_facet`、`term_name`、`hub_level`、`literature_type`、链接语义、`zt-check` 规则以及树锁（Tree Lock）的指纹与固定保护。视觉上各信号占据互不冲突的独立通道。
4. **经过两轮 Astra 讨论与反驳精简：** 明确否决并精简了 Astra 第一轮方案中的四项过度设计——（a）把自创 `[["M",12,2]]` JSON 指令数组 AST 简化为可读的安全受限 SVG 文本子集，（b）把普通样式操作上的强制 CAS 摘要校验简化为沿用 `set_literature_type_scoped` 模式的幂等即时事务，（c）把运行时 WCAG 对比度动态算色改回 ZT 既有的 `color-mix()` 混色与编辑器明暗双主题实时预览，（d）去掉离线导出 `cards.json` 中不必要的样式 ID 重映射——并修正了 Astra 初版中“树样式默认染红整棵主归档树内全部卡片”与 `0.70.1` 相矛盾的逻辑问题。

---

## 第一部分：产品提案

### 1. 用户能力

- **创建与编辑命名样式：** 在工作区样式库中自由创建任意数量的可复用命名样式（例如“核心主张”“待重读”“反例”“开放问题”）。`fill`、`edge`、`svg` 三个属性均可选，只要至少指定其中一项即可。
- **一键应用或清除：** 在地图（Map）、桌面（Table）或阅读器（Reader）中打开任意卡片的**样式**菜单，即可搜索并选择样式，或选择**使用默认外观**清除卡片样式。修改某个命名样式时，同一工作区内所有使用它的卡片和树会一起更新。
- **自定义树外观：** 在任意树的菜单中（侧边抽屉、桌面卡堆，或根卡上与**卡片样式**明确区分开的**树外观**操作），可以为该树指定一个命名样式，或恢复为**自动配色**。
- **按需创建的起始样式模板：** 界面可内置少量一键起始模板（例如带菱形图标的**待重读**、平行条纹的**待比较**、问号的**有疑问**、星形/靶心的**核心**）。这些只是用户点击选用时才写入 `card_styles` 的普通可编辑定义，在 `zt-check` 或工作流中没有任何特殊语义。

### 2. 决定设计的典型场景

假设文献树 `Smith2024` 使用青绿色的树外观（`edge` = 青绿，`fill` = 青绿，`svg` = 书本图标），其下的卡片 `Smith2024/3` 应用了卡片样式**待重读**（`fill` = 玫瑰红，`edge` = 深红，`svg` = 菱形）。现将 `Smith2024/3` 两次挂载进关联树 `~7`。

| 视觉通道 | 在关联树 `~7` 两个挂载位置的效果 | 在主归档树 `Smith2024` 地图中的效果 |
|---|---|---|
| **卡面底色（`fill`）** | 淡玫瑰色（取自**待重读**的 `fill`） | 淡玫瑰色（取自**待重读**的 `fill`） |
| **顶部来源色带** | 青绿色（`Smith2024` 树外观）——即使卡片三项全设仍保留 | 无（此处不是外来挂载） |
| **右侧强调边（`edge`）** | 右侧内嵌通高深红强调条 | 右侧内嵌通高深红强调条 |
| **卡片图标（`svg`）** | 标题旁显示玫瑰色**待重读**菱形图标 | 标题旁显示玫瑰色**待重读**菱形图标 |
| **主归档地址印记** | 青绿色 `Smith2024/3` 印记，附带书本图标 | 青绿色 `Smith2024/3` 印记，附带书本图标 |
| **坐标拓扑属性** | 两处挂载各自保留 `~7` 坐标、`direct`/`side` 边、批注与树内连线 | 保留 `Smith2024/3` 主归档坐标与 `direct`/`side` 边 |

- 清除 `Smith2024/3` 的**待重读**样式：`~7` 中的两处挂载自动退回 `Smith2024` 的青绿色来源底色（并继续显示青绿色顶边与书本印记）；在 `Smith2024` 自身地图中则恢复普通素色 `--stock` 纸面。
- 把**待重读**的 `fill` 从玫瑰红改成琥珀黄：`~7` 中的两处挂载、`Smith2024` 地图、桌面及阅读器同步变为琥珀黄。
- 把 `Smith2024` 的树外观从青绿改成靛蓝：即使 `Smith2024/3` 仍保持**待重读**，其顶部来源色带与所有 `Smith2024` 印记均同步变成靛蓝。
- `Smith2024` 中未单独设置卡片样式的其余普通卡片，在 `Smith2024` 自身地图中仍保持素色 `--stock`（遵守 `0.70.1`），而当它们被挂载到 `~7` 中时自动获得靛蓝来源色。

### 3. 核心产品决策

| 决策项 | 方案与理由 |
|---|---|
| **绑定粒度** | **每张卡至多一个命名样式，每棵树至多一个命名样式，坐标（Coordinate）不单独绑定样式。** 概念清晰，无需学习多样式叠加顺序。卡片携带其内容性质样式跨树跟随；树承载其来源外观。 |
| **树样式作用域（遵守 `0.70.1`）** | **树样式 = 树的来源外观，而非主归档树内所有普通卡片的默认底色。** 树样式仅作用于：（1）关联树或主题树中对该树卡片的**外来挂载**，（2）该树的**根卡**（根卡本身未设卡片样式时），（3）抽屉与桌面卡堆，（4）各处的归档/来源印记。普通卡片在自己主归档树内保持素色纸面，避免把 6,766 张卡的大型文献树染成一整片单色墙。 |
| **工作区隔离** | **每个工作区（`human`、`agent`）各自拥有独立的 `card_styles` 样式库。** 智能体不能修改人类卡片所绑定的样式；人类卡片挂载进智能体树后仍保持自身外观。 |
| **与树锁（Lock）的关系** | **已锁定的树仍允许修改样式**（前提是满足工作区与写入范围权限），沿用 `literature_types` 先例（`src/literature.rs:46`）。树锁保护的是卡片正文与结构，外观标注不改变正文与锁指纹。 |
| **`zt del --all` 行为** | **清除所有卡片与树绑定，保留 `card_styles` 样式定义库。** 删除全部卡片和树会清掉绑定关系，但用户精心配置好的可复用样式库留作下次建卡使用。 |

---

## 第二部分：技术设计

### 4. 数据库表结构与身份生命周期（`zt.sqlite3`）

在数据库中新增三张表，并为 `card_identity` 补充一个复合唯一索引：

```sql
CREATE TABLE card_styles (
    style_id   TEXT NOT NULL PRIMARY KEY,
    workspace  TEXT NOT NULL CHECK (workspace IN ('human', 'agent')),
    name       TEXT NOT NULL COLLATE NOCASE
               CHECK (length(name) BETWEEN 1 AND 64),
    fill       TEXT CHECK (fill IS NULL OR (
                   length(fill) = 7 AND substr(fill, 1, 1) = '#'
                   AND substr(fill, 2) NOT GLOB '*[^0-9a-f]*')),
    edge       TEXT CHECK (edge IS NULL OR (
                   length(edge) = 7 AND substr(edge, 1, 1) = '#'
                   AND substr(edge, 2) NOT GLOB '*[^0-9a-f]*')),
    svg        TEXT CHECK (svg IS NULL OR (
                   length(CAST(svg AS BLOB)) BETWEEN 1 AND 4096)),
    CHECK (fill IS NOT NULL OR edge IS NOT NULL OR svg IS NOT NULL),
    UNIQUE (workspace, name),
    UNIQUE (style_id, workspace)
);

CREATE UNIQUE INDEX card_identity_style_owner
    ON card_identity(card_id, owner_workspace);

CREATE TABLE card_style_assignments (
    card_id    TEXT NOT NULL PRIMARY KEY,
    workspace  TEXT NOT NULL,
    style_id   TEXT NOT NULL,
    FOREIGN KEY (card_id, workspace)
        REFERENCES card_identity(card_id, owner_workspace),
    FOREIGN KEY (style_id, workspace)
        REFERENCES card_styles(style_id, workspace) ON DELETE CASCADE
);

CREATE TABLE tree_style_assignments (
    tree_id    TEXT NOT NULL PRIMARY KEY,
    workspace  TEXT NOT NULL,
    style_id   TEXT NOT NULL,
    FOREIGN KEY (tree_id, workspace)
        REFERENCES trees(tree_id, workspace) ON DELETE CASCADE,
    FOREIGN KEY (style_id, workspace)
        REFERENCES card_styles(style_id, workspace) ON DELETE CASCADE
);

CREATE INDEX card_style_users ON card_style_assignments(style_id, workspace);
CREATE INDEX tree_style_users ON tree_style_assignments(style_id, workspace);
```

#### 为什么绑定 `card_id` 与 `tree_id`（而非 `row_id`、`coord_id` 或给 `cards` 加列）
- **`row_id`** 在删除后可能被 SQLite 复用；**`coord_id`** 只标识某一次挂载出现。`card_id`（`card_identity`）在移动、改主归档树（refile）、文献引文键改名及多次挂载期间均保持不变。调用方可通过坐标选中卡片，后端在写入前解析为存活 `card_id`。
- 采用独立附表而不修改 `cards` 表结构，可完全避免重建 `cards` 表，也不触碰 `src/tree_lock.rs` 的核心保护触发器。
- 复合外键 `(card_id, workspace)` 与 `(style_id, workspace)` 在数据库层面强制阻止跨工作区绑定（`trees` 在 `src/coord.rs:270` 已有 `UNIQUE(tree_id, workspace)`）。

#### 卡片退役清理触发器
由于 `card_identity` 采用**退役（`retired`）而非物理删除**（`src/coord.rs:402`），仅有外键无法在删卡时自动清除绑定，因此补充两条触发器：
1. **`BEFORE INSERT` / `BEFORE UPDATE` on `card_style_assignments`**：若目标 `card_identity.status != 'live'` 则报错中止。
2. **`AFTER UPDATE OF status ON card_identity WHEN OLD.status = 'live' AND NEW.status = 'retired'`**：在同一语句事务内执行 `DELETE FROM card_style_assignments WHERE card_id = NEW.card_id;`。

#### 生命周期行为矩阵

| 现有操作 | 样式结果 |
|---|---|
| `move_card`、地址压缩、引文键改名 | `card_id` 与 `tree_id` 不变，卡片样式与树外观自动跟随保留。 |
| `refile_card`、句柄提升、自动重定主归档 | 卡片保留 `card_style_assignments`；外来挂载时的来源色按新的 `home_tree_id` 更新。 |
| 移除 / 移动 / 重新绑定次坐标 | 不改变原卡片样式；被重新绑定的站点改显示新 `card_id` 的样式。 |
| `delete_card` | `identity_before_delete` 将身份转为 `retired` → 清理触发器删除卡片绑定。残存的失效挂载（missing mount）保持虚线空白框；旧地址或旧 `row_id` 复用不会找回旧样式。 |
| `zt del --at <root> --keep-root` | 保留根卡绑定与树绑定；仅真正退役的卡片清理绑定；空树重复执行仍为空操作。 |
| 删除整棵树（`delete_tree_hosts`） | `trees` 的 `ON DELETE CASCADE` 删除树绑定；重定主归档后存活的卡片保留其卡片绑定。 |
| `zt del --all` | `delete_all_hosts` 删除 `trees`（级联清理树绑定）；`DELETE FROM cards` 触发全员退役（触发器清理全部卡片绑定）；`card_styles` 定义库保留。 |

#### 规范化规则
- **名称：** 去除首尾空白，拒绝控制字符（NUL、`\r`、`\n`），长度为 1–64 个 Unicode 标量值（UI 输入端做 NFC 规范化，服务端不引入额外的 Unicode UCD 依赖库）。`COLLATE NOCASE` 防止同一工作区出现 ASCII 大小写重复名称。
- **颜色（`fill`、`edge`）：** 接口接收不区分大小写的 `#RRGGBB`，统一存为小写 `#rrggbb`。
- **更新语义：** 编辑接口提交完整的 `name`、`fill`、`edge`、`svg`（传 `null` 可清空某可选字段，但须满足三者至少其一非空）。`style_id` 与 `workspace` 创建后不可变更。

---

### 5. 迁移、写入围栏（`SCHEMA_VERSION = 3`、`WRITER_EPOCH = 3`）与权限

#### 为何必须升级坐标存储代数与写入器代数至 `3`
`src/coord.rs:449` 中的 `writer_fence_sql` 会枚举**库内全部非 `sqlite_*` 表**并安装检查 `zt_writer_epoch() IS NOT {WRITER_EPOCH}` 的触发器。若不升级代数，旧的 epoch-2 程序启动时仍会尝试读取或重装旧围栏，导致新表与旧写入器状态不一致。

#### 精确启动升级流程
在 `src/archive.rs` 与 `src/coord.rs` 中：
1. `coord::check_generation` 明确识别 `None`（旧版无坐标表）、`"2"`（升级来源）与 `"3"`（当前版本），在任何写操作前拒绝 `"1"` 或未知版本（如 `"4"`）。
2. 沿用现有的 `tree_lock` 升级前检查、合法 `cards_previous` 重建恢复与 `startup_guard` 顺序（树锁代数仍保持 `2`，`cards` 表与锁触发器完全不变）。
3. 对第 2 代旧库，在启动编辑锁内通过 `VACUUM INTO` + `PRAGMA quick_check` 建立经校验的升级前备份（复用 `src/coord.rs:541` 模式）。
4. 由于第 2 代旧库的写入围栏要求 `zt_writer_epoch() = 2`，升级过程必须在单一 `BEGIN IMMEDIATE` 事务内使用专有迁移连接完成交接：
   - 迁移连接初始注册 `zt_writer_epoch() = 2`（先移除旧围栏或兼容旧检查）；
   - 创建 `card_styles`、`card_style_assignments`、`tree_style_assignments`、索引 `card_identity_style_owner` 及退役清理触发器；
   - 对全库所有表（含三张新表）安装 `WRITER_EPOCH = 3` 围栏触发器；
   - 将迁移连接的 `zt_writer_epoch()` 切换为 `3`，更新 `metadata` 中的 `coordinates_schema_version = '3'`，执行 `PRAGMA foreign_key_check` 并提交。
5. 普通写入连接固定注册 `WRITER_EPOCH = 3`（不开放旧代数降级开关）。
6. 第 3 代库常规启动时，校验三张样式表均存在（缺表视为存储损坏报错，而非静默空样式库），再刷新围栏。
7. 同步更新 `tests/multi_coord_storage.rs:39`、`tests/multi_coord_acceptance.rs:685`、`tests/support/writer.rs:28`、`tests/connection_portability.rs:73` 和 `src/coord.rs:893` 中硬编码的 `"2"` / `"3"` 夹具（将“未知未来版本”测试移至 `"4"`，并保留 epoch-2 写入器被拒绝的测试）。

#### 树锁与 `WriteScope` 权限
- **树锁：** 样式操作不检查树锁与固定目标，也不修改 `lock_members.authored_fp` 或 `lock_coordinate_seals`。界面独立暴露 `can_style_card` 与 `can_style_tree`（与 `can_edit_card`、`can_edit_coordinate` 分离；失效挂载固定返回 `can_style_card = false`）。
- **工作区权限（`human` / `agent`）：**
  - 所有者 GUI：可管理两个工作区的样式库；每张卡或每棵树只能绑定同一工作区的样式。
  - 智能体 MCP（`Access::AgentOnly`）：可读取两区样式，仅可在 `agent` 区增删改定义与绑定。挂载人类卡片的智能体关联树无权修改该人类卡片或其人类主归档树的样式。
- **写入范围（`src/scope.rs`）：** 必须显式在 `WriteScope::check_literature` 与 `WriteScope::check_allowed` 中接入新工具（`check_allowed` 在 `src/scope.rs:447` 对未登记的非结构工具名会默认放行，必须堵住该漏洞）：
  - **文献范围（Literature scope）：** 仅当解析出的存活卡片其主归档树为文献树且非 Hub 卡时允许 `set_card_style`；禁止 `create/update/delete_card_style` 与 `set_tree_style`。
  - **`--allow` / `--beneath` 范围：** 仅当解析出的 `card_id` 位于 `allowed` 或 `made_here` 中时允许 `set_card_style`（`--beneath` 锚点本身不赋予修改样式权）；禁止库级与树级写操作。
  - **GUI 写入注册：** 将全部写接口登记到 `gui.rs::writes_on_post`（`src/gui.rs:197`）。

---

### 6. 来源解析与关联树整合

#### 权威来源解析（修复前缀推断缺陷）
目前 `src/gui/connections.js:305`（`treeOf(home_address)`）和 `src/gui/portable-rules.js:457`（`role(s.address)`）仍从地址字符串前缀推断主归档树。若关联树原生卡 `~7#4` 后续改归档至 `~8` 或提升进主题 `3`，地址前缀就会失真。
- **修复：** 存活卡片统一沿 `card_identity.filing_coord_id → coordinates.tree_id → trees` 解析权威主归档树，在站点响应（`src/connection.rs`）、存活卡片读接口与主题坐标摘要中明确返回 `home_tree_id`（UUID）、`home_tree_key`（`public_key`）与 `home_role`，并在离线导出 v4 数据中输出 `home_tree_key` 与 `home_role`（不泄露原始档案 `home_tree_id` UUID）。仅当读取缺少该字段的旧版离线包时，才保留历史字符串推断回退。
- **外来挂载判定：** 仅当 `status == 'live' && home_tree_id != host_tree_id`（离线包中比较 `home_tree_key != host_tree_key`）时为**外来挂载**。同树重复坐标（`is_filing == false` 且同树）不算外来挂载。

#### 确定性自动调色盘
- 移除 `src/gui/connections.js:260` 中依赖页面访问顺序的全局 `given` 避让表，改为 Rust 与 JS 字节一致的纯函数：
  - 关联树（`role == 'connection'`）：固定 `OWN_HUE = 36`（与 `--lit` / D6 一致）。
  - 主题树与文献树：`PALETTE[FNV1a_32(canonical_lowercase_tree_uuid) % 9]`，保留现有 9 种色相 `[112, 140, 164, 190, 214, 280, 300, 328, 354]`（避开焦点金色 `~85`、链接蓝色 `~255` 以及 `36` 附近的红橙色）。
- 好处：无需为自动颜色建库写行；改名、重启、不同打开顺序及离线导出均得到完全一致的树色。树数量超过 9 棵时的撞色由印记上的树名文字或用户自定义的 `tree_style_assignments` 区分。

#### 视觉通道优先级与无冲突 CSS 约定

| 视觉通道 | 解析优先级 | 渲染方式与 CSS 约定 |
|---|---|---|
| **卡面底色（`--zt-fill`）** | 1. 卡片自身 **`fill`**<br>2. 若为**外来挂载**（关联树或主题树中）：主归档树显式 **`fill`**，否则自动来源色相（`--tree-h`）<br>3. 若为**树根卡**：树显式 **`fill`**，否则沿用原角色根卡底色（`--topic-soft` / `--lit-soft`）<br>4. 其余：保持该表面原有 `--stock`（遵守 `0.70.1`） | 统一用 `color-mix(in oklab, var(--zt-fill) var(--tree-stock), var(--stock))`（浅色 `11%` / 深色 `14%`，同 `src/gui/app.css:3143`）仅设置 `background-color`，不覆盖卡面横线 `background-image`。窄条（slip）基于自身窄条底色混色。 |
| **顶部来源色带** | 仅限**存活的外来挂载**：主归档树显式 **`edge`** → 主归档树显式 **`fill`** → 自动 `--tree-ink` | 3 px 顶部色带（普通站点保留 `.node.station` 顶部色带，Hub 或阅读器页头采用不遮挡 `::before` 导引页签的顶部内嵌条）。主归档树内的普通卡、原生卡和根卡绝不显示来源顶边。 |
| **右侧强调边（`--zt-edge`）** | 仅卡片自身 **`edge`** | 全高 **3 px 右侧内嵌条**（作为 `aria-hidden`、`pointer-events:none` 的内部子元素绘制在 `.node`、`.tcard`、`.card-head` 及具体 `.mbn-node` 内侧），上下略留圆角边距，与 `.node.focus` 外框光晕及右下 `::after` `"pointer"` 胶囊（`bottom:-9px; right:10px`）、`.node.folded` 右下外侧叠卡阴影、`.tcard .put-back`（`top:-9px; right:-9px`，更高层级）、左侧 `.role-path`/`.model-part`/`.slip.in/.out` 标记以及顶部来源/Hub 边完全互不遮挡。 |
| **卡片图标（`svg`）** | 仅卡片自身 **`svg`** | 固定尺寸单色图标（`near`/`focus`/桌面/阅读器为 `14px`，`slip` 为 `10px`），放在标题旁预留的弹性槽位中，标题超长自动省略。无障碍属性与 `title` 始终标出样式名称（纯色样式也同样可读）。 |
| **主归档 / 坐标印记** | 主归档树显式（`fill`、`edge`、`svg`）或自动 `--tree-h` | 印记自身呈现所属树的配色和可选树图标。即使卡面被卡片样式覆盖，读者仍能从印记一眼认出所属树；其他坐标的印记则按各自宿主树显示。 |
| **失效挂载（missing）** | 始终覆盖所有装饰样式 | 保留 `--broken` 虚线外框、划线标题、`missing` 徽标、批注与焦点态（`src/gui/app.css:3172`）。 |

**同步修复站点类型章（`typeStamp`）：** 在 `src/connection.rs:3945`、`src/gui/connections.js:316` 与 `src/gui/app.js:3880` 中为存活站点补齐 `facet`、`emphasis`、`level`、`form` 字段，使关联树站点与普通地图节点渲染一致的模型部件与 Hub 标记。

---

### 7. 与 `term`（术语卡）、`side`（旁支卡）及 `card_type` 的正交性保障

| 类别 | 正交性与不干扰保证 |
|---|---|
| **术语卡（`card_type = 'term'`）** | 术语角色（`src/term.rs:179` 的 Term list / Term head / Term part）、`.type-stamp.term` 棕色类型章、术语点状下划线（`src/gui/app.css:825`）、失效术语虚线、`get_terms` 以及 `zt-check` R6 规则均不读取样式表。给术语卡设样式只增加可选底色、右边与图标，绝不改变其类型章与术语语义。 |
| **旁支卡（`edge = 'side'`）** | 卢曼坐标编号、`|a` 槽位排序、大纲缩进（`src/gui/layout.js:32`）以及地图虚线旁支连线 `.e-side`（`src/gui/app.css:468`）只读取 `coordinates.edge`。将同一个带样式的术语卡同时以 `direct` 与 `side` 两个坐标展示时，两者共享同一个 `card_id` 样式，同时各自保留正确的 `direct` 与 `side` 几何关系。 |
| **模型、Hub、事件、发现、引文卡** | 类型章（`.type-stamp`）、Hub 导引页签（`.guide-tab` / `::before`）、模型分隔页签（`.model-tabs`）与 `zt-check` 检查层（`I/E/F/L`）完全独立。在模型板（Model Board）中，仅代表具体卡片的 `.mbn-node`（按 `b.head` 绑定）展示卡片样式；章节容器、计算分组与关系弧线不加卡片样式。 |

---

### 8. 安全小型 SVG 子集与校验规则

放弃“易引发 XSS 的任意 XML `innerHTML`”，也放弃“只支持 `M/L/H/V/C/Q/Z` 的自定义 JSON 指令数组 AST”，`card_styles.svg` 直接保存**经 Rust 严格白名单校验后的规范化 SVG 文本**（无需额外引入 XML crate 依赖）：

1. **大小限制：** 输入 UTF-8 上限 `16 KiB`，规范化存储上限 `4 KiB`。
2. **严格白名单语法（默认拒绝）：**
   - 拒绝 `<!DOCTYPE`、`<!ENTITY`、`<?`、`<script>`、`<style>`、`<foreignObject>`、`<use>`、`<image>`、`<text>`、`<animate*>`、`id`、`class`、`style=`、`on*`、`href`/`xlink:href`、`url(...)` 或任何非标准命名空间。
   - 根节点必须为 `<svg>`（允许标准 `xmlns="http://www.w3.org/2000/svg"` 与有限正宽高 `viewBox`，支持有限负起点；入库规范化时剥离静态宽高属性）。
   - 子节点限定为 `1..=16` 个基础几何图元：`path`、`circle`、`rect`、`line`、`polyline`、`polygon`。
   - 属性限定为有限数值范围的几何属性（`cx, cy, r, x, y, width, height, rx, ry, x1, y1, x2, y2, stroke-width, opacity`）、`fill-rule`、`stroke-linecap`、`stroke-linejoin`、`points`（至少 2 组有限坐标对），以及通过完整路径文法解析器校验的 `d`（支持 `M/L/H/V/C/S/Q/T/A/Z` 及小写相对指令，校验有限数字、参数个数、圆弧 `0/1` 标志位及总指令数 `<= 256`）。
   - 单色归一化：`fill` 与 `stroke` 规范化为 `none` 或 `currentColor`（导入常见的单色图标时自动映射为 `currentColor`），确保自动跟随系统文字与主题明暗对比。
3. **安全渲染边界：** Rust 根据校验结果重新序列化规范 `<svg viewBox="...">...</svg>`；在线 GUI（`app.js`）与离线阅读器（`portable-rules.js`）再次逐节点校验后，严格通过 `document.createElementNS('http://www.w3.org/2000/svg', tag)` 构建 DOM——**严禁任何 `innerHTML`**。若离线 `cards.json` 遭手动篡改，阅读器忽略损坏的装饰并报告诊断信息，保证卡片正文始终可读。

---

### 9. 操作接口、缓存刷新、转储与离线导出

#### 共享核心操作（`src/card_style.rs` + `src/ops.rs`）
六项操作（`list_card_styles` 在只读事务中执行且不占写 `_lock`；其余五项写操作均在 `_lock` 与 `BEGIN IMMEDIATE` 事务中执行，检测 `changed` 且有实质改动才单次递增 `archive_revision`）：
1. `list_card_styles(workspace?: "human" | "agent" | "all")` —— 返回样式定义及引用计数（`card_count`、`tree_count`）。
2. `create_card_style(workspace, name, fill?, edge?, svg?)` —— 返回新建样式与修订号。
3. `update_card_style(style_id, name, fill, edge, svg)` —— 完整替换（传 `null` 清除对应可选属性）；返回更新后样式、`changed` 与修订号。
4. `delete_card_style(style_id)` —— 先统计实际 `affected_cards` 与 `affected_trees`，再删除定义（通过 `ON DELETE CASCADE` 清理绑定），有删除或清理时单次递增修订号。
5. `set_card_style(target, style_id: Option<String>)` —— 将 `target`（地址、Handle、`place:<coord_id>` 或 `card_id`）解析为存活 `card_id`，核验工作区与 `WriteScope`，写入或删除 `card_style_assignments`。
6. `set_tree_style(tree, style_id: Option<String>)` —— 将 `tree`（`public_key`、Handle 或 `tree_id`）解析为 `trees` 记录，核验工作区与 `WriteScope`，写入或删除 `tree_style_assignments`。

#### GUI 路由、MCP 工具与快照缓存
- **GUI HTTP 路由（`src/gui.rs`）：**
  - `GET /api/styles`（或将摘要字典随 `/api/overview` 下发、完整列表按需请求）；
  - `POST /api/styles/create`、`POST /api/styles/update`、`POST /api/styles/delete`、`POST /api/card/style`、`POST /api/tree/style` —— 全部注册进 `writes_on_post` 并经 `answer_write` 立即返回最新快照状态。
- **快照与读取一致性：**
  - 在构建 `Snapshot` 的同一读事务中批量查出样式定义、卡片绑定与树绑定（避免逐卡查询）。
  - 在 `/api/overview`、`/api/tree`、`/api/card`、`/api/connection`（`get_tree`）与 MCP 读接口（`src/read.rs`）中按样式字典去重下发，同卡重复挂载不重复传输 SVG 字符串。
  - **前端签名失效（`src/gui/app.js`）：** 在普通地图 `content()`、站点 `stationContent()` 与桌面 `content()` 的 `dataset.sig` 中纳入**有效外观签名**（有效卡片 `fill`/`edge`/`svg` 摘要 + 有效主归档树外观/色相 + `home_tree_id`），节点复用或清除样式时清空旧 CSS 变量与图标子节点。
- **MCP（`src/mcp.rs`）：** 暴露上述 6 个工具，绑定 `Access::AgentOnly` 与显式 `WriteScope` 校验。
- **终端会话（`src/session.rs`）：** 在卡片详情头行轻量化显示 `[style: <name>]`。

#### 转储（`zt dp`）与离线导出（`zt export`）
- **`zt dp`（`src/coord.rs:2858`、`src/dump.rs:598`）：** 将 `coordinates.json` 独立版本从 `2` 升到 `3`，加入必需字段 `appearance`：`{ "styles": [...], "card_styles": [...], "tree_styles": [...] }`（按稳定 ID 排序，包含未被引用的 `card_styles`）。旧版 v2 转储解码视为空样式库；v3 缺少 `appearance` 视为损坏。
- **`zt export`（`src/export.rs`）：** 保持 `index.html` + `cards.json` 双文件结构与现有 v2/v4 格式兼容。在 v4 导出中新增可选 `appearance` 对象，仅打包被引用到的条目：
  - `styles`：`{ "<style_id>": { name, fill, edge, svg } }`
  - `card_styles`：`{ "<exported_card_address>": "<style_id>" }`
  - `tree_styles`：`{ "<tree_public_key>": "<style_id>" }`
  - `tree_hues`：`{ "<tree_public_key>": <hue_u16> }`
  - 在 `export::card_value` 与 `export::collect_coordinates` 中为存活卡片/坐标补充 `home_tree_key` 与 `home_role`。`portable-rules.js` 保持只读（真正拒绝一切样式写请求）并对 `appearance` 做防御性校验。

---

### 10. 补记（zt 0.74.0）：树样式的图标是印章

所有者审阅了六种印章设计。带 `svg` 的树样式现在绘成**印章**：卡片顶行最前面的一个独立小方框，用卡片所属树的颜色，与旁边的坐标戳反向倾斜。`edge` 颜色画边框与图标；样式同时有 `fill` 时，`fill` 颜色填满方框；只有一种颜色时画成空心印章。所选的三种设计（A 空心、C 釉砖、E 青金石底金色）因此是同一条规则配不同颜色，没有新增数据库字段。坐标戳内不再画图标。卡面上的文字墨色在两种颜色中取与纸色对比更高的一种，按明暗主题分别选取（`light-dark()`），因此金色边色不会在米色纸上写出金色坐标。

zt 0.74.1 起，带 `svg` 的**卡片**样式也画同一种印章，只画在这一张卡片上、坐标之前，卡面保持原色。首次使用：八部并非全书讲埃及的历史书中有 353 张讲埃及的卡片，绑定了埃及诸书作为树样式所用的同一样式。不带 `svg` 的卡片样式仍为卡面着色并画右侧边条。

---

## 第三部分：Astra 讨论与过度设计反驳记录

1. **反驳过度设计 #1（`badge_json` 路径指令数组 AST）：** 否决了 Astra 第一轮提出的 `[["M",12,2]]` 专有 JSON 指令数组（既无法直接阅读/手写，又丢弃了 `<circle>`、`<rect>`、`<line>`、`<polygon>`、`<polyline>` 与 `A/S/T`），改为零依赖 Rust 严格白名单校验的标准规范化 SVG 文本子集 + 前端 `createElementNS` 渲染。
2. **反驳过度设计 #2（普通样式编辑强制 CAS 摘要校验）：** 否决了 Astra 第一轮要求每次改绑定/改定义都传 `expected_previous_style_id`、`expected_digest`、`expected_archive_revision` 的繁琐仪式，改用与 `set_literature_type_scoped` 一致的幂等即时事务（仅在 GUI 删除仍在使用的样式时弹出用量确认框）。
3. **反驳过度设计 #3（运行时 WCAG 亮度合成算色器）：** 否决了在 JS 中动态反算背景对比度并篡改用户配色或自动加描边的做法，直接复用 ZT 既有的 `color-mix(in oklab, ...)` 混色强度并在样式编辑器中提供明暗双主题实时预览。
4. **反驳过度设计 #4（离线导出样式 ID 重映射）：** 去掉了 `cards.json` 中毫无必要的 `st1`/`st2` 重映射，直接以 `style_id` 为键打包被引用样式（站点的 `s1` 包内编号保持不变）。
5. **修正逻辑冲突（`0.70.1` 树底色规则）：** 指出 Astra 第一轮“树外观默认染遍整棵主归档树内全部普通卡”的方案与 `docs/connection-trees-free-proposal.md` §7（`0.70.1`）直接冲突，会把 6,766 张卡的大型文献树染成一片单色墙。最终明确树样式仅代表来源/根卡/抽屉/印记/外来挂载外观，普通卡在主归档树内保持素色纸面。
6. **改进边缘色位置：** 把 Astra 第一轮仅在右侧垂直居中的小短条改进为全高 3 px 右侧内嵌强调边，覆盖地图三档、桌面、阅读器页头与具体模型块卡片。

---

## 第四部分：实现阶段的验收测试门禁（待实现后验证）

1. **身份与生命周期：** 一张卡在 `~7` 中挂载两次，分别测试加样式、移动、改主归档（`~7#4` → `~8`）、文献树改名、删卡以及旧地址/`row_id` 复用；验证 `--keep-root`、整树删除与 `zt del --all`（绑定清空而样式库保留）。
2. **迁移与围栏：** 测试第 3 代全新建库、第 2 代 → 第 3 代升级（含 `VACUUM INTO` 校验备份与 `cards_previous` 重建夹具）、epoch-2 旧写入器拒绝、未知代数 `4` 拒绝，以及第 3 代库缺样式表时的损坏报错。
3. **树锁、工作区与写入范围：** 验证锁定树/被固定卡片改样式不改变锁指纹或触发漂移；验证智能体 MCP 不能改人类卡片/树，文献范围拒绝库与树级写操作及 Hub 卡，`--allow`/`--beneath` 按解析后的 `card_id` 校验。
4. **正交性（`term`、`side`、`card_type`）：** 将同一个带自定义样式的术语头卡同时以 `direct` 与 `side` 两个坐标渲染，验证样式前后 `zt-check`、术语报告、链接/反向链接集合、`.type-stamp.term`、`.e-side` 连线及缩进几何完全一致。
5. **视觉共存与实时刷新：** 浏览器检验地图（`near`/`focus`/`slip`/折叠/原生/外来挂载/失效/门户）、桌面（`.put-back` 按钮可点区域）、阅读器（仅页头着色）与模型板；验证仅修改共享样式的 `svg` 或 `name` 时所有视图同步刷新，过期响应不回滚新样式。
6. **SVG 安全与离线一致性：** Rust 与 JS 双端单测拦截 `<script>`、`on*`、`url()`、`<!ENTITY`、`NaN`/`Infinity`、超长路径；验证篡改的 `cards.json` 降级为普通纸面且不产生可执行节点或外网请求，并比对 `Smith2024` 典型样例的在线与离线渲染。
7. **转储与规模：** 在临时库验证 `coordinates.json` v3 往返重建（含未使用样式、空库与 v2 兼容）；验证大量重复挂载的关联树下样式 SQL 查询次数有界且 SVG 载荷不随节点数倍增。
