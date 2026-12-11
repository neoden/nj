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
0|  before
1|
2|   Name  │ Meaning
3|  ───────┼─────────
4|   short │ a cell
5|   code  │ link
6|
7|  after
8|
9| Preview …d · Markdown · 9 lines · 100%

---face the marks inside the cells
0|  before
1|
2|   Name  │ Meaning
 |   bbbb    bbbbbbb
3|  ───────┼─────────
4|   short │ a cell
 |             iiii
5|   code  │ link
 |           uuuu
6|
7|  after
8|
9| Preview …d · Markdown · 9 lines · 100%

