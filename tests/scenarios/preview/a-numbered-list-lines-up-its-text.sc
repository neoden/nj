# The items of a numbered list have their numbers on the page. When the
# numbers get wider, `10.` after `9.`, the narrower ones move right, so
# that the text of every item starts in the same column. A wrapped row
# and a list inside an item start in that column too.

%file a.md "8. eight\n9. nine, long enough to wrap onto a second row\n10. ten\n    - inside ten\n11. eleven\n"
%start a.md
size 30 10
key Alt+V

--- the page
0|   8. eight
1|   9. nine, long enough to
2|      wrap onto a second row
3|  10. ten
4|      • inside ten
5|  11. eleven
6-8|
9| Preview …wn · 6 lines · 100%

