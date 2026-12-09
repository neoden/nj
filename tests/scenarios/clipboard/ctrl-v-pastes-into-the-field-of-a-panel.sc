# Ctrl+V pastes where the keyboard is. With a panel open that is the
# panel's field: what the clipboard holds goes into the field, replacing
# what is selected there, and the text of the buffer is not touched. A
# field is one line, so a line break in what is pasted becomes a space.

size 40 7
paste "one two three"
key Ctrl+Home
%clipboard "two"
key Ctrl+F
key Ctrl+V

--- the clipboard's text is in the search field, the buffer as it was
0|1 one two three
 |--^-------------------------------------
1-2|
3|────────────────────────────────────────
4| Find: two
 |          ^
5|────────────────────────────────────────
6|      [scratch]* · Text · 1 lines · 1:1

key Enter

--- and it is what is searched for
0|1 one two three
 |      ~~~^
3-5|
6| 1/1 "two" …ch]* · Text · 1 lines · 1:8

%clipboard "one\ntwo"
key Ctrl+F
key Ctrl+V

--- pasted over the selected seed, the line break a space
3|────────────────────────────────────────
4| Find: one two
 |              ^
5|────────────────────────────────────────

