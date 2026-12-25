# ZT Note System

Owner: Xingtong Chen

ZT is a local note system built around addressable Markdown cards, with terminal navigation and a local GUI.

## Language

**Card**:
A note item in the system. A Card is one Markdown document with a `# Title` heading, a Markdown body, and a generated Reverse link section after the `<!-- zt:reverse-links -->` marker. It has a canonical citation address and can retain a permanent Handle.
_Avoid_: Note item, note record

**Regular Card**:
A Card whose Filing Coordinate is below the Tree root in its Home. A non-root Coordinate of a Tree root leaves that Card a Tree root.
_Avoid_: Normal Card

**Card type**:
The kind of content a Card holds. The types are `idea` (the default), `event`, `finding`, `model`, `hub`, `term`, and `cited`. Tree roots are always Idea Cards. A Regular Card filed in a Connection tree may be an Idea, Event, or Finding Card. The type stays with the Card when it moves.
_Avoid_: Card kind (kind means Topic, Literature, Connection root, or Regular), tag, category

**Idea Card**:
A Card of type `idea`: one idea or claim, in the Card's own words. Most Cards are Idea Cards.

**Literature note**:
A Regular Card of type `idea` in a Literature tree, other than the tree's root; a Section anchor is one too. It is a reading note that carries the source's argument, so the Card check judges it by its own rules: the Idea-card sentence, claim-title, duplicate-title and own-source rules are off or advice, and it has no upper size bound. The source line, the formula rule, the Event and Finding formats and the Term rules still apply. An Idea Card in a Topic tree is no Literature note.
_Avoid_: Reading card, book note, summary card

**Event Card**:
A Regular Card of type `event`: it records one event that happened in the real world (what, when, where, who, and the source that reports it), not an idea or an argument. Idea Cards that use the event as evidence or illustration link to it.
_Avoid_: Fact card, case

**Finding Card**:
A Regular Card of type `finding`: it states one empirical result from a source, not an idea or an event. Its body holds six labelled lines: what was measured (`测量`), the data with its sample, period, and place (`数据`), the method (`方法`), the one result with its size or direction (`结果`), its limits (`局限`), and the source line (`来源`). A study with several results gives one Finding Card per result. Idea Cards that rest on the result link to it with a kind word (`印证`, `依赖`).
_Avoid_: Evidence card, result card, fact card, data card

**Model Card**:
A Regular Card of type `model` without a Model facet: the entry point of one whole model. It states the model's question and what the model shows; it may list the model's parts, and a Link from it to a Model part takes that part into the model. Every Card that derives, interprets, extends, or criticises the model links to it or to the part it concerns, so their Reverse links list the discussion of the model.
_Avoid_: Theory card, formula card, model header

**Model part**:
A Regular Card of type `model` with a Model facet. It presents one part of a model in depth and belongs to the Model Card it is filed under (as a successor of the Model Card or of another of its parts), if any, and to every Model Card that links it. So a part may be filed wherever it first connects, and one part may serve several models; a part in no model is reported. A Model Card with its parts is one **model**; which parts it has, what they are called, and how they relate is decided by whoever writes the model. ZT computes the structure from Locations, facets, and Links.
_Avoid_: Sub-card, child model, model section

**Model facet**:
What a Model part presents in its model: a short label (at most 32 characters, one line) chosen by the model's author, such as `设定`, `均衡`, `数值例子`, `a worked example`. There is no required set or order of facets; `setting`, `assumptions`, `timing`, `dynamics`, `solution`, `results`, `intuition`, and `limits` are only stored in one spelling. A model may hold several parts with one facet.
_Avoid_: Role, section, aspect, slot

**Emphasis**:
How much of a reader's attention a Model part asks for: `core` (the heart of the model, what a reader must see first), `aside` (detail a reader may skip), or none (a regular part). Only Model parts have one; the GUI spends ink and space by it. In a unit, `core` is the focus tier, no emphasis the support tier, and `aside` the detail tier, and at most three parts are `core`.
_Avoid_: Priority, weight, importance

**Model relation**:
A Link from one Model part to another part of the same model. The sentence that holds the Link is the relation's reason, and its words give the relation a Relation kind. A model's relations need not form a sequence or a tree, and they are separate from where the parts are filed.
_Avoid_: Dependency edge, arrow

**Relation kind**:
What a Link says about the Card it names, read from the words its author wrote before it in the same sentence: `rests-on` (`依赖`, `基于`, `代入`, `推导自`, `按定义`, `rests on`, `uses`, `cites`), `illustrates` (`例示`, `案例`, `印证`, `for example`), `contrasts` (`对照`, `区别`, `逆命题`, `unlike`), `relaxes` (`放宽`, `推广`, `extends`), `corresponds` (`对应`, `类比`, `参照`, `maps onto`), `objects` (`反驳`, `批评`, `counterexample`), `specializes` (`特例`, `特殊情形`, `special case`: every object of the linking Card is an object of the linked one), or `refers` when no such word stands before it or the word is `引出`, which points the other way (the linked Card builds on this one, and its `承接` carries the relation). A Link right after another in the same sentence shares its kind. `term` is the one kind assigned by syntax instead: a Term use reads as `term` whatever word stands before it, and it is no reasoning kind. Kinds are computed from authored text; a derived Link index may retain the computed value, never independent Card metadata. Only `rests-on` places a part on the Model board.
_Avoid_: Link type, edge label

**Loose part**:
A Model part in no Model relation: it links no other part and no part links it, such as a historical case or a variant set beside the model.
_Avoid_: Orphan, detached part (a detached part is one that belongs to no model)

**Model neighbour**:
A Card outside a model that links one of its Cards or is linked by one, with the Relation kind and sentence of that Link, such as an Idea Card that relaxes an assumption or another model a part corresponds to. Tree roots are not neighbours.
_Avoid_: Discussion card, external part

**HTML chart**:
HTML in a Card body that the GUI shows as a figure: a ```` ```chart ```` fence, or a raw HTML block that opens with a chart element such as `<figure>`, `<div>`, `<svg>`, or `<table>`. It runs sandboxed, apart from the GUI and its token; it may draw with scripts, use TeX, and name Cards with `[[address]]` or `data-zt="<address>"` to let a reader open them. Text inside a chart fence is not a Link.
_Avoid_: Widget, embed, diagram card

**Artifact**:
An image a Card body shows with `![caption](artifact:<sha256>)`. The GUI can upload a local image, the owner can run `zt artifact add`, and an MCP client can call `store_artifact`. ZET also takes figures from Scholar Archive. It verifies the image and keeps the bytes once in the archive's `artifacts/` folder, addressed by their SHA-256. When the same bytes arrive from both origins, Scholar Archive provenance takes precedence over local provenance. The image belongs to the archive and can appear in several Cards. Removing a reference leaves the image available until an explicit, confirmed `zt artifact prune` moves it out of the store.
_Avoid_: Attachment, asset, embed, image card

**Explanation**:
What an Artifact shows, written by a DeepSeek agent that looked at the image, never OCR text. The Scholar Archive keeps it beside the original image, bound to the image's bytes; a Card never holds it, and the GUI reads it from the archive when a reader opens the figure.
_Avoid_: Caption, alt text, OCR

**Portable export**:
One tree written by `zt export` as a folder of exactly two files: `cards.json`, the tree's Card data with each Card's rendered HTML, its models, figures and chart pages, and `index.html`, the GUI itself with no Card data. It reads with no `zt`, service, Scholar Archive or network; a function that needs the service says it is not available in the portable version. It is for reading: it restores nothing, and a dump stays the backup of the whole box.
_Avoid_: Backup, static site, snapshot

**Document link**:
A Card-text reference to a whole document the Scholar Archive manages (a PDF or Markdown), written `[label](scholar:<file_id>)`, optionally with a fragment such as `#page=12`. Unlike an artifact, ZET keeps no copy in the archive: the GUI fetches the document through the Scholar Archive bridge when a reader opens it, and caches it while the archive's copy keeps its size. A PDF opens in the browser's viewer; a Markdown document opens as a reading page with its own figures. A Document link is not a Link: it names no Card and has no Reverse link.
_Avoid_: Attachment, file link, source link

**Literature Card**:
A Card representing one bibliographic work. It carries bibliographic metadata in addition to Card text, and is the root of its own Literature tree.
_Avoid_: Reference Card

**Literature type**:
What kind of work a Literature Card is: `history`, `economics`, `mathematics`, or `others`. Every Literature Card has exactly one, and one nothing has declared is `others`. A digest declares it when it creates the tree, and any client may change it afterwards. It is a shelf label beside the Card, not Card content: it changes no Card text, a Citation-key rename keeps it, and a Lock does not hold it.
_Avoid_: Card type (that is what a Card holds), category, tag

**Tree root**:
The defining Card of a Topic, Literature, or Connection tree. The Tree record names it in `trees.root_card_id`, and its Filing Coordinate is the tree's root Coordinate. It can take a Direct successor. The defining Coordinate cannot move or take a Side successor, and deleting the root uses the whole-tree delete plan. The same Card can stand at a non-root Secondary Coordinate.

**Topic tree**:
A Tree of role `topic` rooted at its Topic Card (`<topic>/0`). It holds the Filing Coordinates of its own Cards and can host Secondary Coordinates of Cards from any Tree or Workspace. Also called the idea tree.

**Literature tree**:
A Tree of role `literature` rooted at its Literature Card (`<citation-key>`). It holds the Filing Coordinates of its own Cards and may host repeat Coordinates of those Cards, including its root. Filing stays within that Literature tree.
_Avoid_: Reference tree

**Connection tree**:
关联树. An authored Folgezettel tree `~<n>` in which a person or agent places any Cards, or any set of Cards at once, from anywhere in the archive (including the same Card multiple times), arranges them freely on a spine (`~7/1`, `~7/2`, Side branches `~7/2|a`) whatever their Homes are, writes native Cards in it (`~7#4`), and records Tree connections between any two of its Coordinates. Its defining Card `~7` may hold a title, a body, or nothing (an untitled root is stored with its Handle as its title and reads as untitled). A short shelf tag `purpose` is optional metadata. The root is citable as `[[~7]]` and can take a whole-tree Lock. Its number is never reused. There are meant to be many more Connection trees than Literature trees. See docs/multi-tree-coordinates-proposal.md, docs/connection-trees-free-proposal.md, and docs/multi-coordinate-cards-proposal.md.
_Avoid_: Reading tree, working tree, relation tree, graph tree

**Card identity**:
The immutable `card_id` a Card receives once when it is created, independent of its citation address. It carries its immutable `owner_workspace` and a commit-enforced `filing_coord_id` pointing to its Filing Coordinate. A deleted Card's identity is retired (with its last address and title), never deleted or reused.

**Coordinate**:
坐标. One occurrence (`coord_id`, UUID) of a Card in any Tree (`Topic`, `Literature`, or `Connection`), stored uniformly in `coordinates` with `(tree_id, host_workspace, card_id, parent_coord_id, edge, slot, gloss)`. Every live Card has **at least one** Coordinate, and may hold **multiple** Coordinates across different Trees or **multiple** Coordinates in the **same** Tree (including beneath itself by Card identity, while `parent_coord_id` stays strictly acyclic). Its path (`3/2|a`, `Hart1995/4`, `~7/2|a`) is derived from the Tree topology and sparse `slot`; a Secondary Coordinate path is navigation-only and refused inside `[[…]]`, whereas `[label](place:<coord_id>)` bookmarks one specific occurrence. See docs/multi-coordinate-cards-proposal.md.
_Avoid_: Copy, duplicate, placement (legacy storage term)

**Filing Coordinate**:
主归档坐标. The single distinguished Coordinate of a live Card, identified by `card_identity.filing_coord_id` and held in its `owner_workspace`. Its Tree and position determine the Card's canonical address (Location, Citation key, or Handle), write-gate context, and membership in Model, Math, Term, Cited, and Hub reports. A filing move can relocate that Coordinate, and `refile_card` can designate another Coordinate in the owner Workspace.
_Avoid_: Primary copy

**Secondary Coordinate**:
次坐标. Any Coordinate of a Card other than its Filing Coordinate (`coord_id != card_identity.filing_coord_id`). It has its own parent, edge (`direct` or `side`), sparse `slot`, children, positional gloss, and Tree connections. A Secondary Coordinate at a free slot leaves Card text, citation addresses, and scholarly filing unchanged. A splice that displaces a Filing Coordinate in a Topic or Literature tree is refused unless the operation explicitly authorizes that filing change. A free Side slot or a Connection tree (`~n`) can hold the occurrence without displacing the filing.
_Avoid_: Topic-side mount (retired `+k` shelf), alias, copy

**Home**:
The Tree containing a Card's Filing Coordinate. Resolve `card_identity.filing_coord_id` to its Coordinate and follow `coordinates.tree_id` to the record in `trees`. That Tree supplies the Card's role, write-gate context, and Lock membership. For example, after Card `~7#4` is refiled into `~8`, its Home is `~8` and its Handle still cites it as `~7#4`.

**Handle**:
A permanent citation issued by a Connection tree, of the form `~<tree>` for its root or `~<tree>#<handle>` for a native Card. `[[~7#4]]` follows the same Card through moves, refiling and deletion of the issuing tree as long as the Card survives. A Handle is never reused. A path such as `~7/4` identifies a Coordinate for navigation.

**Station**:
A Coordinate viewed in the Terminal Session or a Connection tree (`coord_id`, bookmarked by `[label](place:<uuid>)`). Its derived coordinate path changes when the tree is reorganized; only a Filing Coordinate's canonical address or Handle may stand inside `[[…]]`.
_Avoid_: Copy, reference (a station is no copy of the Card)

**Mount**:
A Secondary Coordinate whose Card has its Filing Coordinate in another tree. Placing adds a Coordinate by `card_id` and writes nothing into the Card; a mounted Tree root stands as one portal Coordinate and never expands its home tree.

**Positional gloss**:
An optional one-line plain-text note (at most 240 characters, no Links) on a non-root Coordinate: why this Card sits at this spot. A move that changes a Coordinate's structural predecessor asks for the gloss to be reviewed.

**Tree connection**:
An authored association recorded between two Coordinates (`from_coord_id`, `to_coord_id`) of the same Tree (`connection_id`): neutral (a blank quick-connect, no claim) or directed, with an optional free label (1–32 characters, never translated), an optional canonical Relation kind (for local filtering), and an optional plain note (at most 400 characters). Both endpoints may belong to different Coordinates of the same Card (`from_coord_id != to_coord_id`). It follows its two Coordinate IDs through every reorganization and is never a Link: it writes no Card, no Reverse link, and no Model report.
_Avoid_: Link (a Link is authored inside a Card body), edge

**Missing coordinate**:
遗失坐标 (formerly *Missing mount*). A surviving Coordinate whose Card was deleted at its Filing Coordinate. It keeps its `coord_id`, derived path, gloss, children, and Tree connections; a new Card at the old Location never revives it; its host's owner repairs it by `rebind_coordinate` (deciding every connection) or `detach_coordinate`.

**Projection**:
The part of a crossing Tree that lies in the plane of the Tree being read (docs/connection-trees-free-proposal.md D4, docs/multi-coordinate-cards-proposal.md §8.8): keyed by `coord_id`, its Coordinates whose Cards appear in that plane, structure lines to each Coordinate's nearest in-plane ancestor (with `hops` outside the plane, including Missing hops), every Tree connection between two in-plane Coordinates (including equal-Card/different-`coord_id` lines and parallel assertions), and per-Coordinate exits (`exits_by_coord`). The Map draws the projection as Crossings.
_Avoid_: Overlay (the Dependency Lens overlay is another view), copy

**Dependency Lens**:
A read-only, revision-bound view of the authored reasoning Links (`rests-on` by default) of one Card or one Model/Math unit across books: prerequisites, dependents, cycles, reach-in diagnostics and the exact invoking sentence of every edge. A Connection tree's connections may be overlaid for comparison but never enter the closure or the seed order.

**Citation key**:
The client-assigned, case-significant string address of a Literature Card. It is exactly the entry key in that Card's BibTeX metadata, is never a valid Location, and cannot differ from another Citation key only by case.
_Avoid_: Literature Location, Literature ID

**Workspace**:
One of the two halves of the archive, **human** and **agent**. A Card has one immutable owner Workspace and files there. A Tree has one Workspace, which is the host Workspace of every Coordinate it holds. A Topic or Connection tree can host Secondary Coordinates of Cards owned by the other Workspace. Card addresses are unique across both Workspaces and Links may cross them.
_Avoid_: Space, vault, account

**Zone**:
The grouping of a Workspace's trees by role. The Topic, Literature, and Connection zones each hold the trees of that role. A Card's own Zone comes from its Home.
_Avoid_: Section, folder

**Access**:
Which Workspaces a client may change. Every client may read both Workspaces. The human's own tools (the Session, the GUI, and shell commands) may change both. The MCP server may change only the agent Workspace and refuses any change that would rewrite the body of a human Card. Card writes use the owner Workspace. Coordinate writes use the host Workspace. Regenerating a human Card's Reverse links is not a change to it.

**Lock**:
One owner promise about one whole Topic, Literature, or Connection tree, set and ended at its defining root. A tree has at most one active Lock. It seals the authored identity of Cards filed there and the tree's Coordinates and Tree connections. A Card belongs to the Lock of its Home, including a Connection Card whose Handle was issued by another tree. The Lock also pins external Cards named by members' Links or held at the tree's Coordinates. Its note, end, and any integrity faults stay in the archive after it ends.
_Avoid_: Freeze, read-only flag, archive lock

**Locked tree**:
A tree whose active Lock still governs it. Its Cards stay readable, selectable, linkable, and usable in a Spread or as the target of a Reply. Authored writes to its filed Cards and changes to its hosted Coordinates and Tree connections are refused for owner and agent alike. The refusal names the Lock and its root.
_Avoid_: Read-only tree, frozen note, closed topic

**Pinned target**:
A live Card with its Home outside a Locked tree that pins it. Both kinds of pin prevent deletion, a change to its citation address or Home, and replacement of its Filing Coordinate. A Link pin comes from a filed member's authored Link (including a Term use) and records its source Card and the target row. Rewriting that literal Link would edit the Locked source. A Coordinate pin comes from a hosted occurrence of the Card and records that Coordinate and the target's identity. The target's body stays editable subject to its own Home's Lock and Workspace access. An edit to a Coordinate-pinned Card can appear as advisory drift for that occurrence. Broken Links and Missing coordinates at lock time create no pin.
_Avoid_: Frozen Card, referenced note, dependent Card

**Emptied tree**:
A Topic or Literature tree the owner emptied with `zt del --at <root> --keep-root`: every Regular Card is deleted and the Tree root stays with its row identity, address, kind, Workspace, BibTeX and authored text unchanged. Links to the root from outside stay valid, the root's generated Reverse section forgets the deleted children, the next Direct successor is again `<tree>/1` or `<citation-key>/1`, and the global Topic allocation is untouched. An already empty unlocked tree can be emptied again, which writes nothing and advances no revision.
_Avoid_: Cleared tree, truncated tree, deleted tree

**Reply**:
One human Card an owner writes to answer one agent Card. It opens with a relation word (`印证`, `反驳`, `放宽`, or `对应`) and a Link to that agent Card, carries the owner's own thought, and is filed in a human Topic, not beneath the agent Card. Its Link and the generated Reverse link carry the connection across the Workspaces; the agent Card's authored text never changes.
_Avoid_: Comment, response Card, human note

**MCP server**:
The Model Context Protocol server started with `zt mcp`. It speaks JSON-RPC over stdio, offers every Card operation as a tool, and acts with agent Access.
_Avoid_: API, bot

**Scholar Archive**:
The user's separate local archive of scholars' publications (Works, abstracts, sources, journals, workspaces) and the PDF/Markdown documents linked to them, served at `http://127.0.0.1:8765`. ZET reads it; it is never part of the card archive.
_Avoid_: Paper database, library

**Scholar Archive bridge**:
The authenticated connection between ZET and the Scholar Archive. Each side has its own connector; only a paired ZET may use it, and every request and answer is signed with the pairing secret. It exchanges information, with one narrow write: an Explanation saved beside its image. Nothing read through it changes a Card. Taking an artifact through it copies the image into ZET's own `artifacts/` folder; opening a Document link reads the document through it into ZET's cache.
_Avoid_: API, sync, import

**Location**:
A canonical filing address for a Topic Card or a Regular Card filed in a Topic or Literature tree, such as `1/0`, `1/1`, `1/2|c|4|b|b`, or `Smith2024/1|a`. The text before `/` is the tree's public key (a Topic number or a Citation key). A Secondary Coordinate can have the same path syntax and is addressed for navigation.
_Avoid_: ID, path

**Topic**:
A special Card whose Location is `<topic>/0`. Its title is the topic name, and its body text is a short description.
_Avoid_: Root note, category

**Pointer**:
The current position in the card space for one interactive terminal view.
_Avoid_: Cursor, current note

**Edit caret**:
The text insertion position inside a card being edited.
_Avoid_: Edit cursor, pointer

**Session**:
One interactive terminal view with its own pointer, current Workspace, and command bar.
_Avoid_: Window, shell

**Link**:
A Card-text reference written with the `[[target]]` macro. Its target is a Location, Citation key, or Handle such as `[[~7#4]]`. Use `[label](place:<coord_id>)` to bookmark a specific Coordinate. A Secondary Coordinate path or Connection traversal path is refused in a Link.
_Avoid_: Edge, relation

**Broken link**:
A link macro whose target card no longer exists after deletion.
_Avoid_: Missing reference, dead edge

**Reverse link**:
Generated text on a target card showing which source cards link to it.
_Avoid_: Backlink, inbound edge

**Direct successor**:
The single continuation of a Coordinate, recorded with a number in its path.
_Avoid_: Direct success, next note

**Side successor**:
An alternative continuation of a non-root Coordinate. A Coordinate can have many Side successors. Each gets its letter label from its slot.
_Avoid_: Side success, branch

**GUI**:
The local browser interface the service runs while it is up; `zt gui` tells where it listens. It renders Card Markdown (with TeX math in `$...$` and `$$...$$`, HTML charts, artifacts, and Document links) and changes Cards through the same rules as the Session. An open GUI window is not a Session: it goes down with the service.
_Avoid_: Web app, frontend

**Folgezettel map**:
The GUI view of one tree, laid out by address: Direct successors continue downward and each Side successor starts a new column.
_Avoid_: Tree diagram

**Table**:
The GUI view where a reader lays Cards from anywhere in the slip-box side by side to work with them as one set. A Card on the Table stays filed in its tree. The Card held (the Pointer, when it lies on the Table) is squared up and lifted, the Cards it relates to keep their ink and their threads (each named by its Link kind), and the rest recede; its neighbours not yet on the Table wait within reach beside it.
_Avoid_: Canvas, board, workspace

**Spread**:
One named set of Cards laid out on the Table: which Cards, where each lies, and which lies on top. A Spread kept from a question also keeps that whole question, while its display name stays short. The archive keeps every Spread; a Spread follows its Cards through moves and renames, loses a Card that is deleted, and changes no Card. Filing a Spread as a card writes a Card that lists its Cards with Links.
_Avoid_: Collection, selection, set

**Model board**:
The GUI view of one model, below a Model Card or Model part: the Model Card as the way in and each part as a small card under the parts it rests on, with a thread for each Model relation (a dashed arc named by its kind when it is not `rests-on`) and Loose parts in a tray. It is laid out by `rests-on` relations, not by address, and inked by attention: the open part, the parts it relates to (with their kinds and reasons), and core parts stay legible; the rest recede to their facet. Below it lie the open Card's Model neighbours and the other models a shared part serves.
_Avoid_: Model map, model diagram

**Model range**:
The Model Card and the Model parts filed under it.
_Avoid_: Model scope, model folder

**Model member**:
A Card of a model: a Card in its Model range, or a shared part that the Model Card takes in: by an Import, or (until every book is migrated) by a `（共用）` line of its `结构` list or any other Link from the Model Card to a Model part (a False share).
_Avoid_: Model element

**Build order**:
The order in which a reader builds a model. The **main line** starts at the Model Card's first Side successor (the setting) and follows its Direct successors in the range: the setting, then each step, then each result. A part below a main-line part through a Side successor holds an example, a case, or a variant of that step. A later Side successor of the Model Card stands outside the build (a correspondence, a limit, a history). A shared part takes its place just before the first main-line step that needs it, directly or through another shared part, and after the shared parts it rests on itself. ZT computes the build order (`get_model` `build.order`); the divider tabs follow it.
_Avoid_: Reading order, sequence

**Derivation part**:
A Model part whose only job is one step of a derivation, or one length of a long step: it starts from parts earlier in the build order and ends at an intermediate result that a later part uses. Its facet starts with `推导`, and its emphasis is normally `aside`. The Model board draws it as a slim slip on the thread between the parts it connects.
_Avoid_: Proof card, helper card, bridge card

**Derivation chain**:
Two or more Derivation parts next to each other in the build order that together carry one long step: each starts from the result of the one before. The size of a Card, not the length of the step, decides how many Derivation parts a step takes, so any number may stand between two parts. The build report lists each chain (`build.chains`) with the members just before and after it.
_Avoid_: Derivation sequence, proof chain

**Building block**:
A part of one model that other models import, with the parts under its Side successors (its block: a setting tree, a result with its proof, a chapter with its results), or a whole model. It is filed once, in its home model; another Model Card imports it with one `整块` line of its `**引入**` section, which also brings the parts of the home model the block rests on (its closure), and the build order keeps the import together, premises first (#205). Among mathematical units, a building block is a whole unit that units of two or more theories cite; its home is the theory that proves it, and a step that two proofs need becomes a lemma, not a shared part.
_Avoid_: Library part, common part, lemma card (for a shared part of a model)

**Import**:
One line of a Model Card's `**引入**` section that takes a building block of another model in: `- 单卡 [[X]]：…` takes the Card X alone, `- 整块 [[X]]：…` (or a line with no word) takes X with its block. The only intended way to share a part between models (#205, docs/model-shared-blocks-proposal.md). A line that names no part of another model is an `import_target` fault in the build report; the Links of the section never keep the Model Card from changing type.
_Avoid_: Reference, borrow line, 共用 line (the legacy form)

**False share**:
A Link from a Model Card, outside its `结构` list and its `**引入**` section, to a part of another model (a `对照` or `参照` line, a mention in the question). Until every book is migrated it still makes the part a member, and the build report lists it (`build.false_share`) with its fix: import it, or link it from a part.
_Avoid_: Accidental member

**Self-sufficient model**:
A model a reader can build from nothing by reading only its own Cards in build order. Every rests-on relation from a Card in its range targets a Model member, a Cited premise, or the Book notation table, and no main-line part rests on a later part. ZT reports the faults (`closure`, `reach_in`, `forward`, `unanchored`) in the build report; it does not enforce them.
_Avoid_: Closed model, complete model

**Elaboration level**:
How the source builds a model, stored on its Model Card. Level 1 is `concept` (in words), level 2 is `formal` (in mathematics), and level 3 is `empirical` (from data). Formal and empirical models each have their own rules. A Model Card without a level is unclassified. The build report runs formal-model checks only when the Model Card explicitly has `Level::Formal` and has no Math form. The book digest decides the level from how the source states the model and builds it to that level.
_Avoid_: Depth, detail level, maturity, tier

**Concept model**:
A model of Elaboration level 1. The source states it in words or a diagram: a mechanism, a typology, a framework, or a verbal argument, or a formal model the source only cites. Its Model Card and at most a few parts state the question, the mechanism, and the result in words; it has no derivation ledger and no Derivation parts, and the build report lists any Derivation part in it (`beyond_level`).
_Avoid_: Informal model, sketch, light model

**Formal model**:
A model of Elaboration level 2 (excluding mathematical units carrying a `Math form`). The source builds an economic or econometric object and establishes claims from stated primitives, maintained restrictions, and an explicit criterion (an equilibrium definition, solution concept, optimization problem, dynamical law, or identification criterion). Its justification may be an algebraic derivation chain (`推导`), a verbal, constructive, or diagrammatic argument (`论证`), a cited external proof, a heuristic, or a numerical experiment (`数值实验`). Every Level 2 formal model uses the 6 nonexclusive claim objects and 15 canonical formal roles (`设定`, `符号表与读法`, `假设`, `定义`, `判据`/`均衡定义`/`解概念`, `第 k 章`, `基准`, `结果`, `推导`, `论证`, `边界`, `校准`, `数值实验`, `例示`, `局限`), keeps its notation and term table card at `<head>|a|a`, files proofs beneath their results as Side branches (`of`/`after`), separates source attribution, logical force, and evidentiary status (`FM1`–`FM6`, Layer 1 build faults, pinned `inventory.json`, docs/formal-models-proposal.md), and fits each part on one Card (at most 24 sentences and 800 characters of prose, and at most 12 steps in a Derivation part, by default: twice the base limits).
_Avoid_: Math model, full model, rigorous model

**Empirical model**:
A model of Elaboration level 3. The source estimates or measures a relation from data: it names what it estimates, the data, a specification and the argument that the estimate means what it claims, and it reports estimates with their size and uncertainty. A reduced-form regression, a design-based estimate (difference-in-differences, event study, instrumental variables, regression discontinuity, a randomized experiment), a structural estimation with its counterfactuals, and a measurement framework the source builds and validates on data are empirical models. Its parts take the empirical roles read from their facet prefixes (`数据`, `变量表`, `设计`, `假设 k`, `规格`, `第 k 章`, `估计`, `表 n`, `图 n`, `检验`, `换算`, `参数`, `反事实`, …), its main line is the Evidence spine, and its only Derivation part derives an estimating equation or an estimator. The build report adds the role faults `empirical_shape`, `estimate_unbound`, `spec_unbound`, `test_unbound` and `variable_uncovered`, and reports `evidence_bound` (docs/empirical-models-proposal.md). A theory and its test are two models, joined by an import.
_Avoid_: Regression model, econometric card, results model

**Estimand**:
What an Empirical model estimates, in words: the effect (or association) of what on what, for whom (估计对象).
_Avoid_: Target, parameter of interest (for the words)

**Specification**:
One estimating equation of an Empirical model with the outcome, the regressor of interest, the fixed effects, the controls, the sample, the weights, the estimator and the standard errors (规格). A main-line specification is a baseline and needs a `rests-on` Link to a Data, Measure, or Sample member. An off-main-line specification is a variant filed under the specification it changes and states that one change. For `spec_unbound`, a variant may use either `rests-on` (`依赖`) or `relaxes` (`放宽`) to link to another Specification member. Only `rests-on` Links contribute premises to the build order.
_Avoid_: Setting (of an empirical model), model column

**Estimate part**:
A part of an Empirical model that states one reported estimate (`估计：…`): the coefficient, its Specification and table cell, its uncertainty, the sample size and its magnitude in words. Its numbers are written from the source table's cell by script, and the evidence check refuses a number the source does not hold.
_Avoid_: Result card (for an estimate)

**Evidence chain**:
The parts filed under an Estimate part that support or qualify it: the tests of the identifying assumptions, the figure, a conversion of the magnitude. It plays the role a proof chain plays under a result.
_Avoid_: Robustness branch

**Evidence spine**:
The main line of an Empirical model, in the order a reader comes to trust a number: data, [hypothesis], design, the baseline Specification, then the chapters (main estimates, identification tests, robustness, heterogeneity and mechanisms, quantification or counterfactuals), with the estimates under their chapters and each estimate's Evidence chain under it.
_Avoid_: Results order

**Tolerated premise**:
A premise of a shared part that lies in the shared part's home model but is not a member of this model. The build report lists it; it is not a fault. When it is a Derivation part, the report suggests taking it in too, so the whole derivation reads in the model.
_Avoid_: Borrowed premise, leak

**Math form**:
The kind of mathematical unit a Model Card states. The forms are `theory`, `definition`, `axiom`, `theorem`, `proposition`, `lemma`, and `corollary`. Only the unit's Model Card can store the form. An Empirical Model Card cannot carry a Math form. This restriction applies at every write-gate stage. A Model Card without a form is an ordinary model.
_Avoid_: Math type, statement kind, role

**Unit**:
A Model Card with the Math form `definition`, `axiom`, `theorem`, `proposition`, `lemma`, or `corollary`, with its parts. It states one definition, one axiom, or one result. Its parts take a fixed facet set (`前提`, `证明思路`, `证明：…`, `推导：…`, `结论`, `直觉`, `图示`, `例子`, `非例`, `反例`, `假设作用`, `等价刻画`, `另证`, `习题`, `历史`, `记号`).
_Avoid_: Math card, entry

**Result**:
A unit of the Math form `theorem`, `proposition`, `lemma`, or `corollary`. Its Model Card holds the statement: labelled hypotheses (H1, H2, …) and a conclusion. Its main line holds the proof: the premises, the proof plan, the proof steps, and their Derivation parts.
_Avoid_: Theorem card, claim

**Theory Card**:
A Model Card with the Math form `theory`: the way into one theory, normally one chapter. It states the theory's question, its main results (at most seven), and its objects; a Link from it takes in a whole unit. ZT orders its units by dependency and reports its tools and users.
_Avoid_: Chapter Card, hub (a hub orders nothing), structure Card

**Cited premise**:
A rests-on Link from a Card of any model to the Model Card of a unit, or to the Book notation table. The proof uses the statement as a tool; it is not a closure fault.
_Avoid_: Imported result, external premise

**Reach-in**:
A rests-on Link to a part inside another unit. It is a fault: rest on the unit's statement, or make the step a lemma.
_Avoid_: Leak, borrowed step

**Crux step**:
The one proof step that carries the idea of a proof: a main-line `证明：…` part with the emphasis `core`, named in the proof plan. A proof of eight or more steps may have two.
_Avoid_: Key step, trick

**Load**:
How many units and models cite a unit as a premise. ZT computes it; a unit with a high load takes one tier more attention on the theory board.
_Avoid_: Weight, popularity

**Dependency order**:
The order of a theory's units: each unit after every unit it cites, with Folgezettel order for ties. ZT computes it (`get_model` `math.order` of a Theory Card).
_Avoid_: Logical order, prerequisite chain

**Study order**:
The order in which a learner meets a unit's Cards in Learn mode: passes (meet, why, boundary, connect, recall) of stations, each with one focus Card and at most three companions. ZT computes it (`math.study`); it changes no Location.
_Avoid_: Reading order, learning path

**Book notation table**:
The symbols of one digested book, each with its meaning and the unit that defines it: a Card titled `符号表…`, a Side successor of the book's first anchor, beside the Book term table. A proof may rest on it.
_Avoid_: Symbol list, glossary

**Card language**:
The plain-text rules Card titles and bodies follow: ASD-STE100 (Simplified Technical English), adapted for Chinese: one statement per sentence, short sentences, no semicolons, active voice, a verb for an action, one term per meaning (a model's term table), and no hedges or praise words. Formulas, Links, charts, and quotations are exempt.
_Avoid_: Style guide, tone

**Card layer rules**:
The checks on the Cards of a digest outside its models, beside the Card language: Idea Cards (I1–I6: a claim title, a size, a source line, kinded Links out and Links in, no near-duplicate title), Event Cards (E1–E5: a date, the fixed labels, an Idea Card that links it), Finding Cards (F1–F4: the fixed labels, a source line that links the book, one result per Card, an Idea Card that links it), and Links (L1–L3: a Relation kind, a reason, no repeat). `zt-check` checks them; `digest-audit.ps1` reports them.
_Avoid_: Lint, quality score

**Card-check policy**:
The severity the Card check gives each mechanically implemented rule in one archive: `block` (the write gate refuses), `advise` (the line is reported as advice), or `off` (the rule is not reported), decided separately for the human and the agent Workspace. The checker owns the rule catalog and its defaults; the archive stores only its declared `gate.<workspace>.<rule>` overrides in `metadata`. A missing override means the default; an explicit `default` removes the row and restores it.
_Avoid_: Lint settings, per-archive config file, feature switch

**Write gate**:
The one Card-check decision every authoring route makes inside its existing write transaction: it resolves the final proposed Card (text and metadata), enforces the mandatory envelope, Link, Access and Lock rules, gathers bounded context (parent and model level, the model or book term table, distinct targets, and a Term Card's role, list rows, head and Term-link targets), runs the checker's rules under the archive's Card-check policy and the legacy ratchet, and either stores the Card with its warnings or refuses with a typed `card_check` without storing anything.
_Avoid_: Pre-commit hook, second writer, gate service

**Write scope**:
The limit on which agent Cards one agent connection may change, on top of Access and Locks: the Literature scope (Literature trees only: no Topic-tree Card, no Hub Card, no Link to a Topic-tree Card) or the open scope, optionally narrowed to an allow list of Cards and the Cards the connection made. A workflow stage fixes the Write scope of the jobs it starts, and a job cannot widen it; hand work declares its own. A write outside it is refused, never stored as advice.
_Avoid_: Permission, sandbox, role

**Gate stage**:
The archive's rollout decision for the write gate, stored as `gate.stage`: `advisory` reports every quality diagnostic as advice and refuses none, while `enforce` lets a `block` policy setting refuse the write. Mandatory envelope, Link, Access and Lock invariants refuse in both stages. It is promoted deliberately by the owner, never by a timer.
_Avoid_: Feature flag, global switch

**Book term table**:
The terms of one digested book, with the words not to use for each: a Card titled `术语表…`, a Side successor of the book's first anchor. Rule R6 checks the book's Cards against it, as a model's term table checks its parts. A word not to use is another name for the same concept, never a different concept.
_Avoid_: Glossary, vocabulary

**Term Card type**:
The Card type `term`: a Card that belongs to the terminology of one text. A `term` Card has one of three roles, computed from its stored term name and its Location: Term list Card, Term Card, or Term part. Only Regular Cards can be `term` Cards.
_Avoid_: Glossary card, definition card, vocabulary card

**Term list Card**:
A Regular Card of type `term` with no term name: the Book term table of one digested book. Its body keeps the four-column table that R6 and `get_terms` read. Its immediate Side successors are its Term Cards, in table row order.
_Avoid_: Glossary, term index

**Term Card**:
A Regular Card of type `term` with a term name, filed as an immediate Side successor of a Term list Card. It states one term: its exact name, its original wording, the words not to use, a plain explanation, the book's own definition, and, for a mathematical term, the labelled hypotheses, the tagged definition with its reading, a symbol table with domains, equivalent forms with reasons, numbered derivations with a basis per step, limits, a computed example, intuition, distinctions, misreadings, and its role in the book. Its title is the exact name, and it ends with a `来源：` line naming the book. A `自动链接：否` line with its required `自动链接理由：` line records that the term must stay unlinked; absence means automatic linking is enabled.
_Avoid_: Definition card, entry

**Term part**:
A Regular Card of type `term` with the same term name as a Term Card, filed as a Direct successor of it or of another of its parts. It continues the Term Card when the derivation or the remaining sections do not fit one Card. Its title is `推导（续 k/n）：…`, it starts with its `类别：` and a `续：` line naming the head, and it inherits the head's definition and notation.
_Avoid_: Sub-term, term chain

**Term name**:
The stored term name of a Term Card or Term part: the exact spelling of the term in its Term list Card row, at most 40 characters on one line, without `[`, `]`, `@`, `|` or a backtick.
_Avoid_: Term id, keyword

**Term link**:
A Link written `[[<label>@<address>]]` that points from a word in a Card body to the Term Card of that term. Its label is the word as it stands in the sentence. A reader sees only the label.
_Avoid_: Glossary link, keyword link

**Term use**:
A Card that holds a Term link to a Term Card. The Term Card's generated `## Term uses` section lists them. A Term use reads as the `term` kind in the Link scan, assigned by its syntax and never by a relation word; it is a vocabulary reference, not a reasoning Link, so it gives no Model membership, relation, or neighbour, no Idea/Event/Finding reasoning credit, and no default graph edge. Its Card still appears, with its ordinary Links, and the general Link readers (Broken links, Term uses, Lock pins) see it.
_Avoid_: Backlink (that is a Reverse link), occurrence

**Cited Card type**:
The Card type `cited`: a Card of the cited literature of one book. A `cited` Card is a Cited list Card or a Cited Card, computed from its placement and never stored. Only Regular Cards can be `cited` Cards.
_Avoid_: Reference Card, bibliography entry

**Cited list Card**:
A Regular Card of type `cited` whose parent is not a `cited` Card: the table of the works in one digested book's reference list (`参考文献：《…》引用的 N 篇文献`), with the columns `编号`, `文献`, `年份`, `引用处`, `关系`. Its immediate Side successors of type `cited` are its Cited Cards, in table row order.
_Avoid_: Bibliography, reference list Card

**Cited Card**:
A Regular Card of type `cited` filed as an immediate Side successor of a Cited list Card. It states one work of the book's reference list: its `文献：` line, where the book uses it (`引用处`), the relation words (`关系`), why the book cites it, its role in the book's research and the relationship between the book and the work. Its source line names its list row (`来源：[[book]] 参考文献第 n 条`); the n-th Side successor states row n.
_Avoid_: Reference Card, citation note

**Term edge**:
A graph edge drawn from a Card to a Term Card it reaches with a Term use. The Map, the Table and the Constellation leave it out unless the reader turns the Term uses switch on.
_Avoid_: Term link (the stored macro), keyword edge

**Term rule**:
One of the T1–T10 checks on a Term Card's authored template: known ordered head lines and sections, title/name/row identity, the mathematical content a math head needs, symbol-table coverage, numbered derivation steps with bases and a result, no unexpanded skipped step, Term-link target and label agreement, one head per row, the measured prose size, and balanced formulas. The checker owns the rules; a rendered draft and a stored Card go through the same evaluator.
_Avoid_: Term lint, glossary check

**Structure Card**:
The Card that orders one book's argument: a Side successor of its first anchor whose title is the book's thesis and whose body starts with `本卡是《…》的结构卡`. It lists the parts in reading order, the book's models, and its Event Cards.
_Avoid_: Hub Card (a hub is a way into a subject, not the argument of one text), outline

**Topic title rule**:
The server's refusal of a new agent Topic whose title another agent Topic already has, compared without whitespace, punctuation and case (`topic_exists`, naming that Topic). It holds for every agent connection and runs under the edit lock, so parallel runs never make the same Topic twice. The owner may also refuse near titles with `scope.topic_similarity`. It replaced the zt helper's `-TopicGate`; a judgement of meaning stays with the concept gate of idea-grow.
_Avoid_: Topic gate, dedup, Topic lock

**Hub Card**:
A Regular Card of type `hub`: a way into one subject. Its body lists, under `##` group headings, one list item per member: a Link to a Card or a lower Hub Card, then what that Card adds. It states no claim of its own, and a Link from it never takes a Model part into a model. ZT reports each hub's members, upper and lower hubs, and faults (`get_hub`), and the hubs the policy requires but a Workspace lacks (`list_hubs`); it never enforces them.
_Avoid_: Index card, overview card, map of content, structure Card (a structure Card orders an argument for one text)

**Hub level**:
How wide a hub's subject is, stored on the Hub Card (never on another Card): `line` (one line of thought: filed as a Side successor of the Card where the line starts), `topic` (one Topic tree: a Side successor of `<n>/1`, linked from the Topic body), `field` (several Topic trees: filed under the Register), or `register` (the Workspace). A hub lists only hubs of a lower level.
_Avoid_: Hub depth, tier, rank

**Hub range**:
The Cards a hub is responsible for: the subtree of a line hub's anchor, the tree of a topic hub, the trees of a field hub's Topics, or the Workspace for the Register. A Card of the range that no hub reaches, directly or through a Card above it, is reported as unreached.
_Avoid_: Hub scope, hub folder

**Register**:
The one hub of level `register` in a Workspace, the first Card of the Topic `索引`. Its `词条` section holds one key term per item with Links to one to three Cards that carry the term's substance (a definition or statement, a whole Model Card, or a standalone Topic claim); scope stays in the term label and the explanation in those Cards. Two accepted spellings of one term are two items with the same Links. It also lists every field hub, which is filed under it, and every topic hub in no field. A register with at most 120 term items keeps its rows itself; a larger one moves them into **Register parts** that it declares under `词条分册`. There is no other store of concepts or aliases.
_Avoid_: Index, keyword list, concept database, home note

**Register part**:
An ordinary Idea Card that holds the register's term rows, filed as an immediate Side successor of the register and declared by the root's `词条分册` section as one item, `- [[<address>]] A–F`: the address and the accepted pinyin-initial range it groups. Its body has its own `## 词条` section with the same row grammar, so it is a navigation Card, never another register and never a part of a part. Its identity is that declaration plus its place, so no field or marker marks it. A part left behind when the rows stay on the root, and a Card that is not an immediate Side successor, are reported rather than accepted. A rebuild keeps a part's address (reused by its label, then by its position), updates its rows and label in place, allocates a new Side successor only for a genuinely new part, and leaves a part it no longer needs declared and empty until a separate deletion plan.
_Avoid_: Sub-register, index page, keyword sheet, hub part

**Register entry**:
The derived reading of one register term: the term, its one to three target Cards with their bounded explanatory prose, and the register Card and line it was written on, with the declared part when it lives in one. A row an earlier equivalent row already serves is counted once and named as a duplicate; the same label with other destinations stays two entries and is an ambiguity fault. The entry view also names the archive revision it was read at, and, for one named Card, the accepted terms that Card carries: the rows that name it and the terms its own substantive title or prose states. It is disposable derived data, never a stored concept id; a moved target keeps working through the ordinary Link rewrite.
_Avoid_: Concept record, keyword, term row (that is the written item)

**Entry-first search**:
The read-only ranking of one query over one Card read (MCP `search_cards mode: entry`, GUI `/api/search mode=entry`). The order is lexicographic: an exact address, a matching register term and its entry Cards, a matching hub member line and the Card it opens, a matching model head, a matching Card title, then a matching authored body. Inside a tier, exact matches precede prefixes and partial matches, the current lexical score orders the rest, and natural address order breaks the final tie. Each row names its role (`entry`, `member`, or `hit`), its rank tier, the term or line evidence, an explanation, and the navigation Card it came from; a term is never a Card, so a target appears once at its highest tier. A **restatement row** folds only demonstrated restatements: an accepted `## 同述入口` entry with the substantive Card it names, or two Idea Cards whose exact statement fingerprints are equal. It names the canonical substantive Card, reports the rows it folds (`+N`) and every member with its role, and is placed after the filters and before the page limit, so a hidden member is neither lost nor counted twice. A similarity, a shared formula, a proposed merge, or a changed sign, value, variable, negation, assumption or scope never folds, and a Model part, Event Card or Finding Card never folds on an equal body, because its facet, labels or source are part of its meaning. It starts no model, writes nothing, and walks no Link. A missing register is reported, not substituted, and an omitted mode keeps the existing plain search.
_Avoid_: Semantic search, relevance score, concept result, alias lookup, merge

**Insert**:
Putting a new Card in the place of an existing Regular Card: that Card and its subtree move down one place and it becomes the new Card's Direct successor (`X/2` becomes `X/3`; before `P|a`, the old `P|a` becomes `P|a|1`). A move may also take another Card's place (`before`), and may move a Card **alone**, without its successors, while its Direct successors move up to close the gap. Each renumbers Cards, shows every renamed address first, and rewrites every Link, so no reference breaks.
_Avoid_: Splice, shift

**Span**:
A run of consecutive Direct successors on one chain, from a first Card through a last Card, each with its Side successors. A span moves or is deleted as one: the Cards after it on its chain move up to close the gap, and its Side branches stay with the Cards they branch from. Indent makes a span the last Side branch of the Card before it; outdent takes a span that starts a Side branch out to right after the branch's parent. The span of one Card is that Card with its Side successors, without its later Direct successors.
_Avoid_: Range, slice, block (a model board block is something else)

**Bridge**:
A semantic Link between substantive Cards attributed to different books, or between a book's Card and a human or unattributed Card. It uses an existing Relation kind and explains the relationship. Book attribution is inferred from source Links; it is not stored ownership. Filing and source-reference Links alone do not count as semantic Bridges.
_Avoid_: External edge, cross-link

**Bridge proposal**:
An exact proposed Bridge sentence in an immutable local review report. Its id (`b001`, `b002`, …: the letter b and three digits) is meaningful only together with that report's `report_id`. A candidate is an endpoint offered to the judge; it is not yet a proposal or an existing Link.
_Avoid_: Pending Link, approval token, suggestion

**Bridge report**:
The local, content-identified review of one frozen Bridge plan: endpoint snapshots, exact proposals, limits, missing work, and a rendered view of apply outcomes. Discovery changes no Card. Explicit new-carrier and earlier-carrier selections are separate.
_Avoid_: Latest suggestions, graph store

**Carrier**:
The agent Card whose body receives an accepted Bridge sentence. The target is the Card named by its Link. A human Card can be a target but never a carrier. A Bridge cannot take a Model part into a Model Card; an earlier carrier is permitted only for an accepted dependency on a new mathematical unit head.
_Avoid_: Writable endpoint, source when direction is ambiguous
