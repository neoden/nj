# A table that does not fit gets narrower step by step. First its cells
# wrap by words. When the longest words do not fit side by side, the words
# are cut. When there is no room for one letter in every column, the table
# is laid out a letter to a column and goes past the right edge of the
# page, where the edge of the screen cuts it.

%file a.md "| K | Text |\n|---|---|\n| alpha | one two three four |\n"
%start a.md
size 40 16
key Alt+V

--- 40 columns: whole
 0|
 1|   K     │ Text
 2|  ───────┼────────────────────
 3|   alpha │ one two three four
 4-14|
15| Preview …d · Markdown · 4 lines · 100%

size 24 16

--- 24: the second column wraps by words
 0|
 1|   K     │ Text
 2|  ───────┼────────────
 3|   alpha │ one two
 4|         │ three four
 5-14|
15| Preview … lines · 100%

size 16 16

--- 16: the words are cut
 0|
 1|   K   │ Tex
 2|       │ t
 3|  ─────┼─────
 4|   alp │ one
 5|   ha  │ two
 6|       │ thr
 7|       │ ee
 8|       │ fou
 9|       │ r
10-14|
15| Previe …· 100%

size 8 16

--- 8: a letter to a column, and the table is cut at the edge
 0|
 1|   K │ T
 2|     │ e
 3|     │ x
 4|     │ t
 5|  ───┼──
 6|   a │ o
 7|   l │ n
 8|   p │ e
 9|   h │ t
10|   a │ w
11|     │ o
12|     │ t
13|     │ h
14|     │ r
15| Pr …0%

