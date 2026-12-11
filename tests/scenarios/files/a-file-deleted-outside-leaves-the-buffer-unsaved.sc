# A file deleted from outside leaves the buffer as the only copy of the
# text. The status says so and the buffer counts as unsaved: Ctrl+Q asks
# instead of quitting, and Ctrl+S puts the file back.

%file notes.txt "only copy"
%start notes.txt
size 60 9
%shell rm notes.txt
wait

--- noticed: said in the status, and the buffer is unsaved
0|1 only copy
 |--^---------------------------------------------------------
1-7|
8| File deleted on disk     notes.txt* · Text · 1 lines · 1:1

key Ctrl+Q

--- quitting asks, as over any unsaved change
2|────────────────────────────────────────────────────────────
3| Unsaved changes
4|   s     Save and quit
5|   q     Quit anyway
6|   esc   Cancel
7|────────────────────────────────────────────────────────────
8|                          notes.txt* · Text · 1 lines · 1:1

key Esc
key Ctrl+S
?file notes.txt "only copy"

--- the save put the file back: clean again
2-7|
8|                           notes.txt · Text · 1 lines · 1:1

