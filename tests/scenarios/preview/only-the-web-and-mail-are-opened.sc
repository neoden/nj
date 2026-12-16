# The page may be of a document someone else wrote, and what opens a link
# runs whatever its address is bound to. So only addresses of the web and
# of mail are handed over. A link to a file or to a path beside the
# document is selected like any other, and the second click says it is
# not opened and opens nothing.

%file a.md "[file](file:///etc/passwd) [path](../README.md) [web](http://example.com)\n"
%start a.md
size 60 4
key Alt+V
click 3 1
click 3 1
?opened

--- a file: not opened, and said so
0|
1|  file path web
 |  ~~~~
2|
3| Not opened: file:///etc/pass … · Markdown · 2 lines · 100%

click 8 1
click 8 1
?opened

--- a path beside the document
1|  file path web
 |       ~~~~
3| Not opened: ../README.md  a.md · Markdown · 2 lines · 100%

click 13 1
click 13 1
?opened "http://example.com"
