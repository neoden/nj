# The page remembers its place as a place in the text, not as a row
# number. When the screen gets narrower the paragraphs take more rows, and
# the top of the screen is still the same words. A taller screen at the
# end of the page shows more of the end; back at the old size the page is
# where it was.

%file a.md "one two three four five six seven eight nine ten\n\naaa bbb ccc ddd eee fff ggg hhh\n\nxxx\n\nyyy\n\nzzz\n"
%start a.md
size 24 10
key Alt+V
key Down
key Down
key Down
key Down

--- the top is the paragraph of letters
0|
1|  aaa bbb ccc ddd eee
2|  fff ggg hhh
3|
4|  xxx
5|
6|  yyy
7|
8|  zzz
9| Preview … lines · 100%

size 16 10

--- narrower: the same paragraph at the top
0|
1|  aaa bbb ccc
2|  ddd eee fff
3|  ggg hhh
4|
5|  xxx
6|
7|  yyy
8|
9| Previe … · 92%

size 24 10
key Down
key Down
key Down

--- wide again, and three rows down: the next paragraph
0|
1|  xxx
2|
3|  yyy
4|
5|  zzz
6-8|
9| Preview … lines · 100%

size 24 13

--- taller: the last screen starts higher
 0|  fff ggg hhh
 1|
 2|  xxx
 3|
 4|  yyy
 5|
 6|  zzz
 7-11|
12| Preview … lines · 100%

size 24 10

--- the old size: the page is where it was
0|
1|  xxx
2|
3|  yyy
4|
5|  zzz
6-8|
9| Preview … lines · 100%

