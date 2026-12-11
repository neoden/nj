# The page opens at the line of the text that was at the top of the
# screen, whatever the line starts with. The text of a heading starts
# after its `#`, of an item after its `- `, of a quote after its `> `; the
# page still opens at that heading, item or quote, not at the block above
# it. On the second line of an item the page opens at the row that line
# goes on with. A fence of a block of code was scrolled past, and the
# page opens at the code under it. An empty line inside the code is a
# line of the code, and the page opens at it.

%file a.md "para one\n\n# Heading\n\n- item one two three four\n  five six\n\n> quote\n\n```text\na\n\nb\n```\n\nend\n\nx\n\ny\n\nz\n"
%start a.md
size 30 5
key Ctrl+Down
key Ctrl+Down

--- the text: the heading at the top
0| 3 # Heading
1| 4
2| 5 - item one two three four
3| 6   five six
4| …· Markdown · 23 lines · 1:1

key Alt+V

--- the page: the heading at the top
0|  HEADING
1|
2|  • item one two three four
3|    five six
4| Preview …wn · 23 lines · 24%

key Esc
key Ctrl+Down
key Ctrl+Down
key Alt+V

--- the item
0|  • item one two three four
1|    five six
2|
3|  ▌ quote
4| Preview …wn · 23 lines · 50%

key Esc
key Ctrl+Down

--- the text: the second line of the item at the top
0| 6   five six
1| 7
2| 8 > quote
3| 9
4| …· Markdown · 23 lines · 1:1

key Alt+V

--- the page: the row with that line's words
0|    five six
1|
2|  ▌ quote
3|
4| Preview …wn · 23 lines · 68%

key Esc
key Ctrl+Down
key Ctrl+Down
key Alt+V

--- the quote
0|  ▌ quote
2|  a
4| Preview …wn · 23 lines · 75%

key Esc
key Ctrl+Down
key Ctrl+Down

--- the text: the fence at the top
0|10 ```text
1|11 a
2|12
3|13 b
4| …· Markdown · 23 lines · 1:1

key Alt+V

--- the page: the code under the fence
0|  a
1|
2|  b
3|
4| Preview …wn · 23 lines · 85%

key Esc
key Ctrl+Down
key Ctrl+Down

--- the text: the empty line inside the code at the top
0|12
1|13 b
2|14 ```
3|15
4| …· Markdown · 23 lines · 1:1

key Alt+V

--- the page: that empty line of code, then `b`
0|
1|  b
2|
3|  end
4| Preview …wn · 23 lines · 90%

key Esc
key Ctrl+Down
key Ctrl+Down
key Alt+V

--- the closing fence: the paragraph after the code
0|  end
1|
2|  x
3|
4| Preview …wn · 23 lines · 94%

