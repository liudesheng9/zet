# ZET 架构改进与缺陷修复详尽设计方案（综合版）

Owner: Xingtong Chen  
基线：`E:\zet`（`0.71.0`，提交 `cbd3c82e` 工作区）  
术语标准：`CONTEXT.md`（领域术语） · `codebase-design`（**模块 module、接口 interface、实现 implementation、深度 depth、接缝 seam、适配器 adapter、杠杆 leverage、局部性 locality、删除测试 deletion test**）

---

## 执行摘要

综合八项只读代码调查（`gpt-6.2-sol`，`high` effort）、四位子系统工程设计智能体（`gpt-6.2-astra`，`high` effort）及三轮 `gpt-6.2-astra` 跨模块一致性与中英对等审计，ZET 当前绝大多数高优先级缺陷与维护瓶颈源于两大架构根因：

1. **事务接缝分裂与事务外判定**：写入与结构变更常在 SQLite 写事务之外，或尚未知晓最终 Card 元数据与隐式链接改写范围时就执行规划、`Write scope`、`Lock` 或存在性检查；同时 `src/main.rs` 暴露了约 20 个与 `ops.rs` 并用的 crate 根存储辅助函数。
2. **Card 身份（`card_id`）、主归档坐标（Filing Coordinate）、Home（主归档坐标所在的树）与引用拼写混用**：Schema v2 已将 `card_identity`（`card_id`、`owner_workspace`、`filing_coord_id`）、`coordinates` 与引用地址（`Location`、`Citation key`、永久句柄 `Handle` `~n#k`）分离，但 Lock、Model、Hub、Entry、GUI 与 `zt-digest` 中仍有大量实现通过前缀或字面字符串反推归属与成员关系。

本详尽设计为七项深化改进提案（`P01`–`P07`）给出精确的**类型定义、SQL 语句与触发器、状态机、算法步骤与边界条件**，并彻底剔除已证伪的过度设计与过度防御。

```mermaid
flowchart LR
    subgraph Before["当前架构摩擦"]
        CLI["CLI / Session / GUI / MCP"] -->|绕过或事务外预规划| ROOT["main.rs crate::* 内核"]
        CLI --> OPS["ops.rs / tree_ops.rs"]
        OPS -->|反向依赖| MCP["mcp.rs 辅助函数"]
        OPS --> ROOT
        READ["read / model / hub / entry"] -->|前缀与字面字符串连接| DB[("SQLite + Schema v2")]
        DIG["zt-digest (ledger / compiler)"] -->|临时正则与 free_side| MCP
        DIG -->|解析文本输出| CHK0["zt-check CLI/进程内"]
    end
```

```mermaid
flowchart LR
    subgraph After["深化后架构"]
        AD["适配器: CLI · Session · GUI · MCP"] -->|共享不变量接缝| OPS2["ops.rs + tree_ops.rs (*_tx → Applied)"]
        OPS2 --> ARCH["archive 模块 (SQLite · edit_lock · 映射/删除 · 启动迁移)"]
        READ2["read::resolve + 作用域事实读取"] --> ARCH
        DIG2["zt-digest"] -->|经 MCP 委派相对放置| AD
        DIG2 -->|进程内 Run 与扫描器| CHK["zt-check::text / check::Run / core"]
    end
```

---

## 第一部分 · 详尽子系统设计与更新算法

### P01 · 统一事务内写入、结构变更接缝与 `archive` 内核

#### 1.1 `src/archive.rs` 与 `src/ops.rs` 精确抽离边界
- **从 `src/main.rs` 迁入 `src/archive.rs`**：
  - 路径与日志：`db_path`、`log_path`、`edit_lock_path`、`edit_guard_path`、`log_event`。
  - Schema 与启动迁移（`1478–2352`）：`initialize_database` 至 `ensure_markdown_cards`、`cards_table`、`math_form_values`、`CardIdentityRow`、`card_identity_rows`、`card_title_meta`、`CARD_FORMAT`。
  - 连接、卡片与地址内核（`2727–3255`、`3324–3405`）：`Counts` 至 `bump_next_topic_id`（`open_db`、`Card`、`LinkLifecycle`、地址语法与算术、加载器、`CARD_TEXT_READS` 测试计数、Topic 分配器、`insert_literature_card_tx`），并在 `src/archive.rs` **新增** `open_existing_db`。
  - 编辑锁子系统（`3408–3799`）：`EDIT_LOCK_MARKER` 至 `acquire_edit_lock`（`EditConflict`、`EditLockError`、`EditBusy`、`EditLock`、`StaleLock`）。
  - 共享写入内核（`3942–3981`、`4034–4339`、`4401–4878`、`4890–5037`、`5088–5270`）：`update_literature_text`、`citation_rename_mapping` 至 `replace_link_locations`、`DeleteResult` 至 `keep_root_verification_lines`、`apply_delete_plan` 至 `apply_delete_all_plan`（排除标准输出辅助函数 `print_move_verification`）、`side_compaction_mapping` 至 `filing_link_mapping`、`MovePlan` 至 `count_rewritten_links`。
- **留在 `src/main.rs`**：`Config`、`require_service_up`、守护/心跳生命周期、`cmd_*`、`dump_view`、参数解析、外部编辑器调用、`shell_*`、控制台输出函数（`print_*`、`read_confirmation`）及 CLI 测试。
- **切断对 `mcp.rs` 的反向依赖**：将 `write_card_as`、`insert_request`、`successor_kind`、`successor_part_type`、`canonical_write_args` 及共享标量/枚举解析函数（`optional_bool`、`string_arg`、`literature_type_arg`、`optional_string`、`title_arg`、`optional_workspace`、`requested_workspace`、`optional_card_type`、`optional_term`、`term_for_type`、`optional_form`、`optional_facet`、`optional_emphasis`）从 `src/mcp.rs` 迁入 `src/ops.rs`。将 `edit_patience: Duration` 显式传入 `batch::apply_as`，消除对 `mcp::edit_patience()` 的依赖（`src/batch.rs:794`）。
- **锁与事务顺序不变量**：
  1. 外层写入方依次执行：`edit_lock` → 打开连接 → `BEGIN IMMEDIATE`。
  2. 全库清空删除（`src/main.rs:4341`）保留 `edit_lock → session_registration_lock → 清理/检查活动 Session → 确认 → 写事务/提交 → 释放 registration → 释放 edit_lock` 的既有顺序。
  3. 交互式启动 `$EDITOR` 的路径（`Session` 与 CLI `shell_edit`，`src/main.rs:3885`）在打开外部编辑器**之前**释放预检守卫，用户编辑结束后再重新获取 `edit_lock` 并在保存事务内复核 `Visit`/Card 身份与 `base`（绝不在用户交互编辑期间长期占用 SQLite 写锁槽位）。
  4. 所有 `*_tx` / `*_into` 接收 `&Connection`（解引用兼容 `&Transaction` 与 `&Savepoint`），**绝不**自取文件锁、起停事务或公布连接级授权；已持有编辑锁与事务的调用方直接进入 `*_tx`，避免重复取锁自等。
  5. 抽离 `src/archive.rs` 时更新启动顺序测试（`src/tree_lock.rs:5529`，保持 `:5583` 的 CLI 分发断言继续检查 `src/main.rs`）与打开器检查测试（`src/tree_lock.rs:6548`，更新 `:6530` 针对 `src/archive.rs` 的豁免）。

#### 1.2 收敛 `*_tx` → `Applied` → 回滚/提交与确定性 `plan_hash`
```rust
pub(crate) type CardId = String;

pub(crate) struct Write<'a> {
    pub root: &'a Path,
    pub access: Access,
    pub tool: &'static str,
    pub scope: &'a WriteScope,
    pub made_here: &'a BTreeSet<CardId>,
}

pub(crate) struct Applied {
    pub address: String,
    pub mapping: BTreeMap<String, String>, // 仅主归档坐标投影
    pub deleted: BTreeSet<String>,
    pub created: Option<String>,
    pub rewritten: usize,
    pub breaks: Vec<(String, String)>,
    pub lines: Vec<String>,
    pub accepted: gate::Accepted,
    pub confirmation: Option<String>,
    pub surviving_parent: Option<String>,
    pub delete_state_hash: Option<String>,
    pub changed: bool,
    pub changed_live_sources: Vec<(CardId, String)>, // 供重同步与指纹检查的存活受改源卡片
    pub retired_ids: Vec<CardId>,                    // 在 DELETE FROM cards 前记录的退役身份
}
```
- **接口收敛**：在 `ops` 中设立单一私有事务持有者，统一驱动 `ops::{delete_reviewed, move_card, insert_card_with_term, tree_tool}` 调用 `tree_ops::{delete_tx, move_tx, insert_tx, apply_tx}`。独立 `move_card` 接受 `to` 或 `before`，Batch `move_card` 接受 `after`、`side_of` 或 `before`，两端解析出 `place::Target` 后交由同一个 `move_tx` 执行。
- **删除前置证据与返回格式**：在 `delete_tx` 删行前捕获 `DeletePlan` 的确认词（树根为其规范根地址，子树为 `"delete"`）、校验说明行、退役 ID 及 `coord::delete_state`（覆盖保留树根的宿主情形）；从**原父节点**计算 `surviving_parent` 并在压实完成后检测其是否仍存在。`delete_reviewed` 继续返回 `{ deleted: deleted.len(), moved, address: surviving_parent }`，`tree_tool` 返回 `{ address, moved, deleted, link_macros_rewritten }`。
- **限定作用域的确认规则**：
  - 针对收敛后的地址工具（`delete_reviewed`、`move_card`、`insert_card_with_term`、`tree_tool`），对 `{ v: 1, archive, revision, tool, request(CRLF→LF, 不含传输与哈希字段), word, address, parent, moved, deleted, created_at, rewritten, breaks, delete_state }` 的规范排序 JSON 计算小写 SHA-256 作为 `plan_hash`。
  - **关键不变量**：`plan_hash` 绝不包含界面文案行（`lines`）或回滚预览期间临时分配的 UUID（如 `coord::new_uuid()` 暂挂父节点或新 `card_id`），保证两次预览哈希完全一致。
  - 确认词必须匹配；兼容既有纯词确认测试（`tests/self_sufficient_models.rs:443`、`tests/tree_tools.rs:49`、`tests/connection_locks.rs:289`），若另传 `plan_hash`（经 MCP/GUI/`Outcome` 透传）则必须一致，否则报陈旧计划错误。保留 `connection::run` 与结构化 `batch` 更强的必选证据/哈希契约。

#### 1.3 最终状态元数据、无条件 `Empirical + MathForm`、`Artifact` 与 `WriteScope`
- **统一 `CreateMeta`**：
  ```rust
  #[derive(Clone, Debug, Default)]
  pub(crate) struct CreateMeta {
      pub card_type: CardType,
      pub part: Option<model::Part>,
      pub level: Option<model::Level>,
      pub hub_level: Option<hub::HubLevel>,
      pub form: Option<math::MathForm>,
      pub term: Option<String>,
  }
  ```
  将 `&CreateMeta` 同时传入 `insert_card_tx_with_term` 与 `place::apply_insert_plan_into`（`create_side_before_tx_with_term`，`src/ops.rs:234`、`src/place.rs:246`），构造 `Candidate::create(&meta)` 并在单一 `INSERT` 写入全部元数据字段（`Side-before` 需在放置 Link 重映射之后、入库之前经过闸门）。GUI `App::create` 改用同一原子接口，移除第二次 `ops::edit` 事务与创建后 MCP 设值调用（`src/mcp.rs:847`）。
- **`update_literature_metadata`（`src/main.rs:4065`）**：在加载旧卡/检查 `base`/计算作用域之前先开启 `BEGIN IMMEDIATE`；在暂存改名/拓扑前快照旧卡、旧正文与旧侧闸门事实；涉及标题修改时以 `before = old_card` 与 `proposed = 新地址上的改写后正文` 执行闸门，并同事务提交 BibTeX、正文、`card_title` 与 `is_restatement`。
- **无条件 `Empirical + MathForm` 合法性规则**：按旧卡解析最终创建/编辑字段（含离开 Model 头时的自动清空）后，在政策降级与无变更快路径之前，无条件拒绝 `level == Some(Level::Empirical) && form.is_some()`，并用单条 `UPDATE` 提交（旧有混用卡片可在单次编辑内清掉其一，同时保留 `Formal + MathForm`）。
- **Markdown 图片目的地址 `Artifact` 校验**：用基于 `pulldown_cmark` 图片事件（`Event::Start(Tag::Image { dest_url, .. })`）的迭代器替换 `src/artifact.rs:132` 裸 `artifact:` 子串扫描（忽略行内代码、围栏代码与普通链接）。凡 `artifact:<suffix>` 均须满足 64 位小写十六进制并通过 `artifact::path(root, digest).is_some()`。在所有作者正文写入路径（MCP、Batch、GUI、Session、Reply 及 `connection.rs` 原生/树根建卡）强制执行，使 `CONTEXT.md:71` 在全入口一致（读取侧 `artifact::read` 仍继续校验 SHA-256 字节）。
- **事务内 `WriteScope` 与绑定 `card_id` 的回执**：
  1. MCP 启动时一次性解析 `allow: Option<BTreeSet<CardId>>` 与 `beneath: BTreeSet<CardId>` 并绑定 `archive_id`；保留 `None`（未设白名单）与 `Some(empty)`（限制模式：不提供任何单卡 `allow` 权限项，而作用域自身的 `made`、`made_here` 及允许的 `beneath` 侧枝新建仍按规则生效），且未命中条目不授予任何未来占位卡片权限。
  2. 服务器端与 `tools/zt-check/src/scope.rs:52` 统一按 `CardType::parse` 去空白并忽略大小写。
  3. 将**全部**锁前 MCP scope 预检（`src/mcp.rs:399, 403, 602, 646`，含关联树写入与身份删除的独立 scope 预检）及线程局部 `RewriteGuard`（`src/scope.rs:38`）迁入实际写入事务内部（`connection::run`、`ops::delete_identity_tx`、`tree_ops`、`batch`）。`relink` 对缺省与 `null` `sources` 一致展开，逐一校验所有存活改写源（普通、Term 与 `chart_links`，含 Topic 与关联树卡片）的 `Access`、`Lock` 与 `WriteScope`。
  4. 在 `applied_ops.result_json` 中存储 `card_id`，并仅为已捕获指纹的活输出卡片记录 `after_fingerprint`（不得用于已删除或仅改写目标的 `delete`/`relink` 结构回执）。`made_here`、`client_ref`（`@@`）、`base_receipt` 与 `owned_paragraph.replaces_receipt` 统一按活 `card_id`（`address_of_card_id`）解析；`@@` 回执另存 `{ref, card_id, address_at_execution}`，重放先验身份一致再恢复历史哈希输入。无充分身份证据的旧版回执仅可原样重放，不得赋予新权限或替换识别。提交成功后再公布连接级授权；`batch::owned_paragraph` 透传调用方 `Access`。

---

### P02 · Card 身份、主归档坐标、Home 与 Lock / Session 不变量

#### 2.1 显式 `FilingChange` 与基于树记录的边界（`F1`–`F3`、`F9`）
```rust
#[derive(Clone, Debug)]
pub(crate) struct FilingChange {
    pub(crate) card_id: String,
    pub(crate) old_filing_coord_id: String,
    pub(crate) new_filing_coord_id: String,
    pub(crate) old_home_tree: TreeRecord,
    pub(crate) new_home_tree: TreeRecord,
}

fn ensure_same_tree_kind_boundary(from: &coord::TreeRecord, to: &coord::TreeRecord) -> Result<()> {
    if from.workspace != to.workspace { bail!("a Filing Coordinate must stay in its owner's Workspace"); }
    if from.tree_id == to.tree_id { return Ok(()); }
    if from.role == coord::TreeRole::Literature { bail!("Literature tree Cards cannot leave `{}`", from.public_key); }
    if to.role == coord::TreeRole::Literature { bail!("Cards filed elsewhere cannot enter Literature tree `{}`", to.public_key); }
    Ok(())
}
```
- **Home 指针 CAS 与跨树移动**：在改变拓扑前读取 `old_home_tree`、从目标形态读取 `new_home_tree`；修改归档指针时执行 `WHERE card_id = :card AND status = 'live' AND filing_coord_id = :old_coord`；即使 `filing_coord_id` 不变，只要 `old_home_tree.tree_id != new_home_tree.tree_id`（如 `(C, F, F, A, B)` 跨树 `move_station` 迁出文献树）也必须校验前后树记录。将 `ensure_same_tree_kind_boundary` 覆盖 `move_station`、`refile_card`、`detach_coordinate` 替换、`DeleteCoordinates::reanchor` 及旧版移动路径。
- **Rust Lock 校验与 SQL 触发器**：在 `tree_lock::Change` 新增 `Filing(&[FilingChange])`，依次校验 `lock_members`、`old_home_tree.root_address()`、Link pin 与放置 pin（`PinnedMove`）、`new_home_tree.root_address()`（`MoveInside`），并拆出 `Change::LinkRewrites(&literal_rewrites)`。重写 `coord_lock_native_move_in` SQL 触发器：匹配 `NEW.location GLOB '~*#*'` 时沿 `card_identity.filing_coord_id → coordinates.tree_id → trees(role='connection')` 解析**真实 Home 树**并检查 `locks`（不再看 Handle 前缀）；同步完善 `coord_lock_filing_change` 与跨树坐标 `UPDATE` 触发器以同时拦截 `lock_pins(target_row)` 与放置 pin 及双侧宿主锁。
- **次坐标位移守卫（`F3`）**：暂存前记录受影响树的活 Filing（`coord_id`、`card_id`、`card_type`、旧地址）。为 `filing_path_changes` 传入**已授权 Filing ID 集合**：次坐标插入或由次坐标发起的移动为空集；`detach` 替换仅含批准的替换 ID；已审查 Filing 移动与 `children: reattach` 删除则包含选中分支**以及**目标链位移与重挂的已归档子卡（`src/connection.rs:1886, 3214`）。沿前后 `TreeShape` 传播 `ancestor_changed`（只要 `(tree_id, parent_coord_id, edge, slot)` 变化即标记，移除 `src/connection.rs:2689` 等路径捷径）：拒绝任何未经授权改变 Home、引用地址或模型/术语结构祖先的位移。保留空闲稀疏槽位可用；同步修订 `docs/multi-coordinate-cards-proposal.md:110` 与 `CONTEXT.md`，并将 `tests/multi_coord_audit_regressions.rs:358`（`m5_mixed_filing_and_secondary_move_and_reorder`）**拆分为**次坐标位移拒绝测试与独立的混合子树移动/兄弟重排测试。
- **`CONTEXT.md` 同步（`F9`）**：更新 `Tree root`、`Topic tree`、`Literature tree`、`Filing Coordinate`、`Home`、`Secondary Coordinate`、`Workspace`、`Zone`、`Lock`、`Pinned target`、`Link`、`Location`、`Handle`、`Regular Card`（`CONTEXT.md:94–222`），使文档与树记录 Home、关联树根 Lock、Handle 引用及 Link pin/Coordinate pin 语义一致。

#### 2.2 Session 身份校验与软换行兼容的 `Reply`（`F4`、`F7`、`F8`）
- **Session `Visit`（`src/session.rs`、`src/session/command.rs`、`src/session/station.rs`）**：到达时解析并绑定 `Visit { pointer, workspace, coord_id, card_id }`；在行模式分发前与 TUI `Enter` 进入 `command::execute` 前（`src/session.rs:152, 1188`）按 `card_id`/`coord_id` 解析当前指针；所有写入操作在释放预编辑器守卫、完成 `$EDITOR` 并重新获取 `edit_lock` 后**在保存事务内再次校验**同一 `Visit`（若已退役、重绑或移位，则显示恢复提示并**取消**待执行指针相关命令）。在 `SessionState::remember` 比较 `workspace`；在 `station::execute` 对 `move-place` 仅接受 `[parent]`（Direct）或 `[parent, "side"]`（Side）并拒绝其他参数（如支持显式 `"direct"` 需同步帮助与测试），且验证 `edit-conn`/`unconnect` 的边归属当前站位宿主与端点；`draw_tui` 全程用 `usize` 与饱和减法防 3 行终端下溢。
- **首段 `Reply` 解析（`src/reply.rs:69–208`）**：
  1. GUI/请求携带打开草稿时记录的目标 `card_id` 与作者指纹（Handle 经 `coord::canonical` 解析后比对）。
  2. 用 `LinkBody::parse` 解析正文，定位**第一个非空物理段落**（至下一个空行或块边界为止，允许 `CONTEXT.md:185` 的 Markdown 软换行，不再在单个 `\n` 处截断）。
  3. 匹配开头引导词（`印证`/`反驳`/`放宽`/`对应`）、可选空白（兼容 `tests/cli_service.rs:5170` 的 `印证 [[…]]` 及首段内引导词与 `[[…]]` 间的 Markdown 软换行）及紧随其后的**普通** `Link`；解析目标 `card_id` 并与目标比对（区分 `link_unkinded` 与 `target_link_missing`）。
  4. 从该链接宏结尾到首段末尾统计 `char::is_alphanumeric`（减去后续 Link 宏与代码区间），要求 `>= 8`（`MIN_SUBSTANCE`）。
  5. `reply::placement` 改用 `tree_id` 限定的 Filing 连接查询并按 `model::address_order` 折算最大已归档地址。

---

### P03 · 批处理状态连贯性、`link_index` 与局部 `place`

- **Batch 保存点与增量源索引（`A4`、`A5`）**：
  1. **拆开三项结构判定**（`src/batch.rs:738, 832, 1410`、`tools/zt-digest/src/calls.rs:707`）：
     - *移位地址跟踪与逐项源重同步*：由参数（`before`、`after`、`side_of`、`move_span` 等）触发，包含 `create_successor { kind: "side", before: ... }`；
     - *树工具分发*：将 `move_card` / `insert_card` / `delete_card` / span / outline / `relink` 路由至 `tree_ops::apply_tx`；
     - *结构确认要求*：保留 `batch.rs:1552` 回归契约，使含 `create_successor(kind=side, before=...)` 的纯创建/编辑批在首次调用即可立即提交并无确认重放。
  2. 为 `link_index::Changes` 添加 `#[derive(Clone, Default)]`。
     - **真实执行批**在单一外层 `BEGIN IMMEDIATE` 内直接复用 `&mut changes`（无需每项克隆 `Changes` 或开 savepoint，外层失败回滚已全量撤销）。
     - **预览（`simulate`）**按原始索引 `i` 遍历：开启 savepoint → 克隆 `changes` 到 `trial` → 在 `trial` 上执行并仅针对**存活的受改源卡片身份**立即重同步（`trial.resync` 用于新建/编辑/`relink` 源卡片，绝不传已删除旧地址）→ **仅在 `RELEASE SAVEPOINT` 成功后**执行 `changes = trial` 并发布带原索引 `i` 的绑定/授权/结果。
  3. **预览期完备延迟外键检查**：因 SQLite `RELEASE SAVEPOINT` 不触发 `DEFERRABLE INITIALLY DEFERRED` 外键（`src/coord.rs:264, 308, 331`），在**所有回滚式结构预览**（含 Batch 之外的独立预览，如 `src/ops.rs:845`）结束前对最终模拟态检查受影响的全部延迟外键（树根、`card_handles`、`card_identity`、`coordinates.parent_coord_id` 及移动/删卡端点所涉未改动 `coordinate_edges` 的双端点）。
  4. **`Side-before` 与版本号递增**：`Side-before` 将 Batch 的 `&mut Changes` 传入 `place::apply_insert_plan_into`（移除内层 `finish()`）。`lean` 预览仍执行最终指纹冲突检测（`src/batch.rs:1308`，扣除本批后续 `Side-before` 已知改写导致的指纹变化）；无索引变更批由事务持有者统一递增一次归档版本号（`src/link_index.rs:370`）。
- **`delete_into`、`relink` 与 `chart_links` 重建（`A6`、`A7`）**：跨 `links ∪ chart_links` 与全部 `coord::spellings` 收集来源；突变前快照 `(card_id, row_id, old_address, old_authored_body)`；改写后以 `Some(&old_authored_body)` 过闸门棘轮，并校验换卡后的 `LinkForm::Term` 目标在压实后最终地址上满足 `term::is_head`；先删除受影响源旧 `chart_links` 行再按最终正文 `chart_targets` 重建，取代 `rekey("chart_links", mapping)`。
- **单/双树 `TreeLocations`（`src/place.rs`）**：用 `tree_locations(db, source_tree, destination_tree)`（按 `location >= k + "/" AND location < k + "0"` 与 `citation_key = k` 查询，并加载所涉 1–2 棵树的 `TreeShape::by_coord` 得出 `filing` 与 `occupied`）替代全库 `addresses()` 扫描。完整 Coordinate 映射交给拓扑同步，仅将**主归档投影**（`filing_link_mapping`）交给 Batch `Follow`、回执与计数（`src/batch.rs:167, 1119`）。临时避让槽位（`src/coord.rs:2047`）基于**受影响父节点占用**而非全库 `MAX(slot) + 1_000_000` 分配。

---

### P04 · 统一读取解析、学术算法与 `zt-check` 事实接缝

- **保留语义变体的 `read::resolve`（`F5`）**：
  ```rust
  pub(crate) enum ReadTarget {
      LiveCard { card: Live, coord_id: Option<String> },
      SecondaryCoord { card: Live, coord_id: String },
      MissingCoord { coord_id: String, card_id: String, host_tree: String, last_address: String, last_title: String },
      Missing { removed_coord_id: Option<String> },
  }
  ```
  严格传播数据库错误（`?`），按 `place:<uuid>` → `cards.location = ?1 OR cards.citation_key = ?1` → 活 `card_handles.handle = ?1`（从 `filing_coord_id` 查 Home）→ 拓扑 `coordinate_at` 顺序解析。`get_cards` 缓存去重拼写，**跨别名对每张已解析的活 Card 行仅加载一次**，并按原始顺序输出每位置条目（含 `requested`、`address`、`card_id`、`tree`、`coord_id?`、`missing_coordinates`）。在 `tools/zt-check/src/mcp.rs:538` 统一 `cards_with_identity` 与 `cards_optional` 解码器并校验 `archive_id` 与 `card_id`。
- **Handle 感知的 `read::links`（`F6`）**：通过 `WITH firsts AS (SELECT source, target, MIN(ord) AS ord FROM links GROUP BY source, target)` 联结 `cards t` 及 `LEFT JOIN card_handles h ... LEFT JOIN card_identity i ... ON i.status = 'live'`，在 Workspace 过滤**之前**算出 `tw = COALESCE(t.workspace, i.owner_workspace)`；按源分组单次解析正文获取 Term 标签（`read::broken` 与 `dependencies::evidence` 同理）。
- **无进程 `zt-check` → `zet` 事实接缝（`M2`、`M10`）**：
  - 将共享的正文信封切分 `split_card_text(text, TitleMode) -> Result<CardEnvelope, EnvelopeError>` 移入无进程 `zt_check::text`。
  - 公开 `zt_check::formal::split_table_cells(line)`，修正 `trim_matches('|')` 为左右**各剥除至多一个** `|`，确保 `||B|C|` 保留首空列。
  - 共享 `zt_check::text::link_occurrences`（代码中排除普通与 Term 两种形式，公式中**仅排除 Term use** 而保留普通 Link，符合 `tools/zt-check/src/text.rs:1830`）、安全二进制范围书籍查询（`b + "/1|"..b + "/1}"`，避开 `LIKE` 的 `_` 通配符）及有序符号表选择（`<head>|a|a` → 一跳 `沿用` → 模型头按**作者正文顺序**直接声明的 `引入`）。
- **学术算法更新（`M1`、`M3`–`M9`）**：
  - **`filed_head`（`M1`）**：沿 `FilingNode` 紧邻归档父链回溯并防环，遇到**非 Model 卡片屏障或嵌套模型头立即终止**，并支持 `gate::gather` 对预入库新建/编辑/压实节点的叠加视图（砍掉原生 Handle 的特殊祖先回溯）。
  - **Imports 与 `take_run`（`M3`、`M4`）**：解析 `**引入**` 时**先剥离节标签再剥离列表项符号**，并保留非空畸形行以报 `import_target`；`单卡`/`整块` 严守 `filed_head == L` 并作 `L` 内同主模型 `rests-on` FIFO 闭合；`heads` 由 `parts_by_head` 精确反转（`P ∈ parts_of(H) ⇔ H ∈ heads(P)`）；每组共享段仅存一份 `Runs`，`take_run` 递归收集依赖并用基于每个共享段就绪集的拓扑调度（`O((V+E) log V)`）+ 单次 `dependencies::components` 捕获共享环路；**`Tolerated premise` 严格要求 `Q == L || filed_head(Q) == Some(L)`**（不用 `parts_by_head[L].contains(Q)`，避免把 `L` 从第三模型导入的部件误判为宽容前提！）。
  - **实证与数学（`M5`、`M6`）**：为 `empirical::PartView` 增加 `relaxes` 并在 `empirical::faults` 规格变体检查局部接受；更新 `CONTEXT.md:296` 明确 L2 门限；`math::theory_report` 单次建图、按书籍序 Kahn + 单次 SCC，并在 `study.path` 预标 `M` 已访问且仅当 `visited.insert(premise)` 为真时才加入 `needed`（防止 `M` 出现在自身路径中）。
  - **Register、`entry`、术语与 SQL（`M7`–`M9`、Perf）**：用 `RegisterInputs` 统一校验“Register 的直接 Filing Side 子卡片，类型为 Idea”及双阶段正文批量加载；`View::deduplicate` 改用 `HashMap<(String, Vec<String>), usize>`，键为精确 `term` 与**去重排序后的归一化目标地址列表**（保留原条目标签顺序用于展示）；`entry::gather` 先构造 `Seed` 再 `Entry::Vacant` 插入；`term::structure` 逐次出现校验标签而保留首标签展示；SQL 补齐 `tree_id`、端点 `UNION` 过滤、`location = ?1 OR citation_key = ?1`，及 `entry`/I6/E5 键/双字索引。

---

### P05 · 启动迁移所有权、守护状态机、发布与 MCP 信封

- **单一启动所有权（`S3`）**：`initialize_database(root)` 获取一次外层 `edit_lock` 并持有同一实时 `Connection`（移除**迁移前与迁移后两处完整性检查**（`src/main.rs:1572, 1596`）、`ensure_title_metadata_columns`、启动路径 `link_index::ensure` 与 `coord::ensure_schema` 的内层 `edit_lock` 取锁，同时保留内部 `VACUUM INTO`/迁移事务独立性与只读备份校验连接）。从 `require_service_up` 与 `Snapshot::read` 移除迁移调用，快照只用 `open_existing_db` 打开既有库；显式 `reindex` 保留自身锁。
- **非排队守护选举（`S3`）**：用短生命周期 `lifecycle` 文件锁保护 `Starting(run_id)` / `Ready { run_id, pid, gui: { url | error } }` / `Stopping`，**在迁移、端口绑定与退出等待期间必须释放 `lifecycle`**，并与永久 `lifetime` `try_lock` 分离（抢锁失败子进程立即退出）；显式报告 GUI 绑定降级错误而不阻塞 CLI/MCP；保持 `lifecycle -> sessions` 加锁顺序，确保 `down` 返回后旧子进程绝不就绪。
- **`next_topic_id` 与系统修复（`S1`、`S4`）**：新库引导写入 `'0'`；旧库缺键时仅在确认全库无 Topic 分配历史证据时返回只读 `0` 并在首次建 Topic 时 upsert `'1'`，其余损坏/不可读一律报错。修复 `try_acquire_edit_lock` 非阻塞守卫与单调截止循环、`SetTimer` 失败回退 250 ms 轮询（`src/shutdown.rs:75`）、`autostart` 绝对路径与反斜杠引用及 `zt-boot` 启动日志。
- **排他无覆盖发布（`S2`）**：`dump::run` 在 `dump/.tmp/<TempDir>/` 内完成压缩并用同卷 `hard_link`/`NOREPLACE` 发布；`export::publish` 对不存在目标用 `TempDir` + `NOREPLACE`，对**已存在的空目录**（`tests/portable_export.rs:419`）在目标卷暂存两文件后依次 `persist_noclobber` `cards.json` 与 `index.html`（胜者在第二步失败仅清 `cards.json`，败者不碰任何文件，记录进程崩溃于两步间的边界说明，无需 Win32 TxF）。
- **Scholar、Artifact 与 MCP（`S5`–`S7`）**：Scholar 缓存按 `<root>/scholar-cache/<source-hash>/files/<file-id>/<sha256>` 隔离并用 `NamedTempFile` + **已认证内容摘要校验**（`X-Zet-Bridge-File-Sha256` 或签名摘要）后方可命中/发布；`wait_until_up` 单次探测限时 `min(remaining, 1s)`；`keep_figures` 返回显式部分结果 `{ complete: false, figures, skipped, failed }` 并与 `unpair` 各自报告独立状态；`artifact::store` 自动校验并原子修复损坏文件。`mcp::Server` 实现 `New | AwaitInitialized(ver) | Ready(ver)`，严格校验 **JSON-RPC 2.0 信封**（`jsonrpc`、合法 string/int ID、通知与客户端响应），按协商版本控制批处理（仅 `2025-03-26`）与 `structuredContent`（`>= 2025-06-18`），分别严守独立 `edit_card`（全正文字符串 `base`）与 Batch（`base_fingerprint`/`base_receipt`）。

---

### P06 · GUI 刷新一致性、操作对象、Spread CAS 与 Portable

- **实时状态收敛于 `app.js`（`G1`–`G3`）**：以 `ZtLayout.latestOnly()` 管辖 `refreshLoads`/`lensLoads`/`carrierLoads`/`pointerLoads`；`refresh()` 在局部变量收齐概览、变化树、宿主树、关联树列表与阅读投影并校验版本号一致后（`card.card_id === station.card_id && card.address === station.home_address && card.archive_revision === tree.archive_revision`）才同步写入 `state` 并确认 `fingerprint`/`revision`（可选 `locks` 失败保留独立重试，且不把待定导航拽回旧站位）。建立唯一 `actionSubject()` 返回 `{ kind: 'root' | 'pending' | 'card' | 'coordinate', ... }` 统一驱动按钮、快捷键与命令栏。
- **Spread `{ base, doc }` CAS（`G4`）**：`spread::load` 对损坏行直接报错（使 `follow` 原子回滚）；`POST /api/spreads` 在 **`BEGIN IMMEDIATE` 事务内**执行 `compare_and_save`：先规范化双方输入并**优先判断 `current == doc`**（幂等重试直接返回 200 `Saved(current)`），再判断 `current != base` 返回 409 `{ code: "spread_conflict", error, current }`，贯通 `gui.rs:3669` 与 `app.js:64` 错误适配器并同步更新 `tests/ask_spread.rs:520` 与 `portable-rules.js:462`。`app.js` 维护 `{ base, doc, editGen, ackGen, dirty, inFlight, sent, sentBase }`：始终以**规范化后的 `base`/`doc`** 比较并确认服务端返回的规范化文档，**确认成功前保持 `dirty = true`**；丢包重试先复发 `{ D0, D1 }` 再发 `{ D1, D2 }`；`take` 校验双代号及 `!dirty && !inFlight && !conflict`；`refresh` 隔离冲洗失败以保持普通浏览可用，依赖 `follow()` 的写操作先显式等待冲洗成功。Portable 模式仅在内存按页局部执行 `{ base, doc }` 比对，且 `portable.js:68` **仅在 HTTP 200 成功时写入 `localStorage`**（不写入错误载荷，不引入 `navigator.locks`）。
- **导出减锁、Markdown 重映射与 Portable（`G5`–`G9`）**：在渲染与 Scholar 网络 I/O 前校验 **`link_index::revision == snapshot.revision()`** 捕获 `CoordinateCapture` 并 `rollback()` 释放 SQLite 读事务；同时在 **`Parser::into_offset_iter`（含 `reference_definitions()` 引用式链接定义）** 解析期与锚点渲染期（`src/gui.rs:2669`）重映射 `place:` 目的地址。在导出与精简 MCP 投影中增补 `ordinary_and_term: Vec<String>` 并保留 `outbound` 首出现形式与真实标签（`app.js:3709` 同步重键）；新版便携锚点输出 `data-target` 与 `data-meaning`，点击与空格导航统一读取规范 `href`（`app.js:7803, 7849`），旧版 v2–v4 导出在属性缺失时回退 `linkFacts`。保留 `#/place/`、`#/conn/` 路由、遗失站位渲染与 `card.workspace ?? tree.workspace` / `tree.kind` 分面过滤。纯只读 POST 移出 FIFO 写队列（保留 `GET /api/locks` 既有写锁故障记录）；`tree_raw` 输出 `TreeRecord.role` 与逐条 `Tree connection`；按 UTF-8 边界重写 `chart_tag`；放大与缓存淘汰的已存图表通过 URL 携带 `card_id` + 序号在**单次 HTTP GET 同步重算并校验重算结果的 `chart_id` 与请求 `<id>` 一致后再返回**（不引入 `chart-expired` `postMessage`）；`showFigure` 用单一 `close()` 清理监听；`document::serve` 改用 2 线程 `DocumentPool(sync_channel(16))` 与单射十六进制 `figure_anchor(path)`。

---

### P07 · `zt-digest` 编译器委派、Ledger 证据、同步重定位与前沿调度

- **目录绑定的肯定式模型填充（`D1`）**：工作流经 `-BatchesFile` 路由至 `apply_fill(&mut self, permits: &[FillPermit { model, unit, token, work_dir, plan_sha256 }])`。要求 `plan-status`（0 错）与 `model_deps_batch_excluding`（传入 `work_dir`，要求 `ok: true, waiting: false, state: "claimed", plan_hash == permit.plan_sha256`）1:1 匹配；沿批内 `take`/`of`/`rests`/`imports` 传播不可用性；拒绝空 `$Models` 回退全量模型，并将精确**已准入与已校验续跑模型集合**一并传至 `explain`。
- **相对放置与回执恢复（`D2`）**：修复 Batch 初态字面翻译（`src/batch.rs:118`）支持 Handle/次坐标，并在 `tools/zt-check/src/scope.rs:62` 补齐 `after`/`side_of`；在事务内实现三态 `tree_ops::destination`（`before: X` → `Before`；`after: X` → 空闲取 `To`、已归档取 `Before`、次坐标/遗失拒绝；`side_of: X` → 基于 `occupied` 的 `next_side_successor`）。删除 `compiler.rs` 的 `direct_slot`/`free_side`，在 `build_model` 与 `split_part` 统一委派相对指令，先持久化 `op_key` 与计划身份再发送请求，读取失败即中止，并按 `card_id` 回执恢复。
- **结构化检查器、扫描器、`proof_finish` 与 `D5`（`D4`–`D7`）**：在 `zt_check::check::Run` 公开 `Vec<Diagnostic>` 并增加 `evaluate_required` 严格区分 `Complete`/`Incomplete`/`local`；用 `zt_check::text::link_occurrences` 与共享图表 `data-zt` 重写替换 `ledger.rs` 临时正则与 `kinded_links` 混用（`paragraph_facts` 独立判定段落关系）；`proof_finish` 按地址单次索引已提交审阅拒绝重复项；`term_cards::notation_rows` 复用 `zt_check::formal::split_table_cells`（`D4`）；`D5` 为 Batch 编辑新增 `auto_term_heads: [{at, card_id, term}]` + 期望源 `card_id` 在 ZET 写事务提交前复核术语头禁用修订（`AUTO_LINK_LABEL` / `AUTO_LINK_OFF`），并在 `cards_optional` 回读验证 `archive_id` 与 `card_id`；`D6`/`D7` 校验完整分母，且 `math_check_finish` 完整比对 **`faults` 计数与 `list` 诊断明细**，编译器移动/记账失败严禁降级为提示（`compiler.rs:4363`）。
- **同步重定位与当前前缀基线（`D3`）**：`ledger.sqlite3` 升至 schema v2（同步升级两处 v1 schema 标记与 `verify_schema` 精确表检查，`ledger.rs:861`），新增三表：`relocation_ops(op_id PK, payload_sha256, event_seq)`、`manifest_baselines(manifest_path, original_frozen_sha256, prefix_len, prefix_sha256, PRIMARY KEY (manifest_path, original_frozen_sha256))`、`pending_relocations(manifest_path PK, event_seq, before_sha256, after_sha256, after_bytes)`；保留跨写入方归档提交顺序（项序号/串行化）并将 `ledger.rs:3799` 512 对上限对齐 ZET 2,000 卡上限；同一 `moved` 同步求值，在将重复 `op_id` 视为幂等重放前必须核对已存储的 `payload_sha256`（完全匹配才跳过，载荷冲突即拒绝），以 `stage` 临时表与两条 `UPDATE ... FROM`（SQLite `3.46.0 >= 3.33.0`）原子完成同 Unit 互换；在 `manifest lock -> ledger writer tx` 保护下（涵盖 `relocate`、`frozen_owned`、`card::add_owned`、`card::append_src`（`src-gNN.txt`，`card.rs:1251`）、`card::set_src`（整份源清单读取与替换，`card.rs:1255, 2349`）、`calls.rs` `-Log`/`-SrcLog` 及 `organize/apply.rs`）校验旧 `(prefix_len, prefix_sha256)` 基线、写入 `pending_relocations` 并**先提交 SQLite 再通过 `util::write_atomic` 排空发布**（排空时仅覆写 `before_sha256`、确认已有 `after_sha256`、遇第三哈希报错；任何读取与追加操作前先排空待办，保持冻结后追加的拆分卡片仍在当前清单范围内而无需逆向字符串重构）。
- **有序前沿 `reconcile` 与 `claim_projection`（后续性能优化）**：保留既有 `reconcile` 扫描直至仓库对等测试覆盖 `fault.by` 替代传递（`ledger.rs:7179`）、全局 `cleanup/book@1` 谓词（`:7199`）与就绪事件输出（`:7236`），随后上线保持 `ORDER BY id` 序的双 `BTreeSet` 前沿调度（`child_id > processed_id` 进 `current`，`<= processed_id` 进 `next_round`）与事务内 SQL 聚合 `claim_projection`。

---

## 第二部分 · 缺陷分组与性能候选总表

| 编号 | 级别 | 关键文件 | 详尽修复摘要 |
|---|---|---|---|
| **A1–A9** | P1 / P2 | `ops.rs`, `tree_ops.rs`, `place.rs`, `gate.rs`, `scope.rs`, `batch.rs`, `link_index.rs`, `mcp.rs`, `connection.rs`, `artifact.rs` | 抽离 `archive.rs` 与 `ops` 参数解析（含 `allow: Option<…>`、关联树与身份删除 Scope 移入事务）；`*_tx` → `Applied` + 确定性无 UUID `plan_hash`（限定地址工具）；双插入路径传 `CreateMeta`；无条件拦截 `Empirical + MathForm`；`pulldown_cmark` 图片 `Artifact` 校验；绑定 `card_id` 的 Batch 回执（仅活输出附 `after_fingerprint`）；仅预览用 savepoint 克隆 `Changes` + 全量延迟外键预览检查 + `chart_links` 重建；`TreeLocations` 与父局部避让。 |
| **F1–F9** | P1 / P2 | `coord.rs`, `connection.rs`, `tree_lock.rs`, `coord_lock.rs`, `reply.rs`, `session/*.rs`, `read.rs`, `CONTEXT.md` | 树记录 `FilingChange` + SQL `coord_lock` 触发器；`ensure_same_tree_kind_boundary`；授权集驱动的次坐标位移守卫（更新规范并拆分测试）；分发前与保存事务下 `Visit` 校验（`$EDITOR` 前释放守卫）+ TUI/站位修复；变体精确 `read::resolve` + Handle 感知 `read::links` CTE；首段软换行兼容 `Reply`（引导词+可选空白+Link）+ `tree_id` 放置；`CONTEXT.md` F9 同步。 |
| **M1–M10** | P1 / P2 | `model.rs`, `model/empirical.rs`, `math.rs`, `hub.rs`, `entry.rs`, `term.rs`, `gate.rs`, `zt-check/src/*` | 叠加候选的 `filed_head`（遇非 Model 屏障与嵌套头即停）；`ImportItem`（先去节标记后去列表符）/受界 `expand_imports`/精确反转 `heads`；单份 `Runs` + 就绪集 `take_run` + SCC；`Tolerated premise`（`Q == L || filed_head(Q) == Some(L)`）；L3 局部 `relaxes` + `CONTEXT.md` M5；`study.path` 预标 `M` 防自环；`RegisterInputs` 校验与双阶段加载；归一化 `View::deduplicate` 与 `gather` 种子；逐次术语校验；无进程 `zt-check` 信封、单管道切分、`link_occurrences`、字面范围查表与作者序 `引入` 符号。 |
| **S1–S7** | P1 / P2 | `main.rs`, `archive.rs`, `dump.rs`, `export.rs`, `shutdown.rs`, `autostart.rs`, `zt-boot.rs`, `scholar.rs`, `artifact.rs`, `mcp.rs` | 单外锁单活连接启动迁移（保留迁移前后两次完整性检查，仅移除其内部取锁与其余迁移内锁；无读迁移、`open_existing_db`）；`lifecycle` 锁（跨迁移/绑定/退出等待释放）+ `run_id` 非排队守护选举与降级报告；`next_topic_id` 新库/旧库/损坏规则；`TempDir` + `persist_noclobber`（兼容空导出目录）；单调锁超时、`SetTimer` 回退、绝对路径自启与 `zt-boot` 日志；存档隔离且带摘要校验的原子 Scholar 缓存、限时探测、`keep_figures` 部分结果/`unpair` 独立状态、修复损坏 `artifact`；JSON-RPC 2.0 + MCP 状态机与分离 `base`。 |
| **G1–G9** | P1 / P2 | `gui.rs`, `gui/app.js`, `connections.js`, `spread.rs`, `export.rs`, `portable*.js`, `document.rs`, `doc.js` | `app.js` 局部变量暂存与版本一致后提交 + `latestOnly` + `card_id`/版本站位配对 + 唯一 `actionSubject()`；Spread `{base, doc}` CAS（`BEGIN IMMEDIATE`、`current == doc` 优先、规范化重试 `{D0,D1}`、409 链路、`portable.js` 仅 HTTP 200 写存储、冲洗隔离）；`CoordinateCapture`（校验 snapshot 版本）放锁；AST+引用定义 `place:` 重映射 + `ordinary_and_term` + 首出现 `outbound` + `data-target`/`data-meaning`（`href` 导航）+ 降级 + `ws`/`tree.kind` 检索；只读 POST 分流、UTF-8 `chart_tag`、单 GET 图表重算+`chart_id` 校验、`showFigure::close()`、`DocumentPool`、单射 `figure_anchor`。 |
| **D1–D7+** | P1 / P2 | `model-steps.ps1`, `ledger.rs`, `model/compiler.rs`, `math.rs`, `term_cards.rs`, `term_link/apply.rs`, `tree_ops.rs`, `zt-check/src/check.rs` | 目录绑定 `FillPermit` + 肯定哈希匹配 + 已准入/续跑 `explain`；修复 Batch 初态、`scope.rs`、`tree_ops::destination`、三类结构判定分离与委派放置 + 回执恢复；`check::Run` 结构化诊断 + `evaluate_required`；替换临时正则并共享 `link.rs` 图表重写；`proof_finish` 防重；`D4` 表格切分；`D5` `auto_term_heads` + 源 `card_id` + `cards_optional` 存档校验；`D3` schema v2 三表（含 `manifest_baselines` 复合主键与 `op_id` 载荷校验）+ TEMP 互换 + `manifest lock`（含 `card::append_src`、`card::set_src`）+ 先提交后原子排水 + 致命移动记账；`D6`/`D7` 完备性（完整分母 + `faults` + `list`）。 |
| **性能** | 预期收益 | `place.rs`, `coord.rs`, `connection.rs`, `link_index.rs`, `dependencies.rs`, `entry.rs`, `hub.rs`, `term.rs`, `model.rs`, `math.rs`, `zt-check`, `ledger.rs` | `TreeLocations` + 父局部避让；`tree_id`/端点索引与 `location = ?1 OR citation_key = ?1`；单次源解析与跨别名单次行加载；`entry`/I6/E5 键与双字索引；有序前沿 `reconcile`（`child_id > processed_id` vs `<=`）与事务内 `claim_projection`（后续跟进）。 |

---

## 第三部分 · 已驳回的过度设计 / 过度防御与保留的深模块（删除测试）

### 明确驳回的方案
1. **驳回 `TransactionLocalPlan` 中间表示（第 1 轮 P2）**：SQLite 事务回滚围绕 `*_tx` → `Applied` 即可在单一执行路径完成预览与提交。
2. **驳回锁前重复预检、真实 Batch 克隆 `Changes` 及无边界削弱确认哈希**：仅在启动外部编辑器的路径保留预检并在打开前释放守卫；`trial = changes.clone()` + savepoint **仅限预览（`simulate`）**；可选 `plan_hash` 仅限收敛后的地址工具（保持 `connection::run` 与结构化 `batch` 强哈希），且哈希结构化效果而非展示文案行。
3. **驳回启动路径嵌套完整性/索引 `edit_lock` 与读路径 `open_db` 建库**：启动外锁持有者直接调用无内锁迁移；快照使用 `open_existing_db`。
4. **驳回 Windows TxF 与拒绝已存在空目录导出**：通过 `cards.json` → `index.html` 依次 `persist_noclobber` 在保留既有 Windows 空目录语义的前提下消除互踩。
5. **驳回第 7 个有状态 JS 模块、`portable.js` `navigator.locks`、`chart-expired` `postMessage` 及 `RecordLockFaults` 写队列任务**：状态留在 `app.js`；Portable Spread 仅页局部比对且仅 HTTP 200 持久化；已存图表单次 GET 同步重算并校验 `chart_id`；`GET /api/locks` 保持既有锁记录。
6. **驳回 `Reply` 单物理行截断与原生 Handle 模型祖先回溯**：`Reply` 允许首段内 Markdown 软换行；原生 Handle 先解析归档再走 `find_head`。
7. **驳回 `frozen_owned` 逆向历史字符串重构与按行数机械拆分**：以 `manifest_baselines` + `relocation_ops` + `pending_relocations` 替代逆向重构；仅抽离 `archive.rs` 解开循环依赖，并将 `ledger.rs` 越界解析委派回现有共享原语。

### 保留的深模块（通过删除测试）
保留 `TreeShape`、`place`、`connection::run`、SQL 保护触发器与 Rust 提示、`Snapshot`、`LinkLifecycle::reverse_sections`、`zt_check::core::Check`、`ledger` 认领与回执、`Target::{Gui, Portable}`、`ZtLayout`、`artifact`、`features` 与平台适配器（`autostart`、`shutdown`、`zt-boot`）。

---

## 第四部分 · 六阶段实施顺序

1. **阶段 1 · `archive` 抽离、写入接缝与 Batch（`P01`、`P03`）**：抽离 `src/archive.rs`（更新 `tree_lock.rs:5529` 启动检查并保留 `:5583` CLI 断言，更新 `:6530`/`6548` 打开器豁免，并新增 `open_existing_db`）与 `ops` 参数解析；将关联树与身份删除 scope 检查移入事务；拆开 Batch 与 `calls.rs` 结构判定（移位跟踪 vs 树分发 vs 确认，保留 `batch.rs:1552`）；收敛 `ops`/`tree_ops`（`*_tx` → `Applied` + 无 UUID `plan_hash`）；双插入路径与 GUI 传入 `CreateMeta`；落地图片 `Artifact` 校验与绑定 `card_id` 的 Batch 回执（仅活输出附 `after_fingerprint`）；仅预览用 savepoint `Changes` + 全量延迟外键预览检查（含 Batch 外独立结构预览）+ `delete_into`/`relink`/`rekey` + `TreeLocations` 与父局部避让。
2. **阶段 2 · 归档身份、Session、`Reply` 与元数据规则（`P02`、`M5` 局部）**：`FilingChange` + 树记录 `ensure_same_tree_kind_boundary` + `coord_lock` SQL 触发器；授权集驱动的次坐标位移守卫（修订 `multi-coordinate-cards-proposal.md` 并拆分 `m5_mixed_filing_and_secondary_move_and_reorder` 测试）；Session `Visit` 身份（`$EDITOR` 前释锁、保存事务下复核）与 TUI/站位修复；首段 `Reply`（引导词+可选空白含软换行+Link）与 `tree_id` 放置；在阶段 1 路径无条件拒绝 `Empirical + MathForm`；更新 `CONTEXT.md` 与 Wiki（`F9`、`M5`）。
3. **阶段 3 · 启动迁移、排他发布与 MCP（`P05`）**：在启动由单外锁与单活连接接管全部迁移（保留迁移前后两次完整性检查，仅移除其内部取锁；无读迁移、`open_existing_db`）后移除读路径迁移；`lifecycle` 锁（跨迁移/绑定/退出等待释放）+ `run_id` 非排队选举 + 降级报告；`next_topic_id` 规则；`dump`/`export` 排他暂存与 `persist_noclobber`；锁超时、`SetTimer`、自启、`zt-boot`；存档隔离且带摘要校验的 Scholar 缓存、限时探测、`keep_figures`/`unpair` 部分与独立状态、`artifact::store`；严格 JSON-RPC 2.0 + MCP 状态机与分离 `base`。
4. **阶段 4 · 读取、学术规则与 `zt-check` 接缝（`P04`、`M5` `relaxes`）**：先落地无进程 `zt-check` 信封、`split_table_cells`（单管道）、`link_occurrences`、变体精确 `read::resolve`（跨别名单次行加载）、Handle 感知 `read::links` CTE 与统一 `mcp.rs` 回读；再落地 `filed_head`、`ImportItem`/`expand_imports`/`heads`、`Runs`/`take_run`/`dependencies::components`、`Tolerated premise`（`Q == L || filed_head(Q) == Some(L)`）、L3 局部 `relaxes`、`study.path` 预标 `M`、`RegisterInputs`、`View::deduplicate`/`gather`、逐次术语校验与 SQL/索引优化。
5. **阶段 5 · GUI、Spread 与 Portable（`P06`）**：`app.js` 暂存校验刷新 + `latestOnly` + 站位/卡片配对 + `actionSubject()`；全链路 Spread `{base, doc}` CAS（`BEGIN IMMEDIATE`、`current == doc` 优先、规范化重试 `{D0,D1}`、409 错误适配器、`portable.js` 仅 HTTP 200 写存储、冲洗隔离与 `tests/ask_spread.rs`）；`CoordinateCapture`（校验 snapshot 版本）放锁；AST+引用定义 `place:` 重映射 + `ordinary_and_term` + `data-target`/`data-meaning`（`href` 导航）+ 降级 + `ws`/`tree.kind` 检索；只读 POST 分流、UTF-8 `chart_tag`、单 GET 图表重算+`chart_id` 校验、`showFigure::close()`、`DocumentPool` 与十六进制 `figure_anchor`。
6. **阶段 6 · `zt-digest` 编译器与 Ledger（`P07`）**：先交付 Batch 初态 Handle/次坐标解析、`scope.rs` `after`/`side_of`、三态 `tree_ops::destination` 与 `D5` `auto_term_heads` + 源 `card_id`；再切换工作流至目录绑定 `apply_fill(FillPermit)`（含已准入/续跑 `explain`）与相对 `build_model`/`split_part`；公开 `check::Run` `Vec<Diagnostic>` + `evaluate_required`、替换 Ledger 扫描器、修复 `proof_finish` 并落地 `D4`/`D6`/`D7`（完整分母 + `faults` + `list`、致命移动记账）；升级 `ledger.sqlite3` v2（三表含 `manifest_baselines` 复合主键与两处 v1 标记及 `verify_schema`）+ TEMP 互换 + `manifest lock`（含 `card::append_src`、`card::set_src`）+ 先提交后原子排水；经涵盖 `fault.by`、`cleanup/book@1` 与就绪事件的对等验证后上线有序前沿 `reconcile` 与 `claim_projection`。
