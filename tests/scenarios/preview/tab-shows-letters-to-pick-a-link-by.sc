# Tab puts a letter in the cell to the left of every link on the screen,
# in the order the links are read: in the margin for a link that starts a
# row, in the space before it otherwise. The text of the link stays whole.
# The key of a letter selects its link, and the letters go. Enter opens the selected link. The letter is read off the
# key, not the layout: with a Cyrillic layout the key of `a` types `ф`,
# and it still picks the link `a`. A key that is no link's letter changes
# nothing.

%file a.md "[first](http://one.example) and [second](http://two.example)\n\nplain\n\n[third](http://three.example)\n"
%start a.md
size 60 7
key Alt+V
key Tab

--- a letter on every link
0| Afirst andBsecond
 | #         #
1|
2|  plain
3|
4| Cthird
 | #
5|
6| Pick a link               a.md · Markdown · 6 lines · 100%

type "z"

--- no link has `z`: the letters stay
same

type "b"
?opened

--- the second link is selected, the letters are gone, nothing is opened
0|  first and second
 |            ~~~~~~
4|  third
6| http://two.example        a.md · Markdown · 6 lines · 100%

key Enter
?opened "http://two.example"

key Tab
type "ф"

--- the key of `a`, in a Cyrillic layout: the first link
0|  first and second
 |  ~~~~~
6| http://one.example        a.md · Markdown · 6 lines · 100%

key Enter
?opened "http://one.example"
