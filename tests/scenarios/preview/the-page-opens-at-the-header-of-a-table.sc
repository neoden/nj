# All the rows of a record of a table start at one place in the text: the
# cells stand side by side. A page opened with a table at the top of the
# screen starts at the first row of its header, not at the rule under it,
# and not at the empty row above it either.

%file a.md "one\n\ntwo\n\nthree\n\n| Key | Value |\n|---|---|\n| a | b |\n\nafter\n"
%start a.md
size 30 6
key Ctrl+G
type "7"
key Enter
key Ctrl+Down
key Ctrl+Down

--- the text: the table at the top of the screen
0| 7 | Key | Value |
 |---^--------------------------
1| 8 |---|---|
2| 9 | a | b |
3|10
4|11 after
5| …· Markdown · 12 lines · 7:1

key Alt+V

--- the page starts with the header
0|   Key │ Value
1|  ─────┼───────
2|   a   │ b
3|
4|  after
5| Preview …n · 12 lines · 100%

