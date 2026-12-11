# A table on the page is a grid: the cells of a column stand under each
# other, a line separates the columns, and a rule stands under the header.
# Every cell has an empty column on each side of its text, the cells at
# the edges of the table too. The marks inside a cell work as in a
# paragraph. While the table fits, every column is as wide as its widest
# cell, and the table is not stretched to the width of the page.

%file a.md "before\n\n| Name | Meaning |\n|---|---|\n| short | a *cell* |\n| `code` | [link](http://x) |\n\nafter\n"
%start a.md
size 40 10
key Alt+V

--- the page
0|
1|  before
2|
3|   Name  │ Meaning
4|  ───────┼─────────
5|   short │ a cell
6|   code  │ link
7|
8|  after
9| Preview …d · Markdown · 9 lines · 100%

---face the marks inside the cells
0|
1|  before
2|
3|   Name  │ Meaning
 |   bbbb    bbbbbbb
4|  ───────┼─────────
5|   short │ a cell
 |             iiii
6|   code  │ link
 |           uuuu
7|
8|  after
9| Preview …d · Markdown · 9 lines · 100%

