# The items of a numbered list have their numbers on the page. When the
# numbers get wider, `10.` after `9.`, the narrower ones move right, so
# that the text of every item starts in the same column. A wrapped row
# and a list inside an item start in that column too.

%file a.md "8. eight\n9. nine, long enough to wrap onto a second row\n10. ten\n    - inside ten\n11. eleven\n"
%start a.md
size 30 10
key Alt+V

--- the page
0|
1|   8. eight
2|   9. nine, long enough to
3|      wrap onto a second row
4|  10. ten
5|      • inside ten
6|  11. eleven
7-8|
9| Preview …wn · 6 lines · 100%

