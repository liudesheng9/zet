# 自由卡片图片：提案与技术设计

Owner: Xingtong Chen  
状态：提案与技术设计定稿。已基于基线 ZT `0.82.0` / `zt-check 0.27.0`（提交 `6427eb9388192546a58450891daecbcd0c3a685c`）与 Astra（`gpt-6.3-astra`，高推理强度、标准档位）完成两轮深度讨论、代码实证审计与过度设计反驳。  
涉及范围：`src/artifact.rs`、`src/ops.rs`、`src/card.rs`、`src/gate.rs`、`src/gui.rs`、`src/gui/app.js`、`src/gui/app.css`、`src/gui/portable.js`、`src/gui/portable-rules.js`、`src/scholar.rs`、`src/hub.rs`、`src/model.rs`、`src/math.rs`、`src/term.rs`、`src/cited.rs`、`src/main.rs`、`src/session/`、`src/mcp.rs`、`src/dump.rs`、`src/export.rs`、`tools/zt-check/src/`、`CONTEXT.md`、`docs/wiki/`、`tests/`

---

## 摘要

本文档提出并完整设计 **自由卡片图片（Free Card Images）**：将 ZT 既有的 **Artifact（图示/图片附件）** 体系泛化，使用户（以及具权的智能体）可以脱离 Scholar Archive，在**任意卡片类型的任意卡片**中自由**添加、编辑与删除**图片，同时完全保留既有 Scholar Archive 图示及其出处与图解能力。

1. **Markdown 保持唯一事实来源（`![图注](artifact:<sha256>)`）：** 不新增 `card_images` SQLite 表、不为每处图片分配持久 UUID、不建按卡分目录的附件文件夹。每一处图片出现都作为普通 Markdown 写在卡片正文（`cards.text`）中，因此增、改、删图片天然遵守工作区权限（Access）、写入范围（WriteScope）、树锁（Tree Lock）、多坐标统一身份（`card_id`）、终端会话（`$EDITOR`）、备份（`zt dp`）与离线导出（`zt export`）。
2. **来源无关的不可变内容寻址存储（`artifacts/`）：** `<archive_root>/artifacts/<sha256>.<ext>` 严格按内容哈希不可变。替换图片会把新字节写入 `<new_sha>.<ext>` 并仅更新选中的那一处 Markdown 引用；从卡片删除图片只删该处 Markdown 引用，绝不激进删除磁盘上的共享文件。伴随元数据 `<sha256>.json` 保持扁平且完全向后兼容，仅采用一条优先级规则：**Scholar Archive 出处高于本地出处**（本地上传相同字节绝不覆盖既有文献出处）。
3. **覆盖全部 7 种卡片类型与全部合法位置，并修补既有校验器缺陷：** 通过对代码库的实证探测发现，`zt-check` 与 ZT 各结构提取器（`prose_lines`、`plain`、`excerpt`、`formal.rs`、`empirical.rs`、`cited.rs`、`term.rs`、`hub.rs`、`model.rs`、`math.rs`）当前对 Markdown 图片存在系统性处理缺陷——行首图片会吞掉同行后续正文、行内图片的 64 位 SHA-256 摘要会被计入句长、图注文字可能蒙混通过实证/形式模型/引用/术语检查。通过在无进程依赖的 `zt-check` 核心中引入唯一的 `pulldown_cmark` 图片解析与语义投影模块（`tools/zt-check/src/markdown_images.rs`），可一次性消除 `idea`、`event`、`finding`、`model`（L1/L2/L3 及数学单元）、`hub`、`term`、`cited` 全部 7 种卡片类型的逻辑不一致，同时保持权威词法链接扫描器不变，确保既有已锁定树（Locked tree）零破坏。
4. **经两轮 Astra 讨论与反驳精简后的精炼 v1 方案：** 明确否决并精简了 Astra 第一轮方案中的六项过度设计——（a）去掉 `.quarantine/` 隔离目录、恢复日志与写卡时自动复活钩子，改为默认演练、显式确认的 `zt artifact prune --apply --older-than`；（b）将 MCP 从 4 个工具 + 伪造 `target` 对象 + 仅限 base64 精简为 1 个 `store_artifact` 工具，支持受校验的本地 `path` 或 `data_base64`；（c）去掉 `schema_version: 2` 多来源数组与冲突回退探查，保持扁平的“Scholar 优先于 Local”伴随 JSON；（d）去掉引入重型 `image` 解码依赖、200 帧动图解码及全面禁止本地 SVG，改为零新增重依赖的头部/容器结构校验 + XML 感知静态 SVG 校验；（e）将 8 个 CLI 子命令、自研 JS 撤销栈、JS Markdown 光标重定位器、`/api/edit` 指纹迁移及关联树建树弹窗改造精简为 3 个 CLI 子命令与浏览器原生撤销；（f）保持 `zt dp` 在缺图时不阻断整库备份，仅向 stderr 发出明确告警。

---

# 第一部分：产品提案

## 1. 用户能力

### 1.1 自由添加图片（无需 Scholar Archive）

在 GUI 写作台（`openEditor`）中，对任意可写卡片均可：

- **本地文件上传：** 点击 **＋ Image or document → Local image…**（与既有的 Scholar Archive 图示/文档选择器并列）。
- **剪贴板粘贴：** 在 Markdown 编辑框内直接 `Ctrl+V` 粘贴截图或图片。
- **拖拽放入：** 将一个或多个本地图片文件直接拖入 Markdown 编辑框。
- **复用与跨入口添加：** 粘贴 `zt artifact add`（CLI）或 `store_artifact`（MCP）返回的 `![图注](artifact:<sha256>)`，或从其他卡片复制同一图示的 Markdown。

所有添加操作都会在光标处插入标准 Markdown 并立即刷新右侧预览。单张卡片可放置多张图片、以不同图注重复引用同一图片，或将本地图片与 Scholar Archive 图示混排。

### 1.2 编辑卡片中的图片

在写作台内，以及在任意可写卡片的**阅读器大图浮层（`showFigure`）**中，用户均可直接执行：

- **编辑图注（Edit caption）：** 修改该处图片的图注文字，不改动图片字节，也不影响同一摘要的其他出现位置。
- **替换图片（Replace image）：** 上传或选择新图片文件，按新 SHA-256 存入新字节，并**仅替换选中的那一处引用**，默认保留原图注。
- **复制 Markdown（Copy Markdown）：** 复制规范的 `![图注](artifact:<sha256>)` 片段。
- **查看来源（View source）：** 若存在 Scholar Archive 出处，完整保留既有的 **From Scholar Archive · Work N · open it in the book** 链接与按需图解（Explanation）；纯本地图片则安静显示 **Local image**。

> [!NOTE]
> **浏览器内像素编辑（裁剪 / 旋转 / 涂鸦）推迟至 v1 之后。** 文件替换已覆盖核心刚需，避免在 v1 陷入 EXIF 旋转、色彩配置文件、动图压平与有损重编码等画布编辑复杂度。由于替换接口天然支持“新字节 → 新摘要 → 替换选中出现位置”，未来若需要轻量裁剪/旋转，可直接复用同一套替换链路。

### 1.3 删除卡片中的图片

- 点击阅读器大图浮层或预览中的 **Remove from Card（从卡片移除）**，**仅删除该卡片中选中的那一处 Markdown 引用**。
- 用户也可在写作台或终端 `$EDITOR` 中直接删去对应的 `![图注](artifact:<sha256>)` 文本。
- 以上操作均不会删除 `<archive_root>/artifacts/` 中的文件，因此共享同一摘要的其他卡片、已锁定树及未保存草稿绝不会受损。
- 清理磁盘上不再被任何卡片引用的孤立文件，由所有者显式执行独立的 CLI 命令（`zt artifact prune`）。

### 1.4 决定设计的典型场景

假设卡片 `Smith2024/3` 包含两处指向同一 Scholar Archive 图示（`aaaa…`，来自 Work 42，同时被另外四张卡片引用）的引用，并且 `Smith2024/3` 在关联树 `~7` 中被挂载了两次：

```markdown
The original estimates are shown below.

![Baseline estimates](artifact:aaaa…)

The robustness exercise uses the same table.

![Robustness comparison](artifact:aaaa…)
```

用户通过 `~7` 中的某一处挂载点开第二张图，并用本地修正后的图表（`bbbb…`）将其替换：

| 对象 | 预期结果 |
|---|---|
| `Smith2024/3` 中的第一处引用 | 仍为 `artifact:aaaa…`（`Baseline estimates`） |
| `Smith2024/3` 中的第二处引用 | 更新为 `artifact:bbbb…`，保留图注 `Robustness comparison` |
| `~7` 中对 `Smith2024/3` 的两处挂载 | 同步显示更新后的卡片 |
| 引用 `aaaa…` 的另外四张卡片 | 完全不变 |
| `artifacts/aaaa….png` 与 Scholar 出处 | 原封保留；原图解仍绑定于 `aaaa…` |
| `artifacts/bbbb….png` 与本地伴随记录 | 按内容写入一次，`source` 为 `{ "kind": "local" }` |
| 正文指纹与反向链接 | 正文指纹更新；链接目标与生成反向链接保持一致 |
| 若主归档树 `Smith2024` 已锁定 | 拒绝修改并返回标准树锁提示 |
| 若仅挂载宿主 `~7` 已锁定 | 按 ZT 既有外部坐标固定（Coordinate pin）的漂移提示语义处理（`src/coord_lock.rs`） |

若用户随后又从 `Smith2024/3` 删去第二张图，`bbbb…` 成为磁盘上的未引用文件，在所有者显式运行 `zt artifact prune --apply` 之前保持可恢复状态。

### 1.5 核心产品决策

| 决策项 | 方案与理由 |
|---|---|
| **存储权威** | **仅以正文 Markdown（`![图注](artifact:<sha256>)`）为权威。** 不新增 SQLite 表或列；所有卡片类型、坐标、锁、备份与导出天然统一。 |
| **卡片类型覆盖** | **全部 7 种卡片类型（`idea`、`event`、`finding`、`model`、`hub`、`term`、`cited`）与全部 3 种树**（主题树、文献树、关联树），保留各类型既有的合法挂载与学术结构约束。 |
| **标题中的图片** | **禁止在 `# 标题` 或 BibTeX 标题中新增 Artifact 图片。** 标题服务于导航、索引与书目身份，图片应置于卡片正文。 |
| **纯图片想法卡（Idea Card）** | **标题非空且包含至少 1 张已校验 Artifact 图片时允许保存。** 仅豁免 `I2` 字数下限拦截；标题、断链、树锁、缺图、来源义务与字数上限均保持生效。结构化卡片（`event`/`finding`/`model`/`hub`/`term`/`cited`）仍须满足各自的必填文本字段。 |
| **支持格式** | **PNG、JPEG、GIF、WebP、BMP 及经校验的静态 SVG**（单图上限 16 MiB、单边 ≤16,384 px、总像素 ≤32 MP）。 |
| **图注语法** | **结构化编辑/生成统一输出无损纯文本图注**（规范编码 `&`、`[`、`]` 为 `&amp;`、`&#91;`、`&#93;`），确保新图注可自由包含中文、方括号乃至字面 `[[...]]` 而不误造 ZT 链接。 |
| **树锁与权限** | 图片增改删属于卡片正文写入：受主归档树锁、工作区权限（`human` / `agent`）与 MCP WriteScope 约束。 |
| **离线导出** | 只读离线展示全部本地与文献图片（同步修复 `portable-rules.js` 漏掉 BMP 的既有缺陷）；隐藏全部编辑控件。 |
| **`zt del --all`** | **保持不变：** 保留 `artifacts/`（`src/archive.rs:3445–3457`），绝不自动触发清理。 |

---

# 第二部分：技术设计

## 2. 架构总览与核心不变量

收敛后的 v1 功能总增量极简：
- **0** 张新增 SQLite 表或列（坐标模式与写入代次维持 `6`）。
- **1** 个共享 Markdown 图片解析与语义投影模块（`tools/zt-check/src/markdown_images.rs`）。
- **1** 把短生命周期的 Artifact 存储锁（`<archive_root>/zt.artifacts.lock`）。
- **1** 条向后兼容的扁平伴随元数据优先级规则（`Scholar > Local`）。
- **2** 条新增 GUI HTTP 写入路由（`POST /api/artifact/upload`、`POST /api/card/image`）。
- **3** 个 CLI 子命令（`zt artifact add`、`info`、`prune`）。
- **1** 个新增 MCP 工具（`store_artifact`）。

一切卡片正文变更均须走 ZT 既有的事务写卡核心（`src/ops.rs:792–945`）：获取 `zt.edit.lock`、开启 SQLite `Immediate` 事务、校验工作区权限/WriteScope/树锁/卡片类型与模型结构、执行写卡门禁、同步链接索引，并通过 `coord::collect_card_trees` 标记该 `card_id` 涉及的全部坐标所在树。禁止任何图片接口绕过此路径直接 `UPDATE cards SET text = ...`。

---

## 3. 全卡片类型审计与语义图片投影

### 3.1 实证复现的既有校验器缺陷

针对 `zt-check 0.27.0`（`tools/zt-check/src/text.rs:385–395,471–506` 及各类型模块）的离线探测复现了如下真实缺陷——若仅增加上传按钮而不统一图片投影，会在多种卡片类型上引发**误拦截**与**误放行**：

| 根因 | 受影响类型与规则 | 实测缺陷 |
|---|---|---|
| `prose_lines` 整行跳过 `![` 开头的行，而 `plain()` **未剔除**行内图片（`tools/zt-check/src/text.rs:385–395,471–506`） | 全类型（`R2`、`R6`、`R18`、`R19`、`R22`、`I2`） | `![图](artifact:…)实际陈述。` 整行被跳过（`I2` 计为 0）；`实际陈述。![图](artifact:…)` 将 64 位十六进制摘要计入句长（`R2` 达 74 字）；图注中单个 `$` 误报 `R22`；独立图注与行内图注对 `R6` 表现矛盾；`# 标题 ![图](…)` 绕过 `R19`。 |
| `src/ops.rs:4552–4581` 的 `excerpt()` 复制了整行跳过逻辑 | 地图/桌面/预览摘要 | 纯图卡摘要为空；行内图片将原始 `artifact:<64位哈希>` 暴露进摘要。 |
| 原始正文扫描未剥离图片 | `finding`（`F2`/`F3`）、`event`（`E1`）、`cited`（`C1`/`C2`/`C5`、`src/cited.rs:82–89`） | 空 `Cited` 段落放一张图就能通过 `C1` 或多计一句；图注含 `来源：` / `参考文献第` / `[[book]]` 会干扰 `F2` 与引用定位；图片前后的空行会截断 `F3` 结果列表；图注里的 `|` 会破坏表格列数校验。 |
| 原始段落/符号扫描 | `model` L1（`src/model.rs:985–1017`）、L2（`formal.rs`）、L3（`empirical.rs`）、`math`（`src/math.rs:232–276`） | `引入` 段落里的图片会被误判为 `import_target` 错误；`为什么` 段落只有图片就能骗过 `FM3`；图注写 `图 2 标准误 3` 会蒙混通过 `EM1`/`EM2`；图注含 `(H1)` 会触发虚假的 `math::named_labels` 匹配。 |
| 原始成员/头部扫描 | `hub`（`src/hub.rs:186–244`）、`term`（`src/term.rs:246–268`、`tools/zt-check/src/term.rs:874–929`） | `- [[3/2]] ![图](artifact:…)` 用摘要字符骗过 `reason_chars`；术语卡首 `##` 前或 `来源：` 后的图片会误触发 `T1`；术语表行间插图会截断表格解析。 |
| `editMetadata()` 丢弃正文改动（`src/gui/app.js:13990–14011`） | 文献根卡（`kind == 'literature'`） | 打开通用写作台（可编辑正文和插图），但保存回调忽略 `_text` 仅提交 BibTeX，导致用户插入的图片静默丢失。 |

### 3.2 共享核心模块：`tools/zt-check/src/markdown_images.rs`

在无进程依赖的 `zt-check` 核心 crate 中新增单一基于 `pulldown_cmark` 的图片解析与投影模块（不依赖 `cli` feature，供 `zt` 与 `zt-check` 共用）：

```rust
pub enum ImageSyntax {
    Inline,      // ![caption](artifact:<sha> ["title"])
    Reference,   // ![caption][ref] 配合 [ref]: artifact:<sha>
}

pub struct ImageOccurrence {
    pub index: u32,                      // 卡片正文内从 0 开始的源码顺序索引
    pub span: Range<usize>,              // 完整图片标记的 UTF-8 字节范围
    pub destination: String,
    pub digest: Option<String>,          // 合法 artifact:<64位小写hex> 时为 Some
    pub caption: String,                 // 解码后的图注文本
    pub syntax: ImageSyntax,
    pub alt_span: Option<Range<usize>>,  // [...] 内字节范围
    pub dest_span: Option<Range<usize>>, // 目标地址字节范围
    pub editable: bool,                  // 嵌套或歧义结构为 false
}

/// 枚举卡片正文（严格位于 `<!-- zt:reverse-links -->` 之前）中的全部 Markdown 图片出现。
pub fn occurrences(authored_body: &str) -> Vec<ImageOccurrence>;

/// 语义投影：将每个已解析图片范围中的非换行字节替换为空格，保留行号与周围正文。绝不改写持久化 Markdown。
pub fn without_images(authored_body: &str) -> Cow<'_, str>;
```

将非换行字节替换为空格的设计，既保留了报错行号精确对应，又把图片语法、图注文字和 64 位摘要彻底从正文/结构规则视野中移出。

### 3.3 各卡片类型细则矩阵

全部 7 种卡片类型与 3 种树保留既有合法放置规则（`src/card_type.rs:69–78`：树根恒为 `idea`；`src/connection.rs:1742–1752`：关联树原生卡限于 `idea`、`event`、`finding`；其余类型可挂载入关联树并通过主归档卡编辑）。

| 卡片类型 / 种类 | 图片行为与必做改造 |
|---|---|
| **`idea`**（主题根/常规卡、文献笔记、关联树根/原生卡） | 在 `prose_lines`、`plain`、`R2`、`R6`、`R18`、`R19`、`R22`、`I2` 与 `ops::excerpt` 前先运行 `without_images`。当 `without_images` 不含实质正文，但标题非空且存在 ≥1 张已校验 Artifact 图片时，**仅豁免 `I2` 下限拦截**。摘要回退顺序：首段正文 → 首个非空图注 → 安静的 `Image` 标识。 |
| **文献根卡（`kind == 'literature'`）** | 正文支持写作台与阅读器大图编辑。修复 `editMetadata()`（`src/gui/app.js:13990–14011`），在仅编辑 BibTeX 元数据时将 Markdown 面板设为只读（提供显式 **Edit Card text** 入口），杜绝静默丢图。禁止在 BibTeX 标题中写入 Artifact 图片。 |
| **关联树根（`~n`）与原生卡（`~n#k`）** | 经既有 `e`（`openEditor`）与阅读器大图浮层编辑，有标题/无标题关联树根与原生卡均同等支持。遗失坐标（Missing coordinate）不可编辑。 |
| **`event`** | `E1`–`E5` 前运行 `without_images`。图片可放于字段内或段落间，但图注不能充当标题日期（`E1`）或替代必填标签（`时间`、`地点`、`参与者`、`经过`、`来源`）。 |
| **`finding`** | `F1`–`F4` 及来源书目推导（`src/gate.rs:1026–1032`）前运行 `without_images`。纯图片行对 `F3` 结果列表连续性透明，且不能替代 `来源：`。 |
| **`model`（L1 概念、L2 形式、L3 实证）** | 在 `model::import_lines`（`引入` 节中插图不再触发 `import_target`）、`formal.rs`（`FM1`–`FM6`、直觉、符号表、证明步）与 `empirical.rs`（`EM1`/`EM2`、表图定位、估计值/标准误、设计与规格提取）前运行 `without_images`。 |
| **数学单元（`Math form`）**（`theory`、`definition`、`axiom`、`theorem`、`proposition`、`lemma`、`corollary`） | 在 `math::named_labels`、`part_labels`、前提/归属提取与学习顺序分析前运行 `without_images`，避免图注中的 `(H1)` 或符号污染数学结构。 |
| **`hub`**（各级枢纽卡含 Spread 转 Hub 草稿） | `src/hub.rs` 解析、报告与写作台预检统一运行 `without_images`。摘要字符不再计入 `reason_chars`；分组间独立配图不产生成员也不报错。 |
| **`term`**（术语表、术语卡、续卡） | `src/term.rs` 与 `tools/zt-check/src/term.rs` 统一运行 `without_images`。首 `##` 前或 `来源：` 后的纯图行不再误报 `T1`；图片不能替代释义、必填头行或表格行。 |
| **`cited`**（引用文献表与单篇引文卡） | `src/cited.rs` 与 `tools/zt-check/src/cited.rs` 两处实现同步运行 `without_images`（`C1`、`C2`、`C5`、`参考文献第` 检索）。只有图片的必填说明段落仍应判 `C1` 不通过。 |

### 3.4 权威链接扫描器与已锁定树兼容性规则

若全局改动 `tools/zt-check/src/text.rs:967–1054` 的词法链接扫描器使其跳过图注，可能导致未改动过的历史存档卡计算出的链接集合发生变化，进而触发已锁定树的完整性校验故障（`src/tree_lock.rs:2101–2121`）。因此 v1 确立四条清晰规则：

1. **规则 A — 新建与结构化编辑的图注统一规范编码：** GUI、Scholar Archive `keep_artifact`、CLI 与 MCP 共用同一个 Rust 图注编码器：依次将 `&` → `&amp;`、`[` → `&#91;`、`]` → `&#93;`，转义 `\` 并将换行折叠为空格（拒绝 NUL 与控制字符，上限 1,024 个 Unicode 标量）。CommonMark 渲染器会把 `&#91;A&#93;` 还原显示为 `[A]`，而词法链接扫描器绝不会看到 `[[`。
2. **规则 B — 历史手写 Markdown 原样保留：** 历史卡片图注中若已手写 `[[…]]`，保持其原有链接语义；无需批量迁移、重建索引或重封树锁。
3. **规则 C — 语义投影与权威链接提取严格分离：**

| 消费方 | 输入文本 |
|---|---|
| 正文长度、`R2`/`R6`/`R18`/`R19`/`R22`/`I2`、`E`/`F`/`FM`/`EM`/`C`/`T`、`hub`/`model`/`math` 内容分析、`ops::excerpt` | 图片语义投影文本（`without_images`） |
| 权威普通链接与术语链接提取、反向链接、链接索引、WriteScope、锁固定与完整性校验、正文指纹 | 原始正文文本 |

   *（切勿把 `without_images` 笼统传入 `gate::entry` 或 `gate::gather`，因为二者在 `src/gate.rs:903–919,1010–1032` 同时提取权威链接。）*
4. **规则 D — 阅读器快捷操作保护历史图注链接：** 若选中的历史图片出现内包含权威链接，**替换图片**（仅改目标摘要且保留链接范围）可直接执行；**编辑图注**或**移除图片**则跳转打开写作台并高亮选中该处，提示用户该图注含既有 ZT 链接。此外，`POST /api/card/image` 在提交前会重解析候选正文，若有序链接目标或术语使用发生非预期变化（例如删图意外拼接出新的 `[[`），直接拒绝快捷提交。

同步递增 `tools/zt-check/src/contract.rs` 中的规则版本号（若 `I2` 纯图分支改动适用性签名，一并递增适用性版本号），保留既有棘轮机制，用同一更新后的投影评估旧卡与新卡。

---

## 4. Artifact 存储、出处、校验与安全

### 4.1 扁平向后兼容的出处记录（`<sha256>.json`）

沿用既有的扁平 JSON 格式 `{ sha256, bytes, file, source }`，无需引入 `schema_version` 迁移：

```json
{
  "sha256": "<64位小写hex>",
  "bytes": 182734,
  "file": "<sha256>.png",
  "source": {
    "kind": "local"
  }
}
```

既有 Scholar Archive 记录保持 `{ scholar_archive, work_id, file_id, path, caption }` 不变。本地记录刻意不保存宿主机原始文件路径、用户名与上传时间戳，避免泄露本地隐私元数据。

**优先级合并规则（Scholar 优先于 Local）：**

| 既有 `<sha256>.json` | 新写入来源 | 处理方式 |
|---|---|---|
| 缺失 | 本地 | 写入 `source: { "kind": "local" }` |
| 本地 | 本地 | 复用；刷新图片文件 `mtime` |
| 合法 Scholar（含 `file_id` 与 `path`） | 本地 | **保持整个伴随 JSON 原封不动**；刷新图片文件 `mtime` |
| 本地 | Scholar | 升级 `source` 为 Scholar 出处 |
| Scholar | Scholar | 按现行行为刷新 Scholar 出处 |
| 可解析 JSON 且含合法 Scholar `source`，但外层 `sha256`/`bytes`/`file` 受损 | 任一 | 修复外层字段并保留 Scholar `source` |
| 无法解析的损坏 JSON | 任一 | 记录修复警告，并以合法的新来源重写 |

- `in_document` 与按需 Scholar `explanation` 查询保持原样，始终绑定于 `image_sha256`。
- 重复写入相同字节时刷新图片文件的 `mtime`，确保用户重新引用旧孤立图片时自动重置 `prune` 宽限计时，且无需重写图片字节或触碰 Scholar 出处。

### 4.2 并发控制与锁顺序

新增一把短生命周期的归档级 Artifact 锁：`<archive_root>/zt.artifacts.lock`（沿用 `src/archive.rs` 的锁生命周期与恢复惯例）：

- **共享锁：** `zt dp` 与 `zt export` 从获取快照起持有至 Artifact 文件暂存完成（在压缩或发起 Scholar 网络请求前即释放），防止并发的 `zt artifact prune` 删除正在暂存的图片。
- **排他锁：** `artifact::store` 提交文件对以及 `zt artifact prune --apply` 执行期间持有；绝不在读取 HTTP 请求流、等待 Scholar Archive 或等待 `$EDITOR` 期间持锁。
- **严格加锁顺序：** 凡需同时持两把锁的操作，一律按 `zt.edit.lock → zt.artifacts.lock` 获取。

### 4.3 零新增重依赖的图片校验与静态 SVG 规则

ZT 的 `Cargo.toml` 仅有 14 个直接依赖，且服务端从不解码或转码像素（图片由用户本地浏览器通过 `<img>` 沙箱渲染）。因此不引入庞大的 `image` 解码生态，改为在 `src/artifact.rs` 中用约百行有界头部/容器解析替换弱签名检查：

| 限制项 | 上限 |
|---|---|
| 编码字节上限（GUI / CLI / MCP `path`） | 16 MiB |
| 解码字节上限（MCP `data_base64`） | 4 MiB |
| 单边最大宽高 | 16,384 px（溢出检查，须 `> 0`） |
| 单图最大像素数（`width * height`） | 3200 万像素（32 MP） |
| 图注最大长度 | 1,024 个 Unicode 标量 |

| 格式 | 结构校验要点 |
|---|---|
| **PNG** | 8 字节魔数、首个 `IHDR` 块、合法宽高、合理块边界及 `IDAT` 存在 |
| **JPEG** | `SOI`（`FF D8`）、有界 marker 遍历、合法 `SOF*` 宽高、存在扫描数据 |
| **GIF** | `GIF87a` / `GIF89a`、逻辑画布宽高、合法块边界 |
| **WebP** | `RIFF` 长度、`WEBP` 标记、合法 `VP8` / `VP8L` / `VP8X` 宽高 |
| **BMP** | `BM` 文件头、受支持的 DIB 头（`BITMAPINFOHEADER`/V4/V5）、合法像素偏移与有符号宽高 |
| **SVG** | XML 感知静态 SVG 校验（取代子串匹配）：根元素必须为 `<svg`（根治 HTML 夹带 `<svg>` 伪装）、良构 XML、拒绝 `<!ENTITY` / `<!DOCTYPE` 实体扩展、`<script>`、`on*=` 事件属性、`<foreignObject>`、SMIL 动画元素（`<animate*>`、`<set>`）、`javascript:`/`data:` 可执行 URL，以及 `href`/`xlink:href`/`src`/CSS `url(...)` 中的外部 `http(s):` 资源引用；**允许**标准 XML 命名空间（`xmlns="http://www.w3.org/2000/svg"`）与文档内片段引用（`href="#glyph1"`、`url(#clip1)`），并限制节点数与嵌套深度。冻结规则前须用真实 matplotlib、Graphviz、Inkscape 与 TikZ 导出 SVG 回归验证。 |

*（历史 Scholar SVG 若不满足更严格的静态规则，绝不静默删除，仅在重新写入时明确报错。）*

### 4.4 经校验的可用性（`ArtifactStatus`）与事务内校验

修复现行 `artifact::path()` 与 `artifact::read()` 不一致的缺陷（此前磁盘上已损坏的图片可通过 `require_present`、`/api/artifact` 与 `zt dp`，却在渲染和导出时失败）。

定义三种状态：

```rust
pub enum ArtifactStatus {
    Present, // 文件存在、通过格式校验且 SHA-256 与文件名一致
    Missing, // 不存在该摘要对应文件
    Corrupt, // 文件存在（或同摘要多后缀冲突）但哈希或格式校验失败
}
```

- `artifact::verify(root, digest) -> ArtifactStatus` 遍历全部 `KINDS` 后缀（避免损坏的 `.png` 遮蔽同摘要合法文件）并校验 SHA-256。
- **权威写卡校验迁入写卡事务内**（持 `zt.edit.lock` 后执行），消除预校验与提交之间被 `zt artifact prune` 删图的竞态；锁前校验保留作快速报错，批量写卡可辅以操作内短期摘要缓存。
- **历史损图棘轮保护：** 新引入的图片引用必须为 `Present`；若旧卡原本就引用了 `Corrupt` 或 `Missing` 摘要，允许编辑卡片其他内容、替换该图或将其移除，避免把用户锁死在无法修复的卡片上。
- 更新 `artifact::require_present` 报错文案（`src/artifact.rs:185–187`），去掉仅限 Scholar Archive 的表述：
  > *“该卡片引用了当前归档未持有的图片 `artifact:<sha>`；请先上传本地图片、运行 `zt artifact add`、调用 `store_artifact`，或从 Scholar Archive 导入后再保存。”*

### 4.5 HTTP 响应加固

在 `GET /artifact/<sha>` 既有响应头（`src/gui.rs:5987–5999`：`Cache-Control: max-age=31536000, immutable`、`X-Content-Type-Options: nosniff`、`Content-Security-Policy: sandbox; default-src 'none'; style-src 'unsafe-inline'`）基础上增加：

```http
Cross-Origin-Resource-Policy: same-origin
```

---

## 5. HTTP API 与出现位置精确关联

### 5.1 新增路由 1：二进制本地上传（`POST /api/artifact/upload`）

```http
POST /api/artifact/upload
X-ZT-Token: <gui-token>
Content-Type: application/octet-stream
Content-Length: <bytes>

<原始图片字节>
```

成功响应（`200 OK`）：

```json
{
  "sha256": "<64位小写hex>",
  "address": "artifact:<64位小写hex>",
  "media_type": "image/png",
  "bytes": 182734,
  "width": 1600,
  "height": 900,
  "deduplicated": false,
  "markdown": "![](artifact:<64位小写hex>)"
}
```

**服务端接入（`src/gui.rs`）：**
- 在 `src/gui.rs:2226–2249` 的 UTF-8 JSON 读取逻辑**之前**拦截 `/api/artifact/upload`（已完成 Host 校验、`X-ZT-Token` 校验与功能开关校验）。
- 声明的 `Content-Length > 16 MiB` 立即返回 `413`；实际读取使用 `.take(16 MiB + 1)`，对分块传输同样封顶。
- 为 `PendingWrite`（`src/gui.rs:286–299`）新增 `PendingWrite::Upload { request, bytes }` 分支，并限制写队列累计待上传字节数，兼顾非阻塞请求线程与内存上限。

### 5.2 扩展路由：Artifact 元数据查询（`GET /api/artifact?sha=<sha>`）

保留全部既有字段，补充经哈希校验的 `status`、`media_type` 与 `bytes`：

```json
{
  "sha256": "<sha256>",
  "held": true,
  "status": "present",
  "media_type": "image/png",
  "bytes": 182734,
  "source": { "kind": "local" },
  "in_document": null
}
```

仅当 `status == "present"`（通过哈希校验）时 `held` 为 `true`。

### 5.3 新增路由 2：阅读器单处图片操作（`POST /api/card/image`）

加入 `writes_on_post`（`src/gui.rs:301–312`）。请求体（JSON）：

```json
{
  "card_id": "<uuid>",
  "coord_id": "<可选 uuid>",
  "base_fingerprint": "<正文指纹>",
  "image": { "index": 1, "sha256": "<旧 sha256>" },
  "action": "caption" | "replace" | "remove",
  "caption": "修改后的图注",
  "replacement_sha256": "<新 sha256>"
}
```

**事务执行步骤（`zt.edit.lock` + SQLite `Immediate` 事务内）：**
1. 解析 `card_id` 为存活卡片；若提供 `coord_id`，校验其仍指向该 `card_id`。
2. 校验工作区权限、WriteScope 与主归档树锁。
3. 校验当前正文指纹等于 `base_fingerprint`（否则 `409 card_changed`）。
4. 用 `markdown_images::occurrences` 解析当前正文，定位 `image.index`，校验 `digest == image.sha256` 且 `editable == true`（否则 `409 image_changed`）。
5. 执行规则 D（历史链接保护）并构造单范围替换：
   - `caption`：经规范编码器编码后替换 `alt_span`（引用式图片则原地展开为行内语法）。
   - `replace`：校验 `replacement_sha256` 为 `Present`；替换 `dest_span`（引用式 `![图][fig]` 展开为行内 `![图](artifact:<new_sha>)`，保持共享 `[fig]:` 定义不受影响）。
   - `remove`：删除 `span`（若为独立成行图片，可同时清理该空行，绝不合并相邻段落或删改周围正文）。
6. 重解析候选正文，确认出现增量完全符合预期且有序链接/术语目标未发生意外变化。
7. 调用既有的 `src/ops.rs` 卡片编辑事务（保持类型元数据不变、执行门禁、同步链接、`coord::collect_card_trees` 标脏）。
8. 返回 `{ card_id, address, changed, authored_fingerprint, archive_revision, warnings }`。

**错误码表：** `400`（`invalid_request`、`invalid_digest`）、`403`（`invalid_gui_token`、`workspace_read_only`、`scope_refused`）、`404`（`card_missing`、`artifact_missing`）、`409`（`card_changed`、`image_changed`、`tree_locked`、`artifact_corrupt`）、`413`（`image_too_large`）、`415`（`unsupported_image`）、`422`（`invalid_image`、`card_check`）、`503`（`writer_busy`）。

### 5.4 `data-image-index` 精确关联算法（感叹号序数映射）

`src/gui.rs` 渲染前会经过 `normalize_math_delimiters`（`5340–5393`）、`protect_table_pipes`（`5163–5336`）与 `fence_html_charts`（`5404–5446`）三段预处理，偏移量会发生变化。

**关键不变量：** 上述三段预处理器均完整保留所有字面 ASCII `!` 字节及其原始先后顺序（写成契约并加单元测试守护）。

**映射算法（约 10 行代码，无需通用源码映射或 DOM 猜测）：**
1. 用 `markdown_images::occurrences` 解析原始正文，建立 `span.start -> ImageOccurrence` 映射。
2. 分别收集原始正文（`raw_bangs`）与预处理后文本（`rendered_bangs`）中每个字面 `!` 的字节偏移。
3. 若两者数量不等，安全退回只读（不输出 `data-image-index`）。
4. 渲染遇到 `Event::Start(Tag::Image { .. })`（预处理偏移为 `span.start`）时，查出该 `!` 在 `rendered_bangs` 中的序数，反查 `raw_bangs[ordinal]`，匹配起点相同的原始 `ImageOccurrence`，核对 `digest` 与 `editable == true` 后在 `<span class="zt-figure">` 上输出 `data-image-index="<index>"`。
5. 即便中间某张图片被 `fence_html_charts` 包进图表围栏而未产生渲染图片事件，因全部字面 `!` 均被计数，后续可见图片仍精确指向其原始出现索引。

---

## 6. GUI 交互设计（`src/gui/app.js`、`src/gui/app.css`）

1. **写作台（`openEditor`）：**
   - 将既有 `＋ Figure or document` 升级为紧凑菜单：**Local image…（本地图片）**、**Scholar Archive figure…（文献图示）**、**Scholar Archive document…（文献文档）**。
   - 绑定 `paste`（仅当剪贴板含实际图片 `File` 时拦截，普通文本/Markdown 粘贴保持原样，绝不自动抓取剪贴板 HTML 远程 URL）与 `drop`（仅处理本地图片文件，不干扰 `app.js:6619` 附近的地图与卡片拖拽）。
   - 通过 `POST /api/artifact/upload` 上传；记录编辑框文本代次，防止异步上传期间用户继续打字后覆盖新输入。
   - 使用 `document.execCommand('insertText', false, snippet)`（不支持时回退 `setRangeText`）以保留浏览器原生 `Ctrl+Z` 撤销。将插入选区严格钳制在 `<!-- zt:reverse-links -->` 之上，并拒绝静默插入 `# 标题` 行；独立插图自动补齐空行。
   - **修复 `editMetadata()`（`app.js:13990–14011`）：** 在仅编辑 BibTeX 元数据时将正文面板设为只读，避免用户插入图片后因保存丢弃正文而丢失数据。
2. **阅读器大图浮层（`showFigure`）与 `wireMarkdown`：**
   - 替换不安全的默认参数 `wireMarkdown(root, card = state.card)`，改传显式上下文 `{ cardId, coordId, fingerprint, canEdit, mode }`（`saved` | `preview` | `portable`）；缺失精确上下文时（如模型学习视图或局部片段）一律按只读渲染。
   - `showFigure` 展示 **Local image**（或既有 Scholar 来源与图解）；卡片可写时展示 **Edit caption（编辑图注）**、**Replace image（替换图片）**、**Remove from Card（从卡片移除）**、**Copy Markdown** 与 **Close**。
   - 当图片缺失触发 `lost()` 渲染 `.zt-figure.missing` 时，在可写卡片上保留可点击的修复占位入口（**Replace** / **Remove**）。
   - 若同一卡片已在写作台打开，浮层快捷操作直接导向该写作台草稿（或提示 **Continue in writing desk**），避免绕过打开的草稿直接写库。
   - 在 `src/gui/app.css:2103–2116` 中区分 `.zt-figure.block` 与 `.zt-figure.inline`，避免行内图片被强制独占整行。
   - 提交成功后失效该 `card_id` 的正文与渲染缓存，保持当前选中坐标不变，并同步刷新阅读器、地图摘要、桌面与模型板。
   - 既有 `/api/edit` 的原始 `base` 机制与关联树创建弹窗保持不变。

---

## 7. CLI、终端会话与 MCP

### 7.1 CLI（`zt artifact ...`）—— 3 个子命令

在 `src/main.rs:112–125` 紧邻 `zt scholar` 分发：

| 命令 | 行为 |
|---|---|
| `zt artifact add <file\|-> [--caption <text>] [--json]` | 校验并存入本地图片（文件路径或二进制标准输入 `-`），重复字节刷新 `mtime`，输出规范的 `![图注](artifact:<sha>)`（或 JSON 元数据）。 |
| `zt artifact info <sha256> [--json]` | 报告经校验的状态（`present`/`missing`/`corrupt`）、媒体类型、字节数、尺寸、出处（`source`），以及所有引用该图的存活卡片（按 `card_id` 分组列出出现次数与地址）。 |
| `zt artifact prune [--apply] [--older-than 7d] [--move-to <dir>] [--json]` | 默认仅演练（dry-run）：全库扫描两个工作区的全部存活卡片，统计已引用、未引用与损坏文件数及字节数。`--apply` 先输出绑定候选摘要、大小、mtime 与归档修订号的确认计划（沿用 `zt del` 的 `confirm` 确认模式）；确认后按 `zt.edit.lock → zt.artifacts.lock` 加锁重扫全库，跳过 mtime 新于宽限期（默认 `7d`）的文件，绝不触碰损坏或未识别文件，随后删除（或先校验复制再移除至 `--move-to`）已确认的孤立图片与伴随记录。 |

> [!NOTE]
> **显式说明 `prune` 边界：** `--older-than` 衡量的是文件 `mtime`（重复摄入时会刷新），而非卡片删去引用的时间，且无法感知外部长期打开的 `$EDITOR` 未保存草稿。因此 `prune` 默认只读演练，`--apply` 必须经所有者显式确认。

终端会话（`zt`）用户通过 `zt artifact add`（或轻量会话快捷命令 `artifact add <file>`）获取 Markdown 后，在 `$EDITOR` 中自由粘贴与编辑。

### 7.2 MCP（`zt mcp`）—— 1 个新工具（`store_artifact`）

在既有 `scholar_archive_artifact` 旁仅新增**一个** MCP 工具 `store_artifact`（并同步更新 `src/mcp.rs:1702–1709` 的描述，不再宣称只有 Scholar Archive 能提供图片）：

```json
{
  "name": "store_artifact",
  "arguments": {
    "path": "E:\\Research\\figures\\chart.png",
    "caption": "Baseline estimates"
  }
}
```
或互斥地传入：
```json
{
  "name": "store_artifact",
  "arguments": {
    "data_base64": "<base64 图片字节>",
    "caption": "Baseline estimates"
  }
}
```

- **为何同时支持 `path` 与 `data_base64`？** 大语言模型智能体无法在 JSON-RPC 参数中直接输出 1–3 MiB 的 base64 字符串（高达数十万 token）；实践中智能体通常用脚本把图表写到本地文件再传 `path`（≤16 MiB），而 `data_base64`（解码 ≤4 MiB）服务于极小的内存生成图。同时为 `src/mcp.rs:171` 的 JSON-RPC 行读取补充分配前字节上限。
- **无需伪造 `target` 参数：** 与 `scholar_archive_artifact` 一致，存入图片字节不修改任何卡片、树锁或工作区；工作区权限、WriteScope 与树锁校验在随后的 `edit_card` / `create_successor` / `apply_batch` 写卡时统一执行。
- **`path` 的本地文件系统安全边界：**
  - 读取前即拒绝 UNC 网络路径（`\\server\share`）、Windows 设备命名空间（`\\.\`、`\\?\`）、NTFS 备用数据流（`file:stream`）及非普通文件。
  - 通过有界句柄（`16 MiB + 1`）读取，严格执行图片结构校验，绝不回显被拒文件内容，仅返回 `{ sha256, address, media_type, bytes, markdown, deduplicated }`。
  - 为受限部署提供可选的所有者配置项（如 `mcp_artifact_roots` 或禁用开关），可将规范化解析（含 junction/符号链接解析）后的 `path` 限定在指定目录内，或关闭 `path` 模式。
- **不新增多余 MCP 工具：** 智能体已可通过 `get_card` 读取正文，并通过 `edit_card` / `apply_batch` 自由增改删图片。

---

## 8. 备份（`zt dp`）与离线导出（`zt export`）

### 8.1 `zt dp`（`src/dump.rs:628–647`）

- 从读取快照起至 Artifact 暂存结束期间持有共享 Artifact 锁（压缩前即释放）。
- 将经哈希校验的 `<sha256>.<ext>` **与**既有的合法 `<sha256>.json` 伴随记录一并拷入备份包 `artifacts/`，确保 Scholar 与本地出处均可随备份还原。
- **默认绝不因缺图阻断整库备份：** 跳过缺失或损坏文件、不伪造伴随 JSON，并在 stderr 打印明确告警，列出每个缺失/损坏摘要（或缺失的伴随记录）及引用它们的卡片地址。

### 8.2 离线导出（`src/export.rs` 与 `src/gui/portable-rules.js`）

- 在 `cards.json` 中按摘要去重内嵌全部经校验的本地与文献图片（同步覆盖 `src/export.rs:219–221,472–515,1128–1130` 两条导出路径）。
- 对无 Scholar 出处的本地图片跳过 Scholar Archive 桥接调用，确保纯本地树在 Scholar Archive 离线时也能顺利导出。
- **修复已确认的 BMP 离线缺陷（`src/gui/portable-rules.js:1202–1205`）：** 将 `bmp` 加入 `figureSource()` 的媒体类型白名单（`/^image\/(png|jpeg|gif|webp|bmp|svg\+xml)$/`）。
- 离线模式下隐藏全部上传、编辑图注、替换与移除控件；保留缩放、图注、复制 Markdown、已导出图解及缺图提示。

---

# 第三部分：Astra 讨论与反驳总结

本设计经与 Astra（`gpt-6.3-astra`，高推理强度、标准档位）两轮评审与反驳定型。

### 采纳的 Astra 关键发现
1. **全部 7 种卡片类型的系统性 `zt-check` 与结构提取器缺陷**（`prose_lines` 与 `plain()` 分裂、`ops::excerpt`、`formal.rs`、`empirical.rs`、`cited.rs`、`term.rs`、`hub.rs`、`model.rs`、`math.rs`），由共享模块 `markdown_images.rs` 一次性根治。
2. **`editMetadata()` 静默丢弃正文修改的数据丢失隐患**（`src/gui/app.js:13990–14011`）。
3. **`wireMarkdown(root, card = state.card)` 的不安全默认写上下文**（`src/gui/app.js:11315`）。
4. **`artifact::path()` 与 `artifact::read()` 校验不一致**导致的损图漏检。
5. **感叹号序数（`!`）映射算法：** 仅约 10 行代码即可穿透 GUI 全部三段预处理器，将渲染出的 `.zt-figure` 精确对应回原始出现索引。
6. **已锁定树零破坏的链接兼容策略：** 词法链接扫描器保持不变，新图注规范编码 `&amp;`/`&#91;`/`&#93;`，阅读器快捷操作保护历史链接。
7. **`prune` 与 MCP 边界加固：** 重复摄入刷新 `mtime`、事务内复核图片存在性、`zt dp` 暂存期持共享锁，以及 MCP `path` 拒绝 Windows UNC/设备路径/备用数据流与可选目录白名单。

### 明确反驳并精简的六项第一轮过度设计

| 第一轮方案 | 反驳理由与最终精简方案 |
|---|---|
| **`.quarantine/` 隔离库 + 恢复日志 + `restore` + 写卡自动复活钩子**（§17） | 在 `artifacts/` 同目录内移文件释放 0 字节空间，却把隐藏状态机耦合进每次写卡。精简为默认演练、显式确认的 `zt artifact prune --apply --older-than 7d [--move-to <dir>]`。 |
| **4 个 MCP 工具 + 伪造 `target: { action, at }` + 仅支持 base64**（§15） | 仅靠 base64 会消耗数十万 token，LLM 智能体根本无法实用；多余工具拉高每次会话提示开销；存图本身不改任何卡片。精简为 1 个 `store_artifact` 工具，支持受校验的 `path` 或 `data_base64`，去掉 `target`。 |
| **`schema_version: 2` + `origins[]` 数组 + 多来源冲突/回退探测**（§7） | 远超“本地上传不覆盖 Scholar 出处”的实际需求。精简为扁平向后兼容的 `{ sha256, bytes, file, source }`，执行 `Scholar > Local` 单条优先规则。 |
| **引入重型 `image` 解码 crate + 200 帧动图解码 + 全面禁用本地 SVG**（§8） | ZT 仅有 14 个轻量依赖且服务端不解码像素；学术用户常用 SVG 导出图表。精简为零新增重依赖的有界头部/容器校验 + XML 感知静态 SVG 校验 + 三态 `ArtifactStatus`。 |
| **8 个 CLI 子命令 + 自研 JS 撤销栈 + JS AST 光标重定位 + `/api/edit` 迁移 + 关联树建树弹窗改造**（§5.2/§12/§14） | 属于范围蔓延。精简为 3 个 CLI 子命令（`add`、`info`、`prune`）、浏览器原生 `execCommand('insertText')` 撤销与反向链接标记上方钳制、保持 `/api/edit` 与关联树建树弹窗不变（仅保留真实的 `editMetadata()` 数据丢失修复）。 |
| **令 `zt dp` 在缺图时默认直接失败 + 伪造恢复 JSON**（§16） | 备份工具绝不应因单张旧图丢失而拒绝备份整座 SQLite 卡片库。改为继续完成备份、复制经校验的图片与既有伴随 JSON，并在 stderr 给出清晰告警。 |

---

# 第四部分：实施顺序与验收标准

### 推荐实施顺序
1. **共享解析与校验器修复：** 实现 `tools/zt-check/src/markdown_images.rs`，接入 `text.rs`、`core.rs`、`formal.rs`、`empirical.rs`、`cited.rs`、`term.rs`、`src/hub.rs`、`src/model.rs`、`src/math.rs` 与 `src/ops.rs::excerpt`，更新规则版本号并补齐 7 种卡片类型的回归测试。
2. **存储、校验与并发锁：** 实现有界头部/容器与 XML 静态 SVG 校验、`ArtifactStatus`（`Present`/`Missing`/`Corrupt`）、`Scholar > Local` 扁平出处合并、重复摄入 `mtime` 刷新、`zt.artifacts.lock`、共享图注编码器，以及事务内 `require_present`。
3. **单处编辑引擎与 CLI：** 实现 `POST /api/card/image` 事务性单处编辑（含规则 D 历史链接保护与 `base_fingerprint`），以及 `zt artifact add | info | prune`。
4. **GUI 上传、写作台与大图浮层：** 实现 `POST /api/artifact/upload`（`PendingWrite::Upload`、16 MiB 上限与 CORP 响应头）、感叹号序数 `data-image-index` 关联、写作台本地上传/粘贴/拖拽、`editMetadata()` 只读修复、阅读器 `showFigure` 快捷编辑/替换/移除、显式 `wireMarkdown` 上下文，以及块级/行内/缺图样式。
5. **MCP、备份与离线导出：** 实现 `store_artifact`（含 Windows UNC/设备/ADS 校验与有界 JSON-RPC 读取）、`zt dp` 伴随记录 + 共享锁 + stderr 告警、`zt export` 纯本地导出 + `portable-rules.js` BMP 修复，并同步更新 `CONTEXT.md` 与 `docs/wiki/`。

### 验收门禁
- **全 7 种卡片类型与全 3 种树覆盖：** 在 `idea`（含正文卡与纯图卡）、`event`、`finding`、`model`（L1/L2/L3 与数学单元）、`hub`、`term`（术语表/术语卡/续卡）、`cited`（引文表/单篇引文卡）、主题/文献/关联树根卡、次坐标挂载、Reply、Hub 草稿与 Insert 上逐一验证增、改图注、替换、删除。
- **校验器回归：** 行首/行内图片、含 `$` / `[[…]]` / `(H1)` / `图 2 标准误 3` / `|` 的图注、仅有图片的 `Cited`/`Formal` 段落，以及术语卡头尾插图全部行为一致，且既有已锁定树链接完整性零回归。
- **单处精度与并发：** 单卡多处重复摘要、引用式 `[fig]` 图片、图表围栏隐藏中间图片后的 `!` 序数对齐、过期 `base_fingerprint` 冲突（`409`）、主归档树锁拦截 vs 挂载宿主坐标固定，以及 `zt dp` 与 `zt artifact prune` 并发安全。
- **出处与安全：** 全部写入顺序（`Local→Local`、`Local→Scholar`、`Scholar→Local`、`Scholar→Scholar`、损坏伴随文件修复）、恶意输入（截断头、HTML 夹带 `<svg>`、SVG `<script>`/`on*=`/`foreignObject`/外部 `href`、超 16 MiB 分块上传、UNC/ADS MCP 路径），以及含 BMP 与静态 SVG 的离线导出渲染。
