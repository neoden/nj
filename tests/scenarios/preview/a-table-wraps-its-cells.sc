# A table wider than the page wraps the text inside its cells. A narrow
# column keeps its width; the wide ones share what is left. When cells are
# wrapped, a rule stands between the records, so that the rows of one
# record are not taken for two. On a wider screen the same table is whole
# again and has no rules but the one under its header. In a quote the bar
# stands before every row of the table.

%file a.md "| N | Text |\n|---|---|\n| 1 | one two three four five six seven |\n| 2 | short |\n\n> | a | b |\n> |---|---|\n> | c | d |\n"
%start a.md
size 26 16
key Alt+V

--- narrow: the second column is wrapped
 0|
 1|   N │ Text
 2|  ───┼──────────────────
 3|   1 │ one two three
 4|     │ four five six
 5|     │ seven
 6|  ───┼──────────────────
 7|   2 │ short
 8|
 9|  ▌  a │ b
10|  ▌ ───┼───
11|  ▌  c │ d
12-14|
15| Preview … 9 lines · 100%

size 60 16

--- wide: everything on one row
 0|
 1|   N │ Text
 2|  ───┼───────────────────────────────────
 3|   1 │ one two three four five six seven
 4|   2 │ short
 5|
 6|  ▌  a │ b
 7|  ▌ ───┼───
 8|  ▌  c │ d
 9-14|
15| Preview                   a.md · Markdown · 9 lines · 100%

