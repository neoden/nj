# The palette lists the commands that can be carried out. While the page
# is shown the editor takes none, so Undo is not offered, and Save is.
# After Esc the palette has the editor's commands again.

%file a.md "one"
%start a.md
size 40 8
type "two "
key Alt+V
key Ctrl+Shift+P
type "undo"

--- under the page: nothing is called Undo
0|
1|  two one
2-3|
4|────────────────────────────────────────
5| > undo
 |       ^
6|────────────────────────────────────────
7| 0/8 · Preview …rkdown · 1 lines · 100%

key Ctrl+A
type "save"
key Enter
?file a.md "two one"

--- Save was there, and saved
4-6|
7| Preview …d · Markdown · 1 lines · 100%

key Esc
key Ctrl+Shift+P
type "undo"

--- over the text: Undo is back
0|1 two one
 |------^---------------------------------
1|
3|────────────────────────────────────────
4|   Undo                          Ctrl+Z
 |~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
5| > undo
 |       ^
6|────────────────────────────────────────
7| 1/28   a.md · Markdown · 1 lines · 1:5

