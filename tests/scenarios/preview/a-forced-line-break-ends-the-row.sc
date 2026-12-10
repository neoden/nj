# A line break in the source of a paragraph is a space on the page: the
# paragraph is wrapped to the width of the page, not to the lines it was
# written in. A break the source forces, with two spaces or a backslash
# at the end of the line, ends the row on the page too, however much room
# is left.

%file a.md "one\ntwo  \nthree\\\nfour\nfive\n"
%start a.md
size 40 5
key Alt+V

--- three rows: the two forced breaks, and no others
0|  one two
1|  three
2|  four five
3|
4| Preview …d · Markdown · 6 lines · 100%

