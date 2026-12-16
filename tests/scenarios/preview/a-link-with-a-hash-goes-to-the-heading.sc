# A link whose address starts with `#` names a heading of the same
# document, by the name GitHub gives it. Opening it scrolls the page so
# that the heading is on the second row, under the empty row above it,
# and lets the link go. Nothing is handed to the opener. The name may be
# written with `%XX` for its letters. A name no heading has is said so,
# and the page stays where it is.

%file a.md "[there](#second-part) [nowhere](#nope) [там](#%D1%82%D0%B0%D0%BC)\n\n# First\n\none\n\ntwo\n\nthree\n\n## Second part\n\nfour\n\nfive\n\n## Там\n\nsix\n\nseven\n\neight\n\nnine\n"
%start a.md
size 44 6
key Alt+V
click 3 1

--- the link is selected, its address on the bar
0|
1|  there nowhere там
 |  ~~~~~
2|
3|  FIRST
4|
5| #second-part …d · Markdown · 26 lines · 0%

click 3 1
?opened

--- the heading is on the second row
1|  Second part
3|  four
5| Preview   a.md · Markdown · 26 lines · 70%

key Home
click 9 1
click 9 1
?opened

--- no such heading: the page has not moved
1|  there nowhere там
 |        ~~~~~~~
3|  FIRST
5| No heading: #nope …arkdown · 26 lines · 0%

click 17 1
click 17 1
?opened

--- the name was written in escaped bytes
1|  Там
3|  six
5| Preview   a.md · Markdown · 26 lines · 86%

