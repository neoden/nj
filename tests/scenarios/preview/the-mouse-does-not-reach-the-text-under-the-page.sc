# While the page is shown, a click, a drag and the wheel do nothing to the
# text under it: after Esc the cursor is where it was, nothing is selected
# and the text is not scrolled. The wheel scrolls the page. A click on the
# page still closes an open panel, as a click on the text does.

%file a.md "one\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n"
%start a.md
size 30 6

--- the text, the cursor at its start
0| 1 one
 |---^--------------------------
1| 2
2| 3 two
3| 4
4| 5 three
5| …· Markdown · 12 lines · 1:1

key Alt+V
click 4 2
drag 6 3
scroll down 4 2

--- the page, scrolled three rows by the wheel
0|  two
1|
2|  three
3|
4|  four
5| Preview …wn · 12 lines · 33%

key Ctrl+O

--- a panel over the page
2|──────────────────────────────
3| Open:
 |       ^
4|──────────────────────────────
5| Preview …wn · 12 lines · 17%

click 4 1

--- the click on the page closed the panel
2|  three
3|
4|  four
5| Preview …wn · 12 lines · 33%

key Esc

--- the text as it was
0| 1 one
 |---^--------------------------
1| 2
2| 3 two
3| 4
4| 5 three
5| …· Markdown · 12 lines · 1:1

