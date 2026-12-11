# A heading on the page is its text without the `#`, in bold. A heading
# of the first level is in capitals as well. Capitals can be wider than
# the letters they stand for: `ß` becomes `SS`, and the heading is wrapped
# by the width it has in capitals. Here the page is 22 columns wide: the
# heading as written is 22, in capitals 23, so its last word goes to the
# next row. The text under the page is not changed.

%file a.md "# The straße of *them* all\n\ntext\n\n## Second level\n\n### Third `level`\n"
%start a.md
size 26 10
key Alt+V

--- the page
0|
1|  THE STRASSE OF THEM
2|  ALL
3|
4|  text
5|
6|  Second level
7|
8|  Third level
9| Preview … 8 lines · 100%

---face bold; the emphasis in the first heading is italic too
0|
1|  THE STRASSE OF THEM
 |  bbbbbbbbbbbbbbb3333
2|  ALL
 |  bbb
3|
4|  text
5|
6|  Second level
 |  bbbbbbbbbbbb
7|
8|  Third level
 |  bbbbbbbbbbb
9| Preview … 8 lines · 100%

key Esc

--- the text keeps its own letters
0|1 # The straße of *them* a
 |--^-----------------------
1|2
2|3 text
3|4
4|5 ## Second level
5|6
6|7 ### Third `level`
7|8
8|
9| …arkdown · 8 lines · 1:1

