# An address of mail written in angle brackets is a link to mail: its
# letter picks it, the bar shows it with `mailto:`, and it is opened.

%file a.md "write to <a@b.example>\n"
%start a.md
size 50 4
key Alt+V
key Tab
type "a"

--- the address on the bar is one of mail
0|
1|  write to a@b.example
 |           ~~~~~~~~~~~
2|
3| mailto:a@b.example … · Markdown · 2 lines · 100%

key Enter
?opened "mailto:a@b.example"
