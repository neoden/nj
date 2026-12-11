# Up and Down scroll the page by a row, PageUp and PageDown by a screen,
# Home and End go to its edges, with Ctrl or without. The page stops at its last screen,
# which ends in five empty rows after the text. A row of a wrapped
# paragraph can be the top of the screen.

%file a.md "one two three four five six seven eight nine ten\n\naaa\n\nbbb\n\nccc\n\nddd\n\neee\n\nfff\n\nggg\n"
%start a.md
size 24 10
key Alt+V

--- the start of the page
0|
1|  one two three four
2|  five six seven eight
3|  nine ten
4|
5|  aaa
6|
7|  bbb
8|
9| Preview …16 lines · 0%

key Down
key Down

--- two rows down, past the empty row at the top: the top is the second row of the paragraph
0|  five six seven eight
1|  nine ten
2|
3|  aaa
5|  bbb
7|  ccc
9| Preview …6 lines · 50%

key PageDown

--- a screen down
0|  ddd
1|
2|  eee
3|
4|  fff
5|
6|  ggg
7|
9| Preview … lines · 100%

key PageDown
key PageDown
key PageDown

--- three more screens: it stops at the last screen
0|
1|  fff
2|
3|  ggg
4|
6|

key Down

--- already at the end
same

key Up

--- a row up from the last screen
0|  eee
1|
2|  fff
3|
4|  ggg

key Home

--- the start
0|
1|  one two three four
2|  five six seven eight
3|  nine ten
4|
5|  aaa
7|  bbb
9| Preview …16 lines · 0%

key End

--- the end
1|  fff
2|
3|  ggg
5|
7|
9| Preview … lines · 100%

key PageUp
key PageUp
key PageUp
key PageUp
key PageUp

--- up past the start stops at the start
1|  one two three four
2|  five six seven eight
3|  nine ten
5|  aaa
7|  bbb
9| Preview …16 lines · 0%

key Ctrl+End

--- Ctrl+End is the end too
1|  fff
2|
3|  ggg
5|
7|
9| Preview … lines · 100%

key Ctrl+Home

--- and Ctrl+Home the start
1|  one two three four
2|  five six seven eight
3|  nine ten
5|  aaa
7|  bbb
9| Preview …16 lines · 0%

