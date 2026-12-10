# On the page the markers of emphasis are gone, and the text between them
# is drawn in a face: `*` italic, `**` bold, `~~` struck through. One inside
# another gives both faces. The face goes on over a line break and over a
# row break.

%file a.md "plain *italic* **bold** ~~struck~~ ***both***\n\n**strong over\na line break and a row break of the page**\n"
%start a.md
size 36 6
key Alt+V

--- the page: no markers
0|  plain italic bold struck both
1|
2|  strong over a line break and a
3|  row break of the page
4|
5| Preview …Markdown · 5 lines · 100%

---face the faces under the text
0|  plain italic bold struck both
 |        iiiiii bbbb ssssss 3333
1|
2|  strong over a line break and a
 |  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
3|  row break of the page
 |  bbbbbbbbbbbbbbbbbbbbb
4|
5| Preview …Markdown · 5 lines · 100%

key Esc

---face the text has no faces
0|1 plain *italic* **bold** ~~struck~~
1|2
2|3 **strong over
3|4 a line break and a row break of th
4|5
5|    a.md · Markdown · 5 lines · 1:1

