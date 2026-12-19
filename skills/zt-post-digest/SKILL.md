---
name: zt-post-digest
description: "Run or plan the 2-stage post-digest sequence of one ZET economics book after its digest finishes, given its citation key: (1) zt-literature-organize on the whole Literature tree, then (2) zt-model-illustrate on formal Model Cards only so diagrams lock onto final addresses (docs/formal-models-proposal.md §9), with backups, lock checks, stage gates, term-relink convergence, and a report in docs/model-passes/<key>.md. Use when the user says a digest is finished and asks what comes next, asks to run, plan, order, or report the post-digest passes of a book, or names zt-literature-organize and zt-model-illustrate together."
---

# The post-digest sequence of one book

Owner: Xingtong Chen

Input: a book's **citation key** (for example `goldsmithpinkham2020bartik`), written `<key>` below. Output: the book's Literature tree aligned to its source order and its formal models illustrated on final addresses. This skill fixes the **order** and **gates** of the two post-digest stages; each stage's own skill holds its method. Load the stage's skill before you run the stage, and follow it.

Do not reorder the two stages, skip an applicable stage without its gate, or run Stage 2 on non-formal models, unless the user explicitly says so.

## Why this order

- **Stage 1 (`zt-literature-organize`) first.** Aligns the top line to the source's own divisions, nests subdivisions, settles crossers, writes summary leads, and ensures `术语表` then `参考文献` sit at the tail of the top line.
- **Stage 2 (`zt-model-illustrate`) second, formal models only.** Runs after Literature organize so every diagram, module `head`, and `data-zt` click target locks onto final Card addresses (`docs/formal-models-proposal.md` §9).

## Before the first writing stage

1. **The digest is finished.** `D:\zt-digest\<key>\run-report.json` has `completeness.complete: true`, or every gap it lists is understood and written down. A run still running, or a gap that is a missing digest write, stops the sequence.
2. **The live box only on the user's request.** Otherwise copy the box and run there (own `ZT_CONFIG_DIR`, own `ZT_GUI_PORT`, and `zt-box.txt` beside the copied staging folder).
3. **Back up** before each stage that writes: `zt-digest backup -Out D:\zt\backups\zt-before-<key>-<stage>.sqlite3` (runs `VACUUM INTO` + `PRAGMA integrity_check`; the legacy `node:sqlite` one-liner in `zt-model-illustrate` remains valid).
4. **Locks are the owner's.** A `card_locked` error (exit `2`) stops the stage. Report it and wait. Check the Lock again before Stage 2: the owner can relock between stages.
5. **One writer on the book.** Do not run this sequence while a digest, a mode run, or another session writes the same book.
6. **Identify formal models.** List the book's Model Cards and read each head's level with `get_model` (`formal`, `concept`, or `empirical`). Only `formal` Model Cards take Stage 2.

## The 2 stages

| # | Stage | Skill | Applies to | Gate before continuing / finishing |
|---|---|---|---|---|
| 1 | Literature organize | `zt-literature-organize` (`E:\zet\skills\zt-literature-organize\SKILL.md`) | the whole Literature tree of `<key>` | `zt-check --tree <key> [--snapshot <file>]` (or `scripts/check.mjs`) clean: top line follows the source's top divisions; `术语表`, then `参考文献`, at the tail; no crosser left; `list_broken_links` empty |
| 2 | Illustrate | `zt-model-illustrate` (`C:\Users\chenx\.claude\skills\zt-model-illustrate\SKILL.md`) | **formal** Model Cards only *(skip Stage 2 if the book has no formal models)* | `zt-check --model <head> --charts` clean + `node scripts/verify.mjs --model <head>` clean in light and dark (renders verified, lint 0, every owned setting/assumption has figure + **直觉**, every owned 定义 has **直觉**; every x/y chart on formal d3 axes, lint `axis-label` and `axis-form`) |

**Order inside Stage 2.** Illustrate formal models one by one in the order of the book.

**Relink Terms after every writing stage:** after Stage 1 (and again after Stage 2 when Stage 2 runs), run `zt-digest term-link -Step relink -CitationKey <key>` (passing `-Staging D:\zt-digest\<key>` in a copied box), then verify convergence with `-PlanOnly`: `cards_changed == 0`, `complete == true`, and `cards_refused == 0`.

## Not in this sequence

- **`zt-term-sync`** (equivalent Terms across books) and **`zt-idea-grow`** (Topic trees, hubs, the register) stay decoupled and run only when the user asks.
- **Standalone / legacy model repair skills** (`zt-model-fold`, `zt-model-settings`, `zt-model-restructure`, `zt-model-import`, `zt-evidence-dialogue`) are outside this 2-stage post-digest sequence and run only when explicitly requested.

## Record

Write `E:\zet\docs\model-passes\<key>.md` (`Owner: Xingtong Chen`): record the date, backup path(s), Stage 1 organize decisions (top line, crossers settled, summary leads) and `zt-check --tree` gate result, Stage 2 formal heads illustrated (charts rendered and light/dark `verify.mjs` + `zt-check --charts` results, or `N/A — no formal models`), and final `term-link -PlanOnly` convergence. Commit it with the stage, by pathspec.

## Report the plan without running it

When the user asks only for the post-digest plan of a book, run nothing that writes. Read `run-report.json`, check Locks, and list the book's Model Cards and their levels (`get_model`). Then report:
1. **Stage 1 (`zt-literature-organize`):** applies to `<key>`, with its gate,
2. **Stage 2 (`zt-model-illustrate`):** exact `formal` Model Card heads in book order (or `N/A` if none), with its gate,
3. Any open prerequisite issue (incomplete digest, active Lock, or missing run report).
