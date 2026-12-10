# A paragraph of nothing but a link with no text shows nothing, and is
# still a place on the page: scrolling goes on past it to the end, and
# back to the start.

%file a.md "one\n\ntwo\n\n[](http://x.example)\n\nthree\n\nfour\n\nfive\n\nsix\n"
%start a.md
size 30 5
key Alt+V
key Down
key Down
key Down
key Down
key Down

--- five rows down: past the empty paragraph
0|
1|  three
2|
3|  four
4| Preview …wn · 14 lines · 76%

key End

--- the end
1|  five
3|  six
4| Preview …n · 14 lines · 100%

key Home

--- the start
0|  one
1|
2|  two
3|
4| Preview …own · 14 lines · 0%

