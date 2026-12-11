# A block of code on the page has the colours of the language it is
# written in, the ones the editor gives the same code. Nothing else on the
# page has the colours of syntax: the heading and the text around the
# block are plain. Code in a quote is coloured the same, after the bar. A
# block of Markdown inside Markdown is code too, and has Markdown's
# colours. In a block that names its language, what no token covers is
# plain. A block that names no language is all in the ink of code, the
# same as code inside a line of prose, as the editor draws its source.

%grammar Markdown
%grammar Rust
%file a.md "# Heading\n\ntext `code`\n\n```rust\nfn main() {\n    let s = \"hi\"; // note\n}\n```\n\n> ```rust\n> let x = 1;\n> ```\n\n```markdown\n# inner\n```\n\n```\nplain fn let\n```\n"
%start a.md
size 40 18
wait
key Alt+V

--- the page
 0|
 1|  HEADING
 2|
 3|  text code
 4|
 5|  fn main() {
 6|      let s = "hi"; // note
 7|  }
 8|
 9|  ▌ let x = 1;
10|
11|  # inner
12|
13|  plain fn let
14-16|
17| Preview … · Markdown · 22 lines · 100%

---ink the colours of the code
 0|
 1|  HEADING
 2|
 3|  text code
  |       ````
 4|
 5|  fn main() {
  |  kk ffff
 6|      let s = "hi"; // note
  |      kkk     ssss  ccccccc
 7|  }
 8|
 9|  ▌ let x = 1;
  |    kkk     n
10|
11|  # inner
  |  k kkkkk
12|
13|  plain fn let
  |  ````````````
14-16|
17| Preview … · Markdown · 22 lines · 100%

