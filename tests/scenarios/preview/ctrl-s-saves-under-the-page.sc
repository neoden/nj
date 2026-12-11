# The keys of the application work while the page is shown: Ctrl+S saves
# the text, and the page stays.

%file a.md "one"
%start a.md
size 30 4
type "two "
key Alt+V
key Ctrl+S
?file a.md "two one"

--- saved, the page still shown
0|
1|  two one
2|
3| Preview …wn · 1 lines · 100%

