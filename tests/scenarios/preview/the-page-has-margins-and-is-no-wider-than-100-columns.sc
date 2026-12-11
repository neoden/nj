# The page keeps two empty columns on each side of its text. On a screen
# wider than 104 columns the text is still 100 columns wide and stays at
# the left; the rest is empty.

%file a.md "aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll mmmm nnnn oooo pppp qqqq rrrr ssss tttt uuuu vvvv wwww xxxx yyyy zzzz\n"
%start a.md
size 24 6
key Alt+V

--- 24 columns: the text takes 20
0|
1|  aaaa bbbb cccc dddd
2|  eeee ffff gggg hhhh
3|  iiii jjjj kkkk llll
4|  mmmm nnnn oooo pppp
5| Preview … 2 lines · 0%

size 120 6

--- 120 columns: the text takes 100
0|
1|  aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll mmmm nnnn oooo pppp qqqq rrrr ssss tttt
2|  uuuu vvvv wwww xxxx yyyy zzzz
3-4|
5| Preview                                                                               a.md · Markdown · 2 lines · 100%

