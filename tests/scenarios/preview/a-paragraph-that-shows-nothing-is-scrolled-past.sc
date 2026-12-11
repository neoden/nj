# A paragraph of nothing but a link with no text shows nothing, and is
# still a place on the page: scrolling goes on past it to the end, and
# back to the start.

%file a.md "one\n\ntwo\n\n[](http://x.example)\n\nthree\n\nfour\n\nfive\n\nsix\n"
%start a.md
size 30 10
key Alt+V
key Down
key Down
key Down
key Down
key Down

--- five rows down: past the empty paragraph
0-1|
2|  three
3|
4|  four
5|
6|  five
7|
8|  six
9| Preview …n · 14 lines · 100%

key End

--- the end
1|  five
2|
3|  six
4|
6|
8|

key Home

--- the start
1|  one
3|  two
7|  three
9| Preview …own · 14 lines · 0%

