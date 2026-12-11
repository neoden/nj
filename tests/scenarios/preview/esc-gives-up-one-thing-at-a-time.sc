# Esc in the preview gives up one thing at a time, as it does in the text:
# first the letters of the links, then the selected link, then the page
# itself. Tab takes the letters away as well as it shows them. Enter with
# no link selected is nothing.

%file a.md "a [link](http://one.example) here\n"
%start a.md
size 50 4
key Alt+V
key Enter
?opened
key Tab
type "a"
key Tab

--- a link selected, and the letters shown again
0|
1|  aAlink here
 |   #~~~~
2|
3| Pick a link     a.md · Markdown · 2 lines · 100%

key Esc

--- the letters go, the link stays selected
1|  a link here
 |    ~~~~
3| http://one.example … · Markdown · 2 lines · 100%

key Esc

--- the link is let go, the page stays
1|  a link here
3| Preview         a.md · Markdown · 2 lines · 100%

key Esc

--- the page goes
0|1 a [link](http://one.example) here
 |--^-----------------------------------------------
1|2
3|                  a.md · Markdown · 2 lines · 1:1

key Alt+V
key Tab
key Tab

--- Tab twice: the letters shown and taken away
0|
1|  a link here
3| Preview         a.md · Markdown · 2 lines · 100%

