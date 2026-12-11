# The letter of a link goes over what stands to the left of it. A link
# written right after a wide letter, one that takes two columns, has the
# letter of the link and a blank over both columns: no half of the wide
# letter is left on the screen.

%file a.md "日本[link](http://x.example) and 日[two](http://y.example)\n"
%start a.md
size 40 4
key Alt+V

--- the page
0|
1|  日本link and 日two
2|
3| Preview …d · Markdown · 2 lines · 100%

key Tab

--- the letters, each over the wide letter before its link
1|  日A link and B two
 |    ##         ##
3| Pick a link …Markdown · 2 lines · 100%

