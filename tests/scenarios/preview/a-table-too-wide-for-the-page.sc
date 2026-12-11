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
 0|   K     │ Text
 1|  ───────┼────────────────────
 2|   alpha │ one two three four
 3-14|
15| Preview …d · Markdown · 4 lines · 100%

size 24 16

--- 24: the second column wraps by words
 0|   K     │ Text
 1|  ───────┼────────────
 2|   alpha │ one two
 3|         │ three four
 4-14|
15| Preview … lines · 100%

size 16 16

--- 16: the words are cut
 0|   K   │ Tex
 1|       │ t
 2|  ─────┼─────
 3|   alp │ one
 4|   ha  │ two
 5|       │ thr
 6|       │ ee
 7|       │ fou
 8|       │ r
 9-14|
15| Previe …· 100%

size 8 16

--- 8: a letter to a column, and the table is cut at the edge
 0|   K │ T
 1|     │ e
 2|     │ x
 3|     │ t
 4|  ───┼──
 5|   a │ o
 6|   l │ n
 7|   p │ e
 8|   h │ t
 9|   a │ w
10|     │ o
11|     │ t
12|     │ h
13|     │ r
14|     │ e
15| Pr …0%

