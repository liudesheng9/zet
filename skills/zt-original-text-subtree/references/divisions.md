# divisions.json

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

The full bowman file is `D:\zt-digest\bowman2007oxyrhynchus\subtree-original\divisions.json`. Three more books show the other fields: `hickey2012wine` (`numberedNotes`, an introduction, conclusion and appendices as `back`), `malleson2019fayum` (an `inset` plates division, a `notes` division) and `sylla2018hamilton` (18 chapters, no Parts).

## Fields

- `title`: the book's title in both languages. It appears on the title-page Card and the front matter Card.
- `numberedNotes` (optional, `true`): the book prints its footnotes as numbered lines (`1. ODB, s.v. "Apion."`) after the paragraph whose text carries `$^{1}# divisions.json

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

The full bowman file is `D:\zt-digest\bowman2007oxyrhynchus\subtree-original\divisions.json`. Three more books show the other fields: `hickey2012wine` (`numberedNotes`, an introduction, conclusion and appendices as `back`), `malleson2019fayum` (an `inset` plates division, a `notes` division) and `sylla2018hamilton` (18 chapters, no Parts).

## Fields

- `title`: the book's title in both languages. It appears on the title-page Card and the front matter Card.
. Each such line whose mark a paragraph of the same page carries becomes that paragraph's note. Leave it out when numbered lines are lists or endnotes without marks.
- `titlePageEnd`: the last line of the title page (lines before the preface). Those blocks become one Card `前·0 书名页`. Use 0 when there is none.
- `key`: unique and stable. A plan node carries it as `division`.
- `kind`, one of:
  - `front`: front matter. It always comes first and needs `title` (the Card title).
  - `part`: a Part. Its chapters become its Side successors. A Part whose heading the source lacks (only the contents names it) has `from: 0, to: -1`, with `en`/`zh` taken from the contents.
  - `chapter`: needs `n`, its number. The chapter Card is read from the chapter's own first headings (English title, Chinese title) and the short author lines after them.
  - `back`: an introduction, conclusion, appendix, bibliography or other matter with prose and no chapter number. It needs a Chinese `label` (`导论`, `附录 A`). Its head takes its own heading and the translation; later headings open its sections.
  - `index`: an index. Entries are grouped 40 to a Card. Give a `label` such as `索引一`.
  - `plates`: a plates section. Figures form its chain. A numbered line right after an image (`2. Google Earth image of Lahun area.`) is its caption.
  - `notes`: endnotes gathered at the back. Give `sections`, a map from each section heading's English text to the division whose paragraphs carry its marks (`{"Chapter 1": "c1", "Timeline": "front"}`). Each note becomes a Side successor of the paragraph that carries its mark; a note whose mark is not found stays under its section. Use `back` instead when the text lost its marks.
- `from`, `to`: the division's first and last line. Ranges are contiguous and cover the whole file. The last `to` may be 1000000000.
- `inset` (optional, `true`): the division is bound inside another one, for example colour plates printed in the middle of chapter 4. Its range lies inside the other division's range, and it comes right after that division in the list. A block belongs to the narrowest division that holds it, so the chapter's chain runs on across the inset, and the inset stands on the top line after the chapter.
- `main`: the Literature Card that leads this division (from `top-line.txt` or the root's index list). That Card gets the division's head Card as its source, and `link.mjs` uses it to keep text matches inside the division. Leave it out where the Literature tree has no such Card.

## Traps

- The first headings of a book are usually its contents page: chapter titles with page numbers. The division starts at the heading that opens the chapter's text, far below. `source.mjs`'s draft falls into this trap, so check every `from`.
- An edited volume puts a chapter number heading (`1`) and an ornament before the title. Start `from` at the number heading. Ornaments (`∵`, `~`, a bare Roman numeral) are skipped.
- One English heading followed by its Chinese translation counts as one heading. The Chinese one closes a chapter's title block.
- A heading like `Chapter I` or `第 2 章` is a chapter number: the title is the heading after it. The Card title drops a number the title already holds (`第 1 章　景观` gives `第 1 章 景观`).
- Images under 2,000 bytes are ornaments (a flourish under a heading) and are left out. An image on a line with text is a glyph in the text and stays there. An image that no caption claims before the next heading becomes a figure beside the paragraph it follows.
- `plan.mjs` warns `unplaced` for any source block that no Card holds. A non-zero count usually means a range gap or overlap.
