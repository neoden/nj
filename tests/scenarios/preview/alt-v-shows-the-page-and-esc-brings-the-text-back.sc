# Alt+V shows a markdown file as a page in place of its text. A paragraph
# is wrapped by words and its markers are gone. Esc brings the text back,
# and so does Alt+V. The cursor and the selection are where they were.

%file a.md "# Title\n\nOne *two* three\nfour five six seven eight nine ten eleven.\n\n- item\n"
%start a.md
size 30 9
key Down
key Down
key Shift+Right
key Shift+Right
key Shift+Right

--- the text, three letters selected
0|1 # Title
1|2
2|3 One *two* three
 |  ~~~^
3|4 four five six seven eight ni
4|5
5|6 - item
6|7
7|
8| … · Markdown · 7 lines · 3:4

key Alt+V

--- the page
0|
1|  TITLE
2|
3|  One two three four five
4|  six seven eight nine ten
5|  eleven.
6|
7|  • item
8| Preview …wn · 7 lines · 100%

key Esc

--- the text again, the selection as it was
0|1 # Title
1|2
2|3 One *two* three
 |  ~~~^
3|4 four five six seven eight ni
4|5
5|6 - item
6|7
7|
8| … · Markdown · 7 lines · 3:4

key Alt+V
key Alt+V

--- opened and closed with Alt+V
same

