---
name: zt-original-text-subtree
description: "Build the original-text subtree of one ZET Literature tree: a verbatim English/Chinese copy of the book's bilingual Markdown as an attached Connection subtree <key>~k (one paragraph per Card, footnotes and cited figures as the paragraph's Side successors, tables whole), and give every Literature Card the original-text Cards it was written from as its Side successors. Use when the user wants a book's original text, source paragraphs or bilingual copy beside its Literature tree, asks for an original-text subtree, or wants the bowman2007oxyrhynchus~1 layout on another book; give it a citation key."
---

# Original-text subtree of a Literature tree

Input: a Literature tree's **citation key**. Output, matching `bowman2007oxyrhynchus~1` (the owner's model; see `bowman2007oxyrhynchus/11|a|5`):

- `<key>~k` 原文（中英对照）, a **copy**, not a digest: every block of the source stands in it verbatim.
- Every Literature Card that reads the text holds its source paragraphs as **Side successors**. These are extra coordinates of the subtree Cards, never copies and never Links, so one paragraph can stand under several Literature Cards.

The scripts do all mechanical work. Your judgement goes into one file, `divisions.json` (step 2), and into reading the reports.

## The layout (owner's settings, 2026-12-11)

- **Top line**: the book's own top divisions in source order: front matter, Parts (or chapters when the book has no Parts), indexes, plates, back matter.
- **Chapters** are Side successors of their Part. A chapter's Card holds its number, English title, Chinese title and authors.
- **Paragraphs**: one paragraph per Card, English then Chinese, unchanged. A chapter's opening paragraphs form its first Side branch, each section heading is a Side successor of the chapter, and the section's paragraphs are a Direct chain under it. Titles read `9·3 <first Chinese sentence>…` (chapter·paragraph).
- **Footnotes** are Side successors of the paragraph that carries the note's mark. Marks restart per page in many books, so the page is searched first. Footnotes printed as numbered lines (`numberedNotes`) and endnotes gathered at the back (a `notes` division) go to their paragraph the same way.
- **Insets**, such as colour plates bound inside a chapter, stand on the top line after that chapter, and the chapter's chain runs on across them.
- **Figures**, with image and both captions, are Side successors of the paragraph that cites them. On a plates division they form the chain.
- **Tables** stay whole in their place, with their caption. Lettered table notes are the table Card's Side successors.
- **Page splits**: a paragraph cut by a page break is joined back into one Card. Runs of short lines (title page, contents, index entries, 40 a Card) are one Card each.
- **Sources of Literature Cards**: from the digest's coverage records, narrowed to the paragraphs whose text clearly overlaps the Card. A division lead gets its division's head Card. A summary lead gets the section heading it summarizes. A chapter lead that retells its chapter gets the head of the division its own Side branch was read from (`branch`). A Card read from part of a long paragraph gets the paragraph that holds most of its text (`within`). Term, Cited and Hub Cards, and index Cards (the digest's structure Card, a list of Links), get none, because they are lists.

## Steps

Run every script from this skill's `scripts` folder as `node <script> <key>`. Work files go to `D:\zt-digest\<key>\subtree-original\` (override with `--work <dir>`). Every script prints a JSON summary.

1. **Source.** Run `source.mjs <key>`. It finds the `*.zh-bilingual.md` named on the Literature root and writes `config.json`, `headings.txt` (every heading with its line number), `top-line.txt` (the Literature tree's top line) and a rough `divisions.draft.json`. A book without a bilingual document stops here: report it. Then run `parse.mjs <key>` and `artifacts.mjs <key> --import`. Done when `artifacts.mjs` maps every image.
2. **Divisions.** Write `divisions.json`: every top division of the book with its first and last source line, in order, each with `main`, the Literature Card that leads it. Read `headings.txt` past the contents page to the real headings. The format and the traps are in [`references/divisions.md`](references/divisions.md). Done when `plan.mjs <key>` reports `unplaced: 0` and `sourceLinesNotVerbatim: 0` (verify.mjs's verbatim rule, run on the plan), its division and chapter counts equal the book's contents, and every note gap is explained ("Checks before the write" in the reference). Quality is in the notes: count each chapter's notes against its highest number and look up missing numbers in the source before the write, because a note filed as a paragraph stays wrong in the live subtree.
   **Source check** (owner's rule, 2026-12-14): every build checks the bilingual Markdown against the original PDF for clear faults: text printed twice, lost or cut notes, missing headings, page splits, OCR errors, Chinese blocks that are missing or misplaced, and plain mistranslations. It is not a page-by-page review. Give it to a worker model with [`references/source-audit-prompt.md`](references/source-audit-prompt.md), review its `source-fixes.json`, then correct the archive files (bilingual and OCR Markdown, after a backup) as the end of that reference says. The owner allows this without asking. Write the result into the book's report.
3. **Back up** the live archive before the first write: `node -e "const {DatabaseSync}=require('node:sqlite'); new DatabaseSync('D:/zt/zt.sqlite3',{readOnly:true}).exec(\"VACUUM INTO 'D:/zt/backups/zt.sqlite3.pre-original-<key>-<date>'\")"`.
4. **Write.** Run `write.mjs <key>`, in the background for a large book (about 0.3 s a Card). It creates `<key>~k` (purpose 原文), writes the plan in order, then sets the subtree root's text and adds a pointer line on the Literature root. It is resumable: run it again after a stop. Done when it prints `complete: true`.
5. **Link.** Run `link.mjs <key>`. Read `links-report.json`: `unlinked` lists substantive Cards with no source found, and `byText` lists the matches made by text alone. Correct a wrong match by editing `links.json` (address → plan node ids). Read every `text`, `within` and `heading` match against the Card's body, and open the Cards with the most sources: a bibliography read whole is right, a stray entry matched in another chapter is not. Done when every substantive Card has a source, or you can name why it has none.
6. **Side successors.** Run `sides.mjs <key> --dry`, then `sides.mjs <key>`. Add `--prune` when a re-link dropped a target. Needs zt ≥ 0.78.0, whose MC3 rule admits a book's own subtree Cards into its Literature tree.
7. **Verify.** Run `verify.mjs <key>`: exit 0, `sourceBlocksNotVerbatim` holding only headings that are ornaments or blocks whose `[[ ]]` was stored as `&#91;`/`&#93;`, and no faults. Then open one chapter of `<key>~k` and one Literature Card in the GUI (`http://127.0.0.1:4717`, `go <address>` in the command bar).

Report the subtree, its Card counts by kind, the number of Literature Cards with sources and of Side coordinates, the unlinked Cards, and the backup path.

## Gotchas

- The Literature root must name the bilingual document as `[…](scholar:<id>)`; `source.mjs` reads it there.
- `[[` in copied text would be read as a Link. `plan.mjs` stores it as `&#91;`, which renders the same.
- A Connection root takes only a Direct successor. The plan's first Card is therefore Direct.
- The write gate runs at stage advisory, so copied text draws R2/R3 warnings but no refusal. The warnings are expected.
- `get_card` lists only filed Side successors. A Card's original-text successors show in the GUI, in `list_coordinates`, and in `verify.mjs`.
- **A source fixed after the write**: make the new plan in a second work folder (`subtree-original-v2`, whose `config.json` points at the corrected file), then run `sync.mjs <key> --to <v2> --dry` and `sync.mjs <key> --to <v2>`. It matches old and new Cards (LCS on kind, title and body; edited and moved Cards keep their identity), then edits, creates, moves, reorders and deletes in place via bounded `apply_batch` chunks (`<=64` items / `<=900 KiB`, falling back gracefully if an older `zt` lacks Connection batch ops), and prints `wrongPlaces: 0` when every station has the new plan's parent, edge and order. `--dry` reports `estimatedWallSecondsBatched` and `estimatedWallSecondsSerial`; a pre-flight **slow-trap guard** refuses `>50` unbatched planned coordinate ops unless `--allow-slow-serial` is passed, preventing accidental multi-hour serial runs. Then run `link.mjs --work <v2>`, carry the hand links over (node ids change), and run `sides.mjs --work <v2> --prune` (which also batches `detach_coordinate` via `apply_batch`) and `verify.mjs --work <v2>`. Only the Cards that changed lose their coordinates, so this is much cheaper than a rebuild.
- **Rebuilding a written subtree** (the plan changed after the write): read every line `plan.mjs` lists as not verbatim before the first write. If you must rebuild, set every address in `links.json` to `[]` and run `sides.mjs <key> --prune` (batched via `apply_batch`, or ~20 minutes per 1,000 Side coordinates if serial on `zt <= 0.80.0`; a subtree Card that stands in the Literature tree blocks the delete); delete the tree with `delete_card` at `<key>~k` (plan, then confirm); move `state.json`, `subtree.json` and `sides-done.json` aside; run `plan.mjs`, then `write.mjs <key> --opv 2`, because the old op_keys would replay the deleted Cards. The new tree takes the next number (`~2`): repoint the Literature root's pointer line to it. Then link, reapply the hand corrections, and add the Side successors.
- `verify.mjs`'s `sourceBlocksNotVerbatim` lists Chinese note lines a plan dropped: read every one before you accept the book.
- The coverage records need the digest's run folder `D:\zt-digest\<key>` (`coverage.json`, `sections\`, `audit-cards.json`). Without it every Card falls to the text match of step 5, so read `byText` closely.
