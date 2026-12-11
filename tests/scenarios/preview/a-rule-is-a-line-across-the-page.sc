# A horizontal rule, `---` or `***`, is a line across the text of the
# page, set apart by an empty row on each side. In a quote it starts after
# the bar.

%file a.md "above\n\n---\n\nbelow\n\n> in a quote\n>\n> ***\n"
%start a.md
size 20 11
key Alt+V

--- the page
 0|
 1|  above
 2|
 3|  ────────────────
 4|
 5|  below
 6|
 7|  ▌ in a quote
 8|  ▌
 9|  ▌ ──────────────
10| Preview …es · 100%

