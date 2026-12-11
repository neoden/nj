# While the page is shown the editor gets no keys. A letter, a paste,
# Enter, Backspace and Ctrl+Z change nothing: after Esc the text is what
# it was, and so is the file that Ctrl+S then writes.

%file a.md "one"
%start a.md
size 30 4
type "two "

--- typed before the preview
0|1 two one
 |------^-----------------------
1-2|
3| … · Markdown · 1 lines · 1:5

key Alt+V
type "x"
paste "pasted"
key Enter
key Backspace
key Ctrl+Z

--- the page, as it was built
0|
1|  two one
3| Preview …wn · 1 lines · 100%

key Esc

--- the text is what it was before Alt+V
0|1 two one
 |------^-----------------------
1|
3| … · Markdown · 1 lines · 1:5

key Ctrl+S
?file a.md "two one"
