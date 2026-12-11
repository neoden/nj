# Saving under a name of another language changes the language of the
# buffer. The page was built for Markdown, so the preview closes and the
# text is shown. Saving under another Markdown name keeps the page.

%file a.md "one *two*"
%start a.md
size 50 6
key Alt+V
key Ctrl+Shift+S
key Ctrl+A
type "b.md"
key Enter
?file b.md "one *two*"

--- another Markdown name: the page stays
0|
1|  one two
2-4|
5| Preview         b.md · Markdown · 1 lines · 100%

key Ctrl+Shift+S
key Ctrl+A
type "b.txt"
key Enter
?file b.txt "one *two*"

--- a name of plain text: the text again
0|1 one *two*
 |--^-----------------------------------------------
1|
5|                     b.txt · Text · 1 lines · 1:1

