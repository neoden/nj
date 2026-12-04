# When Ctrl+S would write over a change made by someone else, the question
# has a second answer beside overwriting: `r` takes their text into the
# buffer and writes nothing. Undo brings our text back.

%file notes.txt "ours"
%start notes.txt
size 60 9
key End
type "!"
%file notes.txt "theirs"
# The change is noticed and asked about at once; declined here, so that
# the save is what runs into it.
wait
key Esc
key Ctrl+S

--- the save asks: overwrite or reload
0|1 ours!
 |-------^----------------------------------------------------
1|
2|────────────────────────────────────────────────────────────
3| File changed on disk
4|   o     Overwrite
5|   r     Reload
6|   esc   Cancel
7|────────────────────────────────────────────────────────────
8|                          notes.txt* · Text · 1 lines · 1:6

type "r"
?file notes.txt "theirs"

--- reloaded: their text, clean, and the file was not written
0|1 theirs
 |--------^---------------------------------------------------
2-7|
8| Reloaded from disk        notes.txt · Text · 1 lines · 1:7

key Ctrl+Z

--- undone: our text with its change, marked
0|1 ours!
 |-------^----------------------------------------------------
8|                          notes.txt* · Text · 1 lines · 1:6

