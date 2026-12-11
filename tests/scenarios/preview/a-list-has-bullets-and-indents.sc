# An item of a list starts with a bullet in place of the `-`. Its text
# wraps under the text, not under the bullet. A list inside an item is
# indented by the width of a bullet. The items of a tight list follow each
# other; the list as a whole is set apart from the paragraphs around it.

%file a.md "before\n\n- one two three four five six seven\n- second, with *emphasis*\n  - nested one\n  - nested two, long enough to wrap\n- last\n\nafter\n"
%start a.md
size 26 14
key Alt+V

--- the page
 0|
 1|  before
 2|
 3|  • one two three four
 4|    five six seven
 5|  • second, with
 6|    emphasis
 7|    • nested one
 8|    • nested two, long
 9|      enough to wrap
10|  • last
11|
12|  after
13| Preview …10 lines · 100%

---face emphasis inside an item
 0|
 1|  before
 2|
 3|  • one two three four
 4|    five six seven
 5|  • second, with
 6|    emphasis
  |    iiiiiiii
 7|    • nested one
 8|    • nested two, long
 9|      enough to wrap
10|  • last
11|
12|  after
13| Preview …10 lines · 100%

