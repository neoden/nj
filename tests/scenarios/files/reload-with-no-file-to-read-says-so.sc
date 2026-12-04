# "Reload from disk" needs a file to read. When the file has gone, or the
# buffer never had one, the status says why and the text stays as it was:
# it may be the only copy. A buffer with no file is not asked about its
# unsaved text first, since no answer could reload it.

%file notes.txt "kept"
%start notes.txt
size 100 5
%shell rm notes.txt
key Ctrl+Shift+P
wait
type "reload"
key Enter

--- the file is gone: the reason in the status, the text kept
0|1 kept
 |--^-------------------------------------------------------------------------------------------------
1-3|
4| cannot read notes.txt: No such file or directory (os error 2)     notes.txt · Text · 1 lines · 1:1

key Ctrl+S
?file notes.txt "kept"

--- a save puts the file back
4|                                                                   notes.txt · Text · 1 lines · 1:1

%reset
size 76 5
type "draft"
key Ctrl+Shift+P
wait
type "reload"
key Enter

--- no file behind the buffer: said at once, no question, the text kept
0|1 draft
 |-------^--------------------------------------------------------------------
1-3|
4| buffer has no file                       [scratch]* · Text · 1 lines · 1:6

