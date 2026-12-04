# A reload replaces only the parts of the text that differ: the lines that
# changed, and of each run of them only what lies between the start and
# the end its two versions share. A cursor outside those parts stays on
# its character, wherever the changes moved it to, also when they are on
# both sides of it. A cursor inside a part goes to its start, since the
# characters it stood between are gone. It is the same whether the reload
# answers the question about a change or is asked for by name; by name, a
# buffer with nothing unsaved reloads without a question.

%file notes.txt "one\ntwo\nthree"
%start notes.txt
size 60 9
key Down
key Down
key Right
key Right

--- the cursor in `three`, after `th`
0|1 one
1|2 two
2|3 three
 |----^-------------------------------------------------------
3-7|
8|                           notes.txt · Text · 3 lines · 3:3

%file notes.txt "one, but longer\ntwo\nthree"
wait
type "r"

--- the first line grew: the cursor is still after `th`
0|1 one, but longer
8| Reloaded from disk        notes.txt · Text · 3 lines · 3:3

key Ctrl+Home
key Right
key Right
key Right
key Right
key Right
key Right

--- the cursor inside `but`, after the `b`
0|1 one, but longer
 |--------^---------------------------------------------------
2|3 three
8|                           notes.txt · Text · 3 lines · 1:7

%file notes.txt "one, BUT! longer\ntwo\nthree"
wait
key Esc
key Ctrl+Shift+P
wait
type "reload"
key Enter

--- declined, then reloaded by name: the cursor at the start of `BUT!`
0|1 one, BUT! longer
 |-------^----------------------------------------------------
8| Reloaded from disk        notes.txt · Text · 3 lines · 1:6

key Down
key End

--- the cursor at the end of `two`, between the lines about to change
0|1 one, BUT! longer
1|2 two
 |-----^------------------------------------------------------
8|                           notes.txt · Text · 3 lines · 2:4

%file notes.txt "ONE, BUT! longer\ntwo\nthree and four"
wait
type "r"

--- the lines above and below changed: the cursor has not moved
0|1 ONE, BUT! longer
2|3 three and four
8| Reloaded from disk        notes.txt · Text · 3 lines · 2:4

