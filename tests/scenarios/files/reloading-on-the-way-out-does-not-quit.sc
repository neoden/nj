# "Save and quit" that finds the file changed by someone else asks the
# question a plain save asks. Answering `r` reloads and drops the quit:
# the text on the screen is new and has not been looked at, so the editor
# stays.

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
key Ctrl+Q
type "s"

--- save and quit, but the file changed: overwrite or reload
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

--- reloaded: their text, nothing written, and the editor has not quit
0|1 theirs
 |--------^---------------------------------------------------
2-7|
8| Reloaded from disk        notes.txt · Text · 1 lines · 1:7

