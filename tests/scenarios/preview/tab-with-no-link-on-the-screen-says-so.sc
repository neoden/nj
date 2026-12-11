# Tab with no link on the screen shows no letters and waits for none: it
# says there are no links, and Esc then closes the preview at once. While
# letters are shown the status bar says that a letter is waited for. So
# the wait is seen even after scrolling to a screen that has no link to
# put a letter on, and Esc there ends the wait first.

%file a.md "one\n\ntwo\n\nthree\n\nfour\n\n[link](http://x.example)\n"
%start a.md
size 60 9
key Alt+V
key Tab

--- no link on this screen: said so, and no letters
0|
1|  one
2|
3|  two
4|
5|  three
6|
7|  four
8| No links on the screen     a.md · Markdown · 10 lines · 0%

key Esc

--- Esc closes the preview: there was nothing else to give up
0| 1 one
 |---^--------------------------------------------------------
1| 2
2| 3 two
3| 4
4| 5 three
5| 6
6| 7 four
7| 8
8|                           a.md · Markdown · 10 lines · 1:1

key Alt+V
key End
key Tab

--- at the end the link has a letter, and the bar says to pick
0|  four
1|
2| Alink
 | #
3-7|
8| Pick a link              a.md · Markdown · 10 lines · 100%

key Home

--- scrolled to where no link is: the bar still says so
0|
1|  one
2|
3|  two
5|  three
7|  four
8| Pick a link                a.md · Markdown · 10 lines · 0%

key Esc

--- Esc ends the wait
8| Preview                    a.md · Markdown · 10 lines · 0%

key Esc

--- and the next one closes the preview
0| 1 one
 |---^--------------------------------------------------------
1| 2
2| 3 two
3| 4
4| 5 three
5| 6
6| 7 four
7| 8
8|                           a.md · Markdown · 10 lines · 1:1

