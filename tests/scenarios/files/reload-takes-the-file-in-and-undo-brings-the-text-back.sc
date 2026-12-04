# A file changed by someone else while it is open is noticed, and the
# editor asks whether to take it in: the text never changes on its own,
# even when nothing in the buffer is unsaved. `r` replaces the buffer's
# text with what the file holds now. The reload is an edit: undo brings
# back the text that was there, and the buffer is then marked, since the
# file holds something else. The file as it is has been seen by then, so
# a save writes over it without asking, and the editor's own write is not
# taken for another writer's.

%file notes.txt "ours\nand more"
%start notes.txt
size 60 9
key Down
%file notes.txt "theirs, longer\nand more"
wait

--- the change is noticed: a question, the text still ours
0|1 ours
1|2 and more
 |--^---------------------------------------------------------
2|
3|────────────────────────────────────────────────────────────
4| File changed on disk
5|   r     Reload
6|   esc   Cancel
7|────────────────────────────────────────────────────────────
8|                           notes.txt · Text · 2 lines · 2:1

type "r"

--- reloaded: their text, no mark, the cursor on its line
0|1 theirs, longer
3-7|
8| Reloaded from disk        notes.txt · Text · 2 lines · 2:1

key Ctrl+Z

--- undone: our text again, marked because the file holds theirs
0|1 ours
8|                          notes.txt* · Text · 2 lines · 2:1

key Ctrl+Y

--- redone: their text, and clean, since that is what the file holds
0|1 theirs, longer
8|                           notes.txt · Text · 2 lines · 2:1

key Ctrl+Z
key Ctrl+S
?file notes.txt "ours\nand more"
wait

--- saved over theirs without asking, and our own write raises no question
0|1 ours

