# The page keeps two empty columns on each side of its text. On a screen
# wider than 104 columns the text is still 100 columns wide and stays at
# the left; the rest is empty.

%file a.md "aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll mmmm nnnn oooo pppp qqqq rrrr ssss tttt uuuu vvvv wwww xxxx yyyy zzzz\n"
%start a.md
size 24 5
key Alt+V

--- 24 columns: the text takes 20
0|  aaaa bbbb cccc dddd
1|  eeee ffff gggg hhhh
2|  iiii jjjj kkkk llll
3|  mmmm nnnn oooo pppp
4| Preview … 2 lines · 0%

size 120 5

--- 120 columns: the text takes 100
0|  aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll mmmm nnnn oooo pppp qqqq rrrr ssss tttt
1|  uuuu vvvv wwww xxxx yyyy zzzz
2-3|
4| Preview                                                                               a.md · Markdown · 2 lines · 100%

