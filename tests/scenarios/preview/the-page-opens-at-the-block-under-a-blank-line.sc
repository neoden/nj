# The text is scrolled so that the blank line between two paragraphs is at
# the top of the screen. The paragraph above it is scrolled past, so the
# page opens at the paragraph under it, on its first row and not on the
# empty row above it.

%file a.md "one\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n\nseven\n\neight\n"
%start a.md
size 30 6
key Ctrl+G
type "9"
key Enter
key Ctrl+Up
key Ctrl+Up
key Ctrl+Up

--- the text: a blank line at the top
0| 4
1| 5 three
2| 6
3| 7 four
4| 8
5| …· Markdown · 16 lines · 9:1

key Alt+V

--- the page starts with the paragraph under that line
0|  three
1|
2|  four
3|
4|  five
5| Preview …wn · 16 lines · 35%

