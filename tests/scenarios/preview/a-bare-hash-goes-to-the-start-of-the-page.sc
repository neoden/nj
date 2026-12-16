# A link to `#` alone leads to the start of the page, as it does in a
# browser. And the case of the letters after `#` does not matter: the
# names of headings are in lower case, and `#THIRD` finds `# Third`.

%file a.md "# First\n\n[down](#THIRD)\n\none\n\ntwo\n\nthree\n\n# Third\n\n[up](#)\n\nfour\n\nfive\n"
%start a.md
size 44 6
key Alt+V
click 3 3
click 3 3
?opened

--- the heading, though the link spells it in capitals
0|
1|  THIRD
2|
3|  up
4|
5| Preview   a.md · Markdown · 18 lines · 79%

click 3 3
click 3 3
?opened

--- the start of the page
1|  FIRST
3|  down
5| Preview    a.md · Markdown · 18 lines · 0%

