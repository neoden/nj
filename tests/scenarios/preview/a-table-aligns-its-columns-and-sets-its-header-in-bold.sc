# The line of dashes under the header of a table says how each column is
# aligned: `:--` to the left, `:-:` to the middle, `--:` to the right. On
# the page the text of every cell of the column stands at that side, the
# header's too. The header is in bold.

%file a.md "| Left | Middle | Right |\n|:-----|:------:|------:|\n| a | b | c |\n| aaaa | bbbb | cccc |\n"
%start a.md
size 40 6
key Alt+V

--- the columns
0|
1|   Left │ Middle │ Right
2|  ──────┼────────┼───────
3|   a    │   b    │     c
4|   aaaa │  bbbb  │  cccc
5| Preview …d · Markdown · 5 lines · 100%

---face the header
0|
1|   Left │ Middle │ Right
 |   bbbb   bbbbbb   bbbbb
2|  ──────┼────────┼───────
3|   a    │   b    │     c
4|   aaaa │  bbbb  │  cccc
5| Preview …d · Markdown · 5 lines · 100%

