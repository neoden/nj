# An item written as `- [ ]` or `- [x]` is a task. On the page its box
# stands in place of the bullet, empty or ticked, and the text of the item
# wraps under its text. A plain item among tasks keeps its bullet and
# lines its text up with theirs.

%file a.md "- [ ] not done, and long enough to wrap\n- [x] done\n- a plain item\n"
%start a.md
size 26 7
key Alt+V

--- the page
0|  [ ] not done, and long
1|      enough to wrap
2|  [x] done
3|    • a plain item
4-5|
6| Preview … 4 lines · 100%

