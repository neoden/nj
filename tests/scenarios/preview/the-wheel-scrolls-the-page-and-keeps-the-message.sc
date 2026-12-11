# The wheel scrolls the page three rows at a time. Scrolling answers no
# command, so the message on the status bar stays, as it does when the
# wheel scrolls the text.

%file a.md "one\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n\nseven\n\neight\n"
%start a.md
size 44 5
key Alt+V
%file a.md "one\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n\nseven\n\neight!\n"
wait
type "r"

--- reloaded, the message on the status bar
0|  one
1|
2|  two
3|
4| Reloaded from disk …rkdown · 16 lines · 0%

scroll down 4 2

--- three rows down, the message still there
0|
1|  three
2|
3|  four
4| Reloaded from disk …kdown · 16 lines · 28%

scroll up 4 2
key Down

--- a key that scrolls keeps it too
1|  two
3|  three
4| Reloaded from disk …kdown · 16 lines · 13%

