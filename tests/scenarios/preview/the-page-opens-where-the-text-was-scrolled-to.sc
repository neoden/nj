# The page opens at the place of the text that was at the top of the
# screen, not at its start. Closing it changes nothing in the text: however
# far the page was scrolled, the text is scrolled to where it was, with the
# cursor and the selection it had.

%file a.md "one\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n\nseven\n\neight\n\nnine\n\nten\n\neleven\n\ntwelve\n"
%start a.md
size 44 6
key Ctrl+G
type "9"
key Enter
key Shift+End

--- the text scrolled down, a word selected
0| 7 four
1| 8
2| 9 five
 |   ~~~~^
3|10
4|11 six
5|           a.md · Markdown · 24 lines · 9:5

key Alt+V

--- the page opens at the line that was at the top
0|  four
1|
2|  five
3|
4|  six
5| Preview   a.md · Markdown · 24 lines · 29%

key End

--- the page scrolled to its end
0|  ten
2|  eleven
4|  twelve
5| Preview  a.md · Markdown · 24 lines · 100%

key Esc

--- the text where it was, the selection too
0| 7 four
1| 8
2| 9 five
 |   ~~~~^
3|10
4|11 six
5|           a.md · Markdown · 24 lines · 9:5

