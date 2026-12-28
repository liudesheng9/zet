## 模型片段登记（`model-map` 预编译模式）

Owner: Xingtong Chen

本轮精读启用了预编译 `model-map`（`S1`）：**不要**在 `calls` 中发出 `create_successor(type="model")` 或 `retype_card(type="model")`。本书各组的模型片段会先汇总到第 2.5 步由规范模型映射一次性定夺归属与规范头卡，再在第 3c 步统一编译。

- **登记到 `model_fragments`：** 你的小节中每出现一个理论模型、概念模型或实证分析（哪怕跨组只占其中一部分），在草案 JSON 的 `model_fragments` 数组中登记一条片段记录（包含 `fragment_id`、`level`、`title`、`spans`、`summary`），并按以下规则标明 `level`：
  1. `"formal"`（第 2 层，形式模型）：原书用数学给出模型，即有符号、方程、推导、带证明的命题，或要靠代数算出的数值例子。
  2. `"concept"`（第 1 层，概念模型）：原书用文字或示意图给出模型，即一个机制、一个分类、一个框架或一段文字论证。原书只引用或概述一个形式模型而不推导它，也算概念模型。
  3. `"empirical"`（第 3 层，实证模型）：原书**自己用数据估计或测量**一个关系，即给出数据、估计式或识别设计，并报告估计值及其标准误、显著性或置信区间（回归表、事件研究、工具变量、断点、随机实验、结构估计、作者构造并验证的测量）。
  - 原书在同一小节先推出理论、再用数据检验它时，**登记两条片段**：一条 `"formal"`（或 `"concept"`）的理论片段，一条 `"empirical"` 的实证片段，绝不混为一条。
  - 原书只转述别人的估计、只给一个数或一个计数时，不登记实证模型片段：那是实证结果，由实证结果层写成 Finding Card。
  - **跨组模型：** 原书同一模型或实证分析分在相邻几组（例如一组是数据与基准估计，另一组是机制检验或附录证明）时，本组照样把本组出现的片段记入 `model_fragments`，并在 `summary` 中说明它承接或补充哪一部分；第 2.5 步会统一归并到同一规范模型。
  - 拿不准形式与概念时写 `"formal"`，后续模型阶段会复核。
- **登记到 `note_bindings`：** 本组中讨论、应用、例示、比较或反驳上述模型片段的读书笔记，不要硬写尚未存在的模型头卡链接；改为在草案 JSON 的 `note_bindings` 中登记一条延迟回链记录（`note_op`、`fragment_id`、`relation_kind`、`note`），第 2.5 步分配规范模型头卡后会自动把准确链接回写到笔记卡上。
  - `relation_kind` 必须取 `VALID_RELATION_KINDS` 中的值，即 `rests-on`、`illustrates`、`contrasts`、`relaxes`、`corresponds`、`objects`、`specializes`、`refers`。
  - `note_op` 是笔记写入操作在 `calls` 中从 0 起计的下标。下面的记录把第一项写入操作对应的笔记链接到已登记的片段 `g002-f1`。

    ```json
    {"note_op":0,"fragment_id":"g002-f1","relation_kind":"rests-on","note":"该结论依赖模型的均衡条件。"}
    ```
- 由模型推出的内容写成一张简洁散文笔记，说明该段在做什么，并用 `note_bindings` 登记回链；不要把推导步骤整段抄进笔记卡。
- 事件卡由事件层另行写出，你不写事件卡。
