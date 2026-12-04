# The question about a file changed from outside does not replace a panel
# that is already open: whatever is being typed there goes on, and the
# status says what happened. The message goes with the next key, like any
# other. Nothing is lost by that: a save still asks before writing over
# the change.

%file notes.txt "ours"
%start notes.txt
size 60 9
key Ctrl+F
type "ou"
%file notes.txt "theirs"
wait

--- the search field stays open; the change is only said in the status
0|1 ours
 |--^---------------------------------------------------------
1-4|
5|────────────────────────────────────────────────────────────
6| Find: ou
 |         ^
7|────────────────────────────────────────────────────────────
8| File changed on disk      notes.txt · Text · 1 lines · 1:1

type "r"

--- typing goes on into the field, and the message is gone
6| Find: our
 |          ^
8|                           notes.txt · Text · 1 lines · 1:1

key Esc
key Ctrl+S

--- the save asks, since the change was never answered
2|────────────────────────────────────────────────────────────
3| File changed on disk
4|   o     Overwrite
5|   r     Reload
6|   esc   Cancel

