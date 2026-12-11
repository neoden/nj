# A quote on the page has a bar to the left of every row, in place of the
# `>`. Its text wraps in the width the bar leaves. The empty row between
# two paragraphs of a quote has the bar too; the empty rows above and
# below the quote have not. A quote inside a quote has two bars.

%file a.md "before\n\n> one two three four five six seven\n> eight nine\n>\n> second paragraph\n>\n> > inner *quote*\n\nafter\n"
%start a.md
size 24 14
key Alt+V

--- the page
 0|  before
 1|
 2|  ▌ one two three four
 3|  ▌ five six seven
 4|  ▌ eight nine
 5|  ▌
 6|  ▌ second paragraph
 7|  ▌
 8|  ▌ ▌ inner quote
 9|
10|  after
11-12|
13| Preview … lines · 100%

---face the emphasis inside the inner quote
 0|  before
 1|
 2|  ▌ one two three four
 3|  ▌ five six seven
 4|  ▌ eight nine
 5|  ▌
 6|  ▌ second paragraph
 7|  ▌
 8|  ▌ ▌ inner quote
  |            iiiii
 9|
10|  after
11-12|
13| Preview … lines · 100%

