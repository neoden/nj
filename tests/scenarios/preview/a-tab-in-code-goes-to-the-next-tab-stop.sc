# A tab in a line of code on the page goes to the next tab stop, four
# columns apart, as it would in the code's own file. The colours of the
# code still fall on the right letters after a tab. HTML written as a
# block inside a quote is shown as its lines, after the bar of the quote
# and without the `>`.

%grammar Markdown
%grammar Rust
%file a.md "```rust\nfn a() {\n\tlet x = 1;\n\tif x > 0 {\n\t\treturn;\n\t}\n}\n```\n\n> <details>\n> hidden\n> </details>\n"
%start a.md
size 40 13
wait
key Alt+V

--- the page
 0|
 1|  fn a() {
 2|      let x = 1;
 3|      if x > 0 {
 4|          return;
 5|      }
 6|  }
 7|
 8|  ▌ <details>
 9|  ▌ hidden
10|  ▌ </details>
11|
12| Preview … · Markdown · 13 lines · 100%

---ink the colours
 0|
 1|  fn a() {
  |  kk f
 2|      let x = 1;
  |      kkk     n
 3|      if x > 0 {
  |      kk     n
 4|          return;
  |          kkkkkk
 5|      }
 6|  }
 7|
 8|  ▌ <details>
 9|  ▌ hidden
10|  ▌ </details>
11|
12| Preview … · Markdown · 13 lines · 100%

