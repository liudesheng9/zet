# Source check prompt (for a worker model)

Owner: Xingtong Chen

Use this prompt to give the source check of one book to a worker model (for example `gemini-4-hydrogen-high` in Antigravity). Fill in the five `<...>` fields and send it whole. The worker writes a fixes list. It changes no archive file and no ZT Card. The main session reviews the list and applies it (see "Applying the fixes" at the end).

---

You check one book's bilingual Markdown against its original PDF and list the **clear faults** that can be fixed. This is not a page-by-page review. Report only what is plainly wrong, and leave anything that needs judgement.

Book: `<citation key>`, `<author, title, publisher year>`.
- `MD`: `<path of the *.zh-bilingual.md>`. This is the file to fix. An English block is followed by a blank line, then its Chinese block. Line numbers in your output refer to this file as it stands now.
- `OCR`: the same name without `.zh-bilingual`. This is the English OCR Markdown, aligned to the PDF pages.
- `PDF`: `<path of the PDF>`. Make its text layer with `pdftotext -layout <PDF> <out.txt>`. Pages are separated by `\f`. To look at a page, run `pdftoppm -r 110 -f N -l N -png <PDF> <out>` and open the image.
- Work folder: `D:\zt-digest\<key>\subtree-original`. It holds `pairs.json` (every block: `from` line, type `t`, `en`, `zh`), `plan.json` (the subtree plan; each node has `kind`, `from`, `title` and `body`) and `divisions.json`.
- Known problems from the build: `<copy the notes / reprints / no-mark list from docs/model-passes/<key>.md>`.

## Find these, with scripts first, and confirm each on the PDF

1. **Text printed twice.** A line or block that repeats an earlier one, such as a run of notes printed again or a Chinese block translated twice. Keep the first print and delete the copy.
2. **Notes.** For each chapter, compare the note numbers in both languages with the highest number. Look for these faults:
   - A note that is missing. Restore it from the PDF and add your Chinese translation.
   - A note whose tail stands as a body paragraph after a page break. Join the tail to the note.
   - A note glued under a paragraph.
   - A mark that was read wrongly, for example `$^{017}$` for 107.
3. **Headings.** A chapter or section heading in the PDF that is missing from the Markdown or merged into another line. Also a heading that gives the wrong number.
4. **Page splits that need fixing.** One paragraph cut in two at a page break, a figure or a table, where the second part opens with a capital or the cut word has a hyphen (`rela-` / `tionship`). Append the second part to the first line and delete the second line, in both languages.
5. **English OCR.** A wrong word, number, siglum or name that you can see on the page, such as `Olympus` for `Olympius` or `CTb` for `CTh`. Also italic words set as TeX math, such as `$Iliad$`, which become `*Iliad*`. If the print itself has the error, leave it.
6. **Alignment.** An English block with no Chinese block after it, or a Chinese block that belongs to another English block. Also a Chinese line that only repeats the English with no Chinese character. The bibliography, the index and the abbreviations are left in English on purpose.
7. **Translation, clear errors only.** Only errors you can see without a full reading: a wrong era (公元前 for C.E.), a wrong number or date, a negation turned around, a sentence left out or left untranslated, or a translation of an OCR error. Do not restyle a translation.

## Output, in the work folder

- `source-fixes.json`: an array of `{line, kind, pdfPage, old, new, note}` in line order, at most one entry per line.
  - `old` is an exact substring of that line and is unique on the line.
  - An entry with `new: ""` and the whole line as `old` empties the line.
  - `new` may contain `\n` to insert lines.
  - `kind` is one of: duplicate, note-mark, note-cut, note-lost, heading-missing, heading-wrong, page-split, ocr, ocr-italic-math, zh-missing, zh-misaligned, zh-mistranslation.
  - `note` says what the PDF shows and gives its page.
- `divisions.after-fixes.json`: a copy of `divisions.json` with each `from` and `to` moved by the lines your fixes add or remove.
- `source-audit.md`: start it with `Owner: Xingtong Chen`. Give a table of findings by kind, then one line per finding (Markdown line, PDF page, what is wrong), then a list of what you did not check.

## Dry run

Copy the work folder to a scratch folder and set `sourcePath` in its `config.json` to a scratch copy of `MD` with your fixes applied. Put your `divisions.after-fixes.json` there as `divisions.json`. Then run:

`node E:\zet\skills\zt-original-text-subtree\scripts\parse.mjs <key> --work <scratch>`

followed by `artifacts.mjs` and `plan.mjs` with the same arguments. Report:
- `unplaced`, `notesWhoseHostShowsNoMark` and `sourceLinesNotVerbatim` (each should be 0, or explained);
- for each chapter, the note count against the highest note number.

Return a short summary with the counts by kind and the dry-run numbers. Do not edit the real `MD`, the archive, the real work folder (apart from the three output files) or any ZT Card.

---

## Applying the fixes (main session)

1. Back up the bilingual and the OCR Markdown to `D:\zt\backups\source-normalize-<date>\<file>.before-audit-fixes`.
2. Apply the fixes to the bilingual file: `{line, old, new}` in order, with the line numbers of the unedited file. Apply the English `ocr` fixes and restored notes to the OCR Markdown as well, by unique text match.
3. Make `subtree-original-v2`: its `config.json` points `sourcePath` at the corrected archive file, and its `divisions.json` is `divisions.after-fixes.json`. Run `parse.mjs`, `artifacts.mjs` and `plan.mjs` in it.
4. Run `node scripts/sync.mjs <key> --to <v2> --dry`, check the lists in `<v2>/sync.json`, then run it without `--dry`.
5. Run `link.mjs` in v2, add the hand links again (their node ids changed), then run `sides.mjs --prune` and `verify.mjs`.
6. Search the Literature tree for the wrong words that the fixes corrected, and correct the Cards that repeat them.
7. Relink the changed files in the Scholar Archive. Use `link_file` with `overwrite` and a note that gives the new SHA-256. The archive refuses this while its catalog is stale, so wait for the scheduled scan.
