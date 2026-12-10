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
 0|   N │ Text
 1|  ───┼──────────────────
 2|   1 │ one two three
 3|     │ four five six
 4|     │ seven
 5|  ───┼──────────────────
 6|   2 │ short
 7|
 8|  ▌  a │ b
 9|  ▌ ───┼───
10|  ▌  c │ d
11-14|
15| Preview … 9 lines · 100%

size 60 16

--- wide: everything on one row
 0|   N │ Text
 1|  ───┼───────────────────────────────────
 2|   1 │ one two three four five six seven
 3|   2 │ short
 4|
 5|  ▌  a │ b
 6|  ▌ ───┼───
 7|  ▌  c │ d
 8-14|
15| Preview                   a.md · Markdown · 9 lines · 100%

