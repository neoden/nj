# The file changes on disk while its page is shown. The question is asked
# over the page, and after the reload the page shows the new text.

%file a.md "ours"
%start a.md
size 40 8
key Alt+V
%file a.md "theirs *now*"
wait

--- the question over the page, the page still ours
0|
1|  ours
2|────────────────────────────────────────
3| File changed on disk
4|   r     Reload
5|   esc   Cancel
6|────────────────────────────────────────
7| Preview …d · Markdown · 1 lines · 100%

type "r"

--- the page of the new text
1|  theirs now
2-6|
7| Reloaded from disk …n · 1 lines · 100%

key Esc

--- the text under it was reloaded too
0|1 theirs *now*
 |--^-------------------------------------
1|
7|        a.md · Markdown · 1 lines · 1:1

