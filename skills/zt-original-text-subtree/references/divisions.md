# divisions.json

Owner: Xingtong Chen

The book's top divisions in source order. Line numbers are those of the bilingual Markdown (`headings.txt` shows them). `plan.mjs` reads it.

```json
{
  "title": { "en": "OXYRHYNCHUS: A CITY AND ITS TEXTS", "zh": "奥克西林库斯：一座城市及其文献" },
  "titlePageEnd": 105,
  "divisions": [
    { "key": "front", "kind": "front", "from": 1, "to": 942, "label": "前", "title": "卷首：书名页、前言、目录、插图与表格目录", "main": "bowman2007oxyrhynchus/1" },
    { "key": "part1", "kind": "part", "from": 943, "to": 952, "label": "第一部分", "en": "CITY AND EXCAVATION", "zh": "城市与发掘" },
    { "key": "c1", "kind": "chapter", "n": 1, "from": 953, "to": 1416, "main": "bowman2007oxyrhynchus/2" },
    { "key": "part3", "kind": "part", "from": 0, "to": -1, "label": "第三部分", "en": "LITERATURE, ART, AND SCIENCE", "zh": "文学、艺术与科学" },
    { "key": "ix1", "kind": "index", "from": 13826, "to": 16027, "label": "索引一" },
    { "key": "plates", "kind": "plates", "from": 18226, "to": 1000000000, "label": "图版", "main": "bowman2007oxyrhynchus/31" }
  ]
}
```

The full bowman file is `D:\zt-digest\bowman2007oxyrhynchus\subtree-original\divisions.json`. Every built book's file lies at `D:\zt-digest\<key>\subtree-original\divisions.json`. The table names the book to copy from for each kind of layout.

| Layout | Book |
|---|---|
| Parts, page-local footnote marks, plates | `bowman2007oxyrhynchus` |
| Numbered footnote lines, introduction, conclusion and appendices as `back` | `hickey2012wine` |
| An `inset` plates division, a `notes` division | `malleson2019fayum` |
| Chapters with no Parts | `sylla2018hamilton` |
| Marks in four forms, a chapter whose first page the source lost, a glossary | `rowlandson1996landowners` |
| Drop caps, a back `notes` division with a section for each chapter, genealogy tables | `hoyland2015path` |
| Notes at the end of each chapter (`notesHeading`), a map list | `kennedy2001armies` |
| An edited volume: author lines, numbered note lines without a period | `borrut2016christians` |
| Books of short chapters with numbers in their titles, prefaces | `machiavelli1883discourses` |
| An edited volume whose chapters print author and affiliation, untranslated reprints of note pages | `donner2026industry` |
| A monograph whose chapters reprint their note blocks, an index of sub-entries | `ugolini2017evolution` |
| Parts with their own introductions (`n: 0` chapters), titles broken over two headings, a glossary and two indexes | `morony2005iraq` |
| An edited volume in Parts with a lettered sub-part, subtitles, notes printed two to a line | `kennedy2025land` |
| A `notes` division with a section per chapter, escaped note periods, lettered appendices, two indexes | `donner1981conquests` |
| Parts of chapters and short "More to know" pieces (`numberLine`), a chapter with a subtitle (`authorLines`), loose numbered notes | `scheiner2022baghdad` |
| An Oxford Scholarship Online export: a running header above every chapter (`chapterHeader`), bracketed notes `(12)` under `Notes:`, an edition of 38 texts as `n: 0` chapters, five indexes | `sijpesteijn2013shaping` |
| An appendix of 93 student dossiers as a `part` of `n: 0` chapters (each dossier's letters are its sections), notes inline | `cribiore2007libanius` |
| Parts, one of them with no heading in the text (`from: 0`), a numbered conclusion after the last Part as `back` with a `title`, notes glued under paragraphs | `meredith2026craftworkers` |
| A whole-book `notes` division with a section per chapter, HTML `<sup>` marks in a table, reprinted note runs | `becker2006fear` |

## Book settings

- `title`: the book's title in both languages. It appears on the title-page Card and the front matter Card.
- `titlePageEnd`: the last line of the title page (the lines before the preface). Those blocks become one Card `前·0 书名页`. Use 0 when there is none.
- `numberedNotes` (optional): the book prints its footnotes as numbered lines after the paragraph whose text carries the mark. Each such line whose mark a paragraph of the same page carries becomes that paragraph's note. Leave it out when numbered lines are lists, or endnotes without marks.
  - `true`: a note line has a period (`1. ODB, s.v. "Apion."`).
  - `"loose"`: the period may be missing (`12 Bonneau, Le Fisc, 92.`).
  - `"bare"`: as `"loose"`, and digits that the OCR glued to a word (`the canal12`) also count as marks. Use it only when many marks have this form, because a number in the text can then pass for a mark.
- `notesHeading` (optional, for example `"Notes"`): each chapter ends on a heading with this English text, and the numbered lines after it are that chapter's notes. Each note goes to the paragraph or heading of the chapter that carries its mark.
- `dropCaps` (optional, `true`): the book opens chapters on a decorative initial (an image under 16 KB between the heading and a paragraph of 200 or more characters). When the paragraph lost its first letter (`fter the battle`), the image is glued in front of the text. Otherwise it is left out as an ornament.
- `authorLine` (optional, `true`): an edited volume prints the author's name and place under each chapter title. The first paragraph under 160 characters after the title goes into the chapter Card. A name the source left untranslated takes one more short line (the affiliation), and short untranslated lines right after the author line (a subtitle paragraph, then the name) are taken too, up to four in all. Check that no chapter opens on a short paragraph of text.
- `chapterHeader` (optional, the header's English text): the source repeats a running header at the head of every chapter (an online export prints the book title, its Chinese, the author, the print date, the ISBN and the DOI). Every block from that heading up to the next heading becomes the chain's first Card, `<label>·0 页眉：<header>`, so the chapter's own title heading is read as the title. Runs of hyphens compare as one (`Mid--Eighth` is `Mid-Eighth`).
- `numberInTitle` (optional, `true`): the chapter headings name their own numbers (`CHAPTER IX.—That to give…`), so the chapter Card gets no separate bold number line. A heading broken into a paragraph and a heading (`CHAPTER IX.—That to give new Institutions to a State` / `# must be the work of one Man.`) is read as one title.

## Division fields

- `key`: unique and stable. A plan node carries it as `division`.
- `kind`, one of:
  - `front`: front matter. It always comes first and needs `title` (the Card title).
  - `part`: a Part. Its chapters become its Side successors. A Part whose heading the source lacks (only the contents names it) has `from: 0, to: -1`, with `en`/`zh` taken from the contents. With `verbatim: true`, the Part Card holds its source blocks as they stand (a half-title page `DISCOURSES` / `BOOK I.`), and `label` is its Card title.
  - `chapter`: needs `n`, its number. The chapter Card is read from the chapter's own first headings (English title, Chinese title), a bare number line before them (`4`), and the author lines after them. A chapter without a number in the book (a preface between chapters) takes `n: 0` and a `title`.
  - `back`: an introduction, conclusion, appendix, bibliography or other matter with prose and no chapter number. It needs a Chinese `label` (`导论`, `附录 A`). A `title` replaces the Card title, for a numbered chapter that must stand after the last Part (`第 12 章 结语`). Its head takes its own heading and the translation; later headings open its sections. A heading `APPENDIX 1` followed by its title heading counts as one heading.
  - `index`: an index. Entries are grouped 40 to a Card. Give a `label` such as `索引一`.
  - `plates`: a plates section. Figures form its chain. A numbered line right after an image (`2. Google Earth image of Lahun area.`) is its caption.
  - `notes`: endnotes gathered at the back. Give `sections`, a map from each section heading's English text to the division whose paragraphs carry its marks (`{"Chapter 1": "c1", "Timeline": "front"}`). Each note becomes a Side successor of the paragraph or heading that carries its mark; a note whose mark is not found stays under its section. Use `back` instead when the text lost its marks.
- `from`, `to`: the division's first and last line. Ranges are contiguous and cover the whole file. The last `to` may be 1000000000.
- `main`: the Literature Card that leads this division (from `top-line.txt` or the root's index list). That Card gets the division's head Card as its source, and `link.mjs` uses it to keep text matches inside the division. Leave it out where the Literature tree has no such Card.
- `inset` (optional, `true`): the division is bound inside another one, for example colour plates printed in the middle of chapter 4. Its range lies inside the other division's range, and it comes right after that division in the list. A block belongs to the narrowest division that holds it, so the chapter's chain runs on across the inset, and the inset stands on the top line after the chapter.
- Chapter Card overrides (optional):
  - `title`: the Card title, in place of `第 N 章 <Chinese title>`.
  - `label`: the prefix of the paragraph numbers, in place of `n` (`"I.9"` gives `I.9·1`). Use it where chapter numbers restart in each book or part.
  - `en`, `zh`: the titles to use when the source prints none, for example when the source lost the chapter's first page. Take them from the Literature tree and say so in `note`.
  - `note`: an editor's line added to the chapter Card, for a fault of the source (`（原书此章的首页在中英对照文档中缺失……）`).
  - `titleHeadings`: the number of English title headings (default 1). Use 2 when the source breaks a title or prints a subtitle as a second heading (`ADMINISTRATIVE THEORY` / `AND PRACTICE`; `Power and Money on the Ḥajj` / `Connections between…`).
  - `numberLine` (`true`): the division's number is printed as a plain line above the title heading (`MORE-TO-KNOW IV`). That line goes into the chapter Card as its bold number line.
  - `authorLines` (a number): exactly that many paragraphs after the title form the author block (a subtitle `An Overview` / `概览`, then the author). The automatic `authorLine` rules are skipped for the division. Use it where a short subtitle would otherwise be read as the author and the real author left in the text.
  - `subtitle` (`true`): the last title heading is a subtitle, joined to the title with a colon (`: ` and `：`) in place of a space.
  - A `title` override drops the bold number line only when the English title itself opens on the number; otherwise the number stays (`**12**` above `Introduction: Trade in…`).
- A sub-part that the source prints between chapters (`B. ECONOMIC INITIATIVES FROM RELIGIOUS COMMUNITIES`) or a Part's own introduction is a `chapter` with `n: 0`, a `title` and a `label` (`II.B`, `II·导言`).
- `imgCaption` (optional, `true`): any paragraph right after an image is its caption (tables printed as images, such as genealogies).
- `numberedCaptions` (optional, book setting, `true`): figure captions are a bare number and a capital (`2 Plan of Sagalassos…`). Such a paragraph after an image, or after a table printed inside a figure, is that figure's caption, and its number finds the paragraph that cites `(Figure 2)`. Labels `Diagram I` / `Diagram II` after images are image labels (murphy2025pottery).
- `chainFigures` (optional, `true`): the division's captioned figures form its chain as on a plates division (a list of maps in the front matter).
- `noJoin` (optional, `true`): no page-split joins. Use it for a glossary or list whose entries end without a full stop, which would otherwise be joined into the next entry.

## What plan.mjs does by itself

- A note mark is found in five forms: `$^{12}$`, an HTML `<sup>12</sup>` (in tables), `^12^`, a Unicode superscript (`¹²`), and, under `numberedNotes: "bare"`, digits glued to a word. A `*` note under a chapter title whose Card ends on `\*` is that chapter's author note (a bold `**…**` line does not count); otherwise a `*` note goes to the last table that holds a `*`. A table caption is found in any case (`TABLE 1`). A superscript right after a unit (`6.74 m²`, `2 km²`) is no note mark.
- A run of numbered note lines printed in English first and then in Chinese is paired by number. Several notes printed in one block with no blank line between them (`12 …` / `13 …`) become one Card each.
- Notes the OCR glued under a paragraph's last lines (no blank line between them) are cut off the paragraph (`parse.mjs`), and the glued Chinese paragraph goes up beside the English one, so both runs of notes pair by number. A glued head that is the run's previous note printed bare (`52 Quibusdam…` before `$^{53}$`) is a note. A note line in Latin letters that carries Chinese punctuation (`*Asterius Amas. Or.* 3 (PG 40.209)。`) is the Chinese twin. A line of body text glued after a run of notes (no mark opens it, it opens on a capital or a Chinese character, and it carries a later note's mark) is cut off as a paragraph, and it pairs with its glued translation after the Chinese notes.
- A numbered verse (half-lines set apart by spaces, or short indented lines) is not a note.
- An unnumbered block in a notes zone that continues a cut note (it begins lowercase, or the note does not end a sentence) is joined to that note.
- A note number is read with a markdown-escaped period (`27\. On Usāma`) and on an indented line (`   2 The reason…`). In a notes zone it is also read in brackets, `(12)`, `（12）` and `$^{(12)}$`, with or without a space after the bracket. A bracketed number may skip ahead of the last note (a run of notes the source lost); a plain number may not, because a plain number can open a line of text.
- A Chinese note block that the parser could not pair with its English block (the two halves break at different lines) is cut by number, and each Chinese note goes to the English note of its number in the same notes section that has no Chinese yet.
- A numbered note line whose text opens in Chinese (`97 见 Burton, Qurʾānic Exegesis, 46.`) is the Chinese twin of its note, not an English line.
- A note waits up to two paragraphs for the paragraph that carries its mark.
- A heading printed twice in a row with the same text (a name the translation keeps: `3.2.2 Nājid b. Muslim`) is one heading and its twin, not two sections.
- Two notes printed on one line (`$^{26}$ Spufford… 137. $^{27}$ Spufford… 251.`) are cut at the next mark, unless that number opens a line of its own in the division: then the mark sits in body text the OCR glued to the note, and the note stays whole.
- A numbered note line printed before the paragraph that carries its mark (one of the next two paragraphs, across a heading) goes to that paragraph, unless the same number is printed again soon after it (a numbered verse line).
- A reprinted note (the source prints a page's notes twice) goes to the host of its first print when no paragraph of its own page carries the mark.
- Chinese note lines that no English line of their block has (a reprint whose translation runs a note ahead) go to the nearest note of that number with no Chinese. Those left over stay as a Chinese-only Card in place. In a notes division, a Chinese note whose English the source lost stands as the note itself.
- A figure goes to the paragraph that cites it, even when that paragraph comes after the figure (up to three paragraphs on), or to a heading that cites it (`The Coast (Map 2.1)`).

## Traps

- The first headings of a book are usually its contents page: chapter titles with page numbers. The division starts at the heading that opens the chapter's text, far below. `source.mjs`'s draft falls into this trap, so check every `from`.
- An edited volume puts a chapter number heading (`1`) and an ornament before the title. Start `from` at the number heading. Ornaments (`∵`, `~`, a bare Roman numeral) are skipped.
- One English heading followed by its Chinese translation counts as one heading. The Chinese one closes a chapter's title block.
- A heading like `Chapter I` or `第 2 章` is a chapter number: the title is the heading after it. The Card title drops a number the title already holds (`第 1 章　景观` gives `第 1 章 景观`; a bare `2 二元对立之外…` gives `第 2 章 二元对立之外…`).
- Images under 2,000 bytes are ornaments (a flourish under a heading) and are left out. An image on a line with text is a glyph in the text and stays there. An image that no caption claims before the next heading becomes a figure beside the paragraph it follows.
- A source can print a page twice (two translations of one page) or lose a page. The copy keeps what the source holds, in source order. Report a lost page and a missing run of notes as faults of the source, and write a chapter's lost title into `en`/`zh` and `note`.
- `plan.mjs` warns `unplaced` for any source block that no Card holds. A non-zero count usually means a range gap or overlap.

## Checks before the write

`plan.mjs` prints `notesWhoseHostShowsNoMark`: notes hung on a Card whose text shows no mark for them. Read each one. Then count the notes of each chapter against its highest note number. A gap is either a fault of the source (notes or marks absent from the bilingual document) or a rule the book needs. Look up three missing numbers in the source before you decide which.
