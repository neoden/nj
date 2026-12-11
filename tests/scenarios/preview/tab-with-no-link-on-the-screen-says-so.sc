# Tab with no link on the screen shows no letters and waits for none: it
# says there are no links, and Esc then closes the preview at once. While
# letters are shown the status bar says that a letter is waited for. So
# the wait is seen even after scrolling to a screen that has no link to
# put a letter on, and Esc there ends the wait first.

%file a.md "one\n\ntwo\n\nthree\n\nfour\n\n[link](http://x.example)\n"
%start a.md
size 60 5
key Alt+V
key Tab

--- no link on this screen: said so, and no letters
0|  one
1|
2|  two
3|
4| No links on the screen     a.md · Markdown · 10 lines · 0%

key Esc

--- Esc closes the preview: there was nothing else to give up
0| 1 one
 |---^--------------------------------------------------------
1| 2
2| 3 two
3| 4
4|                           a.md · Markdown · 10 lines · 1:1

key Alt+V
key End
key Tab

--- at the end the link has a letter, and the bar says to pick
0|
1|  four
2|
3| Alink
 | #
4| Pick a link              a.md · Markdown · 10 lines · 100%

key Home

--- scrolled to where no link is: the bar still says so
0|  one
1|
2|  two
3|
4| Pick a link                a.md · Markdown · 10 lines · 0%

key Esc

--- Esc ends the wait
4| Preview                    a.md · Markdown · 10 lines · 0%

key Esc

--- and the next one closes the preview
0| 1 one
 |---^--------------------------------------------------------
1| 2
2| 3 two
3| 4
4|                           a.md · Markdown · 10 lines · 1:1

