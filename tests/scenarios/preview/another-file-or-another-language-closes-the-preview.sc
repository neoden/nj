# The page belongs to the text and the language it was built from. Opening
# another file closes the preview: the new file is shown as text, and the
# keys go to the editor. Setting another language closes it too.

%file a.md "one *two*"
%file b.md "three *four*"
%start a.md
size 40 6
key Alt+V
key Ctrl+O
type "b.md"
key Enter
type "x"

--- the other file, as text, typed into
0|1 xthree *four*
 |---^------------------------------------
1-4|
5|       b.md* · Markdown · 1 lines · 1:2

key Ctrl+Z
key Alt+V

--- its page
0|
1|  three four
5| Preview …d · Markdown · 1 lines · 100%

key Ctrl+Shift+P
type "lang"
key Enter
type "text"
key Enter

--- another language: the text again
0|1 three *four*
 |--^-------------------------------------
1|
5|            b.md · Text · 1 lines · 1:1

