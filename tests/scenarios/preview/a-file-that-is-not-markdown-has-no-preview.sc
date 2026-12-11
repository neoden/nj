# Alt+V in a file whose language has no preview says so and leaves the
# text on the screen. The keys go to the editor as before.

%file a.txt "one"
%start a.txt
size 50 4
key Alt+V
type "x"

--- no page: the letter is typed into the text
0|1 xone
 |---^----------------------------------------------
1-2|
3|                    a.txt* · Text · 1 lines · 1:2

key Ctrl+Z
key Alt+V

--- the message
0|1 one
 |--^-----------------------------------------------
3| No preview for Text a.txt · Text · 1 lines · 1:1

