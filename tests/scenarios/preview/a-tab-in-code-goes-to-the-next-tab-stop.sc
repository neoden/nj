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
 0|  fn a() {
 1|      let x = 1;
 2|      if x > 0 {
 3|          return;
 4|      }
 5|  }
 6|
 7|  ▌ <details>
 8|  ▌ hidden
 9|  ▌ </details>
10-11|
12| Preview … · Markdown · 13 lines · 100%

---ink the colours
 0|  fn a() {
  |  kk f
 1|      let x = 1;
  |      kkk     n
 2|      if x > 0 {
  |      kk     n
 3|          return;
  |          kkkkkk
 4|      }
 5|  }
 6|
 7|  ▌ <details>
 8|  ▌ hidden
 9|  ▌ </details>
10-11|
12| Preview … · Markdown · 13 lines · 100%

