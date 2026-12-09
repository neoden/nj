# A search belongs to the text it was started in. Another file opens with
# no search: its own occurrences of the query are not marked, F3 has
# nothing to bring back, and the search field opens empty.

%file one.txt "x one\ny one"
%file two.txt "one two\none"
%start one.txt
size 30 7
key Ctrl+F
type "one"
key Enter

--- a search going on in the first file
0|1 x one
 |    ~~~^
1|2 y one
 |    ===
2-5|
6| 1/2 "one" …t · 2 lines · 1:6

key Ctrl+O
type "two.txt"
key Enter
wait

--- the other file: nothing is marked and the bar counts nothing
0|1 one two
 |--^---------------------------
1|2 one
6| ….txt · Text · 2 lines · 1:1

key F3

--- F3 has no search to bring back
same

key Ctrl+F

--- the search field opens empty
3|──────────────────────────────
4| Find:
 |       ^
5|──────────────────────────────

