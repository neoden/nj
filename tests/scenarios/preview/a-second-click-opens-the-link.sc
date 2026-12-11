# A link is opened with two clicks. The first selects it and puts its
# address on the status bar; nothing is opened yet. A click on the link
# that is selected hands its address to the desktop. A click on another
# link only selects that one. A link by reference is opened by the address
# its definition gives.

%file a.md "[web](https://example.com/page) and [mail](mailto:me@example.com) and [ref][r]\n\n[r]: http://example.org\n"
%start a.md
size 60 4
key Alt+V
click 3 1
?opened

--- one click: selected, not opened
0|
1|  web and mail and ref
 |  ~~~
2|
3| https://example.com/page  a.md · Markdown · 4 lines · 100%

click 3 1
?opened "https://example.com/page"

click 11 1
?opened "https://example.com/page"

--- a click on another link selects it and opens nothing
1|  web and mail and ref
 |          ~~~~
3| mailto:me@example.com     a.md · Markdown · 4 lines · 100%

click 11 1
?opened "mailto:me@example.com"

click 20 1
click 20 1
?opened "http://example.org"
