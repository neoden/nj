# The question about a file changed from outside can be declined: Esc
# leaves the text and the file as they are. "Reload from disk" in the
# palette takes the file in later. On a buffer with unsaved changes it
# asks first, and Esc again leaves everything. `r` takes the file in: the
# buffer is clean, the changes are gone from the screen but not lost,
# since the reload is an edit and undo brings them back.

%file notes.txt "ours\nand more"
%start notes.txt
size 60 9
key End
type "!"
%file notes.txt "theirs, longer\nand more"
wait

--- the change is noticed: the same question as for a clean buffer
0|1 ours!
 |-------^----------------------------------------------------
1|2 and more
2|
3|────────────────────────────────────────────────────────────
4| File changed on disk
5|   r     Reload
6|   esc   Cancel
7|────────────────────────────────────────────────────────────
8|                          notes.txt* · Text · 2 lines · 1:6

key Esc
?file notes.txt "theirs, longer\nand more"

--- declined: our text and the mark stay, the file is untouched
3-7|

key Ctrl+Shift+P
wait
type "reload"
key Enter

--- reload by name: unsaved changes, so it asks first
3|────────────────────────────────────────────────────────────
4| Unsaved changes
5|   r     Reload anyway
6|   esc   Cancel
7|────────────────────────────────────────────────────────────

key Esc

--- cancelled: still our text
3-7|

key Ctrl+Shift+P
wait
type "reload"
key Enter
type "r"

--- reloaded: their text, clean, the cursor still at the end of its line
0|1 theirs, longer
 |----------------^-------------------------------------------
8| Reloaded from disk       notes.txt · Text · 2 lines · 1:15

key Ctrl+Z

--- undone: our text with its unsaved change, marked
0|1 ours!
 |-------^----------------------------------------------------
8|                          notes.txt* · Text · 2 lines · 1:6

