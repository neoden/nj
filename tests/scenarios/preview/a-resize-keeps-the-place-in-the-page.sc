# The page remembers its place as a place in the text, not as a row
# number. When the screen gets narrower the paragraphs take more rows, and
# the top of the screen is still the same words. A taller screen at the
# end of the page shows more of the end; back at the old size the page is
# where it was.

%file a.md "one two three four five six seven eight nine ten\n\naaa bbb ccc ddd eee fff ggg hhh\n\nxxx\n\nyyy\n\nzzz\n"
%start a.md
size 24 5
key Alt+V
key Down
key Down
key Down
key Down

--- the top is the paragraph of letters
0|  aaa bbb ccc ddd eee
1|  fff ggg hhh
2|
3|  xxx
4| Preview …0 lines · 84%

size 16 5

--- narrower: the same paragraph at the top
0|  aaa bbb ccc
1|  ddd eee fff
2|  ggg hhh
3|
4| Previe … · 78%

size 24 5
key Down
key Down
key Down

--- wide again, and three rows down: the next paragraph
0|  xxx
1|
2|  yyy
3|
4| Preview …0 lines · 95%

size 24 8

--- taller: the last screen starts higher
0|  fff ggg hhh
1|
2|  xxx
3|
4|  yyy
5|
6|  zzz
7| Preview … lines · 100%

size 24 5

--- the old size: the page is where it was
0|  xxx
1|
2|  yyy
3|
4| Preview …0 lines · 95%

