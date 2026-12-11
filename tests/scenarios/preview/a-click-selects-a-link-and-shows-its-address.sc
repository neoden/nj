# A click on a link on the page selects it. The whole link is marked, the
# part of it on the next row too, and its address stands on the status
# bar in place of "Preview": it is seen before anything is opened. A
# click on another link selects that one. A link with the same address as
# another is still another link: only the one clicked is marked. A click
# anywhere else lets the link go.

%file a.md "see [the first link, which is long](http://one.example) and [second](http://two.example) and [again](http://one.example)\n"
%start a.md
size 50 6
key Alt+V
size 30 6

--- the page: three links, the first over two rows
0|
1|  see the first link, which
2|  is long and second and
3|  again
4|
5| Preview …wn · 2 lines · 100%

click 10 1

--- the first is selected, on both of its rows
1|  see the first link, which
 |      ~~~~~~~~~~~~~~~~~~~~~
2|  is long and second and
 |  ~~~~~~~
5| http://one.ex … lines · 100%

size 50 6

--- its address is on the bar
0|
1|  see the first link, which is long and second
 |      ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
2|  and again
3-4|
5| http://one.example … · Markdown · 2 lines · 100%

size 30 6
click 15 2

--- a click on the second
0|
1|  see the first link, which
2|  is long and second and
 |              ~~~~~~
3|  again
4|
5| http://two.ex … lines · 100%

click 3 3

--- the third has the address of the first, and only the third is marked
2|  is long and second and
3|  again
 |  ~~~~~
5| http://one.ex … lines · 100%

click 2 1

--- a click on plain text: nothing is selected
3|  again
5| Preview …wn · 2 lines · 100%

