# The file gets two new paragraphs above what is on the screen. After the
# reload the top of the page is the paragraph that was there before, and
# not the one that now stands at the same distance from the start.

%file a.md "one\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n\nseven\n\neight\n\nnine\n\nten\n\neleven\n\ntwelve\n\nthirteen\n\nfourteen\n"
%start a.md
size 44 9
key Alt+V
key Down
key Down
key Down
key Down
key Down
key Down

--- the top is the fourth paragraph
0|
1|  four
2|
3|  five
4|
5|  six
6|
7|  seven
8| Preview   a.md · Markdown · 28 lines · 24%

%file a.md "new\n\nnewer\n\none\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n\nseven\n\neight\n\nnine\n\nten\n\neleven\n\ntwelve\n\nthirteen\n\nfourteen\n"
wait
type "r"

--- reloaded: still the fourth paragraph
8| Reloaded from disk …kdown · 32 lines · 35%

key Home

--- the new paragraphs are above
1|  new
3|  newer
5|  one
7|  two
8| Reloaded from disk …rkdown · 32 lines · 0%

