# An item of a list starts with a bullet in place of the `-`. Its text
# wraps under the text, not under the bullet. A list inside an item is
# indented by the width of a bullet. The items of a tight list follow each
# other; the list as a whole is set apart from the paragraphs around it.

%file a.md "before\n\n- one two three four five six seven\n- second, with *emphasis*\n  - nested one\n  - nested two, long enough to wrap\n- last\n\nafter\n"
%start a.md
size 26 14
key Alt+V

--- the page
 0|  before
 1|
 2|  • one two three four
 3|    five six seven
 4|  • second, with
 5|    emphasis
 6|    • nested one
 7|    • nested two, long
 8|      enough to wrap
 9|  • last
10|
11|  after
12|
13| Preview …10 lines · 100%

---face emphasis inside an item
 0|  before
 1|
 2|  • one two three four
 3|    five six seven
 4|  • second, with
 5|    emphasis
  |    iiiiiiii
 6|    • nested one
 7|    • nested two, long
 8|      enough to wrap
 9|  • last
10|
11|  after
12|
13| Preview …10 lines · 100%

