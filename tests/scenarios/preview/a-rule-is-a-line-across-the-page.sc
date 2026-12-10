# A horizontal rule, `---` or `***`, is a line across the text of the
# page, set apart by an empty row on each side. In a quote it starts after
# the bar.

%file a.md "above\n\n---\n\nbelow\n\n> in a quote\n>\n> ***\n"
%start a.md
size 20 10
key Alt+V

--- the page
0|  above
1|
2|  ────────────────
3|
4|  below
5|
6|  ▌ in a quote
7|  ▌
8|  ▌ ──────────────
9| Preview …es · 100%

