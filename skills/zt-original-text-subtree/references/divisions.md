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

The full bowman file is `D:\zt-digest\bowman2007oxyrhynchus\subtree-original\divisions.json`.

## Fields

- `title`: the book's title in both languages. It appears on the title-page Card and the front matter Card.
- `titlePageEnd`: the last line of the title page (lines before the preface). Those blocks become one Card `前·0 书名页`. Use 0 when there is none.
- `key`: unique and stable. A plan node carries it as `division`.
- `kind`, one of:
  - `front`: front matter. It always comes first and needs `title` (the Card title).
  - `part`: a Part. Its chapters become its Side successors. A Part whose heading the source lacks (only the contents names it) has `from: 0, to: -1`, with `en`/`zh` taken from the contents.
  - `chapter`: needs `n`, its number. The chapter Card is read from the chapter's own first headings (English title, Chinese title) and the short author lines after them.
  - `back`: an appendix, bibliography or other back matter with prose. It needs a Chinese `label` (`附录`).
  - `index`: an index. Entries are grouped 40 to a Card. Give a `label` such as `索引一`.
  - `plates`: a plates section. Figures form its chain.
- `from`, `to`: the division's first and last line. Ranges are contiguous and cover the whole file. The last `to` may be 1000000000.
- `main`: the Literature Card that leads this division (from `top-line.txt` or the root's index list). That Card gets the division's head Card as its source, and `link.mjs` uses it to keep text matches inside the division. Leave it out where the Literature tree has no such Card.

## Traps

- The first headings of a book are usually its contents page: chapter titles with page numbers. The division starts at the heading that opens the chapter's text, far below. `source.mjs`'s draft falls into this trap, so check every `from`.
- An edited volume puts a chapter number heading (`1`) and an ornament before the title. Start `from` at the number heading. Ornaments (`∵`, `~`, a bare Roman numeral) are skipped.
- One English heading followed by its Chinese translation counts as one heading. The Chinese one closes a chapter's title block.
- `plan.mjs` warns `unplaced` for any source block that no Card holds. A non-zero count usually means a range gap or overlap.
