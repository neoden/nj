# A list written with blank lines between its items is loose: on the page
# an empty row stands between the items, and between the paragraphs of one
# item. The second paragraph of an item is indented under the first and
# has no bullet. In a quote the bar goes down the empty rows too.

%file a.md "- first item\n\n  its second paragraph\n\n- second item\n\n> - quoted\n>\n> - list\n"
%start a.md
size 30 12
key Alt+V

--- the page
 0|
 1|  • first item
 2|
 3|    its second paragraph
 4|
 5|  • second item
 6|
 7|  ▌ • quoted
 8|  ▌
 9|  ▌ • list
10|
11| Preview …n · 10 lines · 100%

