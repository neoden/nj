# The answers to the replace question are keys, not letters, as with any
# other question. On a Cyrillic layout `н` sits where `y` does, so it
# replaces; `т`, where `n` is, skips; `ц`, where `w` is, answers nothing.
# Shift makes no difference either.

size 72 7
paste "x x x"
key Ctrl+Home
key Ctrl+H
type "x"
key Tab
type "o"
key Enter
type "ц"

--- a letter whose key is not an answer: the question stands at the first hit
0|1 x x x
 |  ~^= =
1-2|
3|────────────────────────────────────────────────────────────────────────
4| Replace with "o"?   y Replace   n Skip   a Replace all   esc Stop
5|────────────────────────────────────────────────────────────────────────
6| 1/3 "x"                              [scratch]* · Text · 1 lines · 1:2

type "н"

--- the key of `y`: replaced, and the question is at the second hit
0|1 o x x
 |    ~^=
6| 1/2 "x"                              [scratch]* · Text · 1 lines · 1:4

type "т"

--- the key of `n`: skipped, and the question is at the third hit
0|1 o x x
 |    = ~^
6| 2/2 "x"                              [scratch]* · Text · 1 lines · 1:6

type "Y"

--- shifted, it answers all the same: the third replaced, the walk over
0|1 o x o
 |-------^----------------------------------------------------------------
3-5|
6| Replaced 2                           [scratch]* · Text · 1 lines · 1:6

