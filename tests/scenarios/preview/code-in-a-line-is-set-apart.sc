# Code inside a line of prose loses its backticks on the page and is
# drawn as code: an ink of its own, which the terminal shows in the green
# the editor gives code in the source. Inside emphasis it keeps the face
# as well.

%file a.md "run `cargo test` and **then `cargo build`** again\n"
%start a.md
size 44 4
key Alt+V

--- the page: no backticks
0|  run cargo test and then cargo build
1|  again
2|
3| Preview   a.md · Markdown · 2 lines · 100%

---ink the code is told from the prose
0|  run cargo test and then cargo build
 |      ``````````          ```````````
1|  again
2|
3| Preview   a.md · Markdown · 2 lines · 100%

---face the second one is bold with the words around it
0|  run cargo test and then cargo build
 |                     bbbbbbbbbbbbbbbb
1|  again
2|
3| Preview   a.md · Markdown · 2 lines · 100%

