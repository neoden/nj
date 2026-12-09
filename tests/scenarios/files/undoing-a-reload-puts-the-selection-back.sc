# A reload replaces text under the cursors, and they are carried through
# it as well as they can be. Undoing the reload brings back the text that
# was here, and with it the selection exactly as it was before the reload,
# not one worked out again from where the reload left it: what is selected
# is what the next key replaces. Redoing puts it back where the reload
# left it.

%file notes.txt "one two three"
%start notes.txt
size 60 5
key Right
key Right
key Right
key Right
key Shift+Right
key Shift+Right
key Shift+Right

--- `two` is selected
0|1 one two three
 |      ~~~^
1-3|
4|                           notes.txt · Text · 1 lines · 1:8

%file notes.txt "ONE TWO THREE and more"
wait
type "r"

--- reloaded: the whole line was replaced
0|1 ONE TWO THREE and more
 |--^---------------------------------------------------------
4| Reloaded from disk        notes.txt · Text · 1 lines · 1:1

key Ctrl+Z

--- undone: the old text, and `two` selected as before
0|1 one two three
 |      ~~~^
4|                          notes.txt* · Text · 1 lines · 1:8

key Ctrl+Y

--- redone: the new text, and the selection the reload left
0|1 ONE TWO THREE and more
 |--^---------------------------------------------------------
4|                           notes.txt · Text · 1 lines · 1:1

