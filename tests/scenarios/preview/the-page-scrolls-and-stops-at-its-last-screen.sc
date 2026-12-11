# Up and Down scroll the page by a row, PageUp and PageDown by a screen,
# Home and End go to its edges, with Ctrl or without. The page stops at its last screen: there
# is no empty space after its end. A row of a wrapped paragraph can be the
# top of the screen.

%file a.md "one two three four five six seven eight nine ten\n\naaa\n\nbbb\n\nccc\n\nddd\n\neee\n\nfff\n\nggg\n"
%start a.md
size 24 5
key Alt+V

--- the start of the page
0|  one two three four
1|  five six seven eight
2|  nine ten
3|
4| Preview …16 lines · 0%

key Down

--- a row down: the top is the second row of the paragraph
0|  five six seven eight
1|  nine ten
2|
3|  aaa
4| Preview …6 lines · 39%

key PageDown

--- a screen down
0|
1|  bbb
3|  ccc
4| Preview …6 lines · 74%

key PageDown
key PageDown
key PageDown

--- three more screens: it stops at the last screen
1|  fff
3|  ggg
4| Preview … lines · 100%

key Down

--- already at the end
same

key Up

--- a row up from the last screen
0|  eee
1|
2|  fff
3|
4| Preview …6 lines · 94%

key Home

--- the start
0|  one two three four
1|  five six seven eight
2|  nine ten
4| Preview …16 lines · 0%

key End

--- the end
0|
1|  fff
2|
3|  ggg
4| Preview … lines · 100%

key PageUp
key PageUp
key PageUp
key PageUp
key PageUp

--- up past the start stops at the start
0|  one two three four
1|  five six seven eight
2|  nine ten
3|
4| Preview …16 lines · 0%

key Ctrl+End

--- Ctrl+End is the end too
0|
1|  fff
2|
3|  ggg
4| Preview … lines · 100%

key Ctrl+Home

--- and Ctrl+Home the start
0|  one two three four
1|  five six seven eight
2|  nine ten
3|
4| Preview …16 lines · 0%

