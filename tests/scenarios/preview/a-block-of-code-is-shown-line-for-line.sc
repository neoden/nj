# A block of code is on the page without its fences, line for line: the
# spaces and the empty lines are kept, and nothing is wrapped by words. A
# line wider than the page is cut and goes on in the next row. In a quote
# the bar stands before every line, in place of the `>`; in an item of a
# list the code is indented with the item.

%file a.md "text\n\n```rust\nfn main() {\n\n    let a_long_name = another_long_name;\n}\n```\n\n> ```\n> quoted\n> ```\n\n- item\n\n  ```\n  in the item\n  ```\n"
%start a.md
size 30 16
key Alt+V

--- the page
 0|
 1|  text
 2|
 3|  fn main() {
 4|
 5|      let a_long_name = anot
 6|  her_long_name;
 7|  }
 8|
 9|  ▌ quoted
10|
11|  • item
12|
13|    in the item
14|
15| Preview …n · 19 lines · 100%

