# A click on the page while a panel is open closes the panel. If it lands
# on the link that is selected, it does not open it: it was aimed at
# getting the panel out of the way. The link stays selected, and the next
# click on it, with no panel in between, opens it. A click that closes a
# panel can still select a link, as one over the text still puts the
# cursor.

%file a.md "[one](http://one.example) and [two](http://two.example)\n"
%start a.md
size 60 8
key Alt+V
click 3 0
key Ctrl+Shift+P

--- a link selected, and the palette over the page
0|  one and two
 |  ~~~
1|────────────────────────────────────────────────────────────
2|   Quit                                              Ctrl+Q
3|   Save as                                     Ctrl+Shift+S
4|   Save                                              Ctrl+S
 |~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
5| >
 |   ^
6|────────────────────────────────────────────────────────────
7| 8/8 · http://one.example  a.md · Markdown · 2 lines · 100%

click 3 0
?opened

--- the click closed the palette and opened nothing; the link is selected
1-6|
7| http://one.example        a.md · Markdown · 2 lines · 100%

click 3 0
?opened "http://one.example"

key Ctrl+Shift+P
click 12 0
?opened "http://one.example"

--- a click that closes a panel selects the other link, and opens nothing
0|  one and two
 |          ~~~
7| http://two.example        a.md · Markdown · 2 lines · 100%

