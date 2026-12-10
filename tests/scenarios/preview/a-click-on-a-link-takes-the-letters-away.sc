# While the letters are shown, a click on a link picks it as a letter
# would: the link is selected, the letters go, and the bar shows its
# address. A click on no link leaves the letters up.

%file a.md "[one](http://one.example) and [two](http://two.example)\n"
%start a.md
size 50 4
key Alt+V
key Tab
click 14 1

--- a click on no link: the letters stay
0| Aone andBtwo
 | #       #
1-2|
3| Pick a link     a.md · Markdown · 2 lines · 100%

click 12 0

--- a click on the second: selected, the letters gone
0|  one and two
 |          ~~~
3| http://two.example … · Markdown · 2 lines · 100%

