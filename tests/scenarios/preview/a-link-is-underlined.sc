# On the page a link is its text, underlined; the brackets and the address
# are gone. Emphasis inside the link keeps its face as well. A bare
# address in angle brackets is a link whose text is the address.

%file a.md "see [the *Rust* book](https://doc.rust-lang.org/book/) or <https://example.com>\n"
%start a.md
size 50 4
key Alt+V

--- the page: the text of the links
0|
1|  see the Rust book or https://example.com
2|
3| Preview         a.md · Markdown · 2 lines · 100%

---face underlined, and the word inside is italic too
0|
1|  see the Rust book or https://example.com
 |      uuuuAAAAuuuuu    uuuuuuuuuuuuuuuuuuu
2|
3| Preview         a.md · Markdown · 2 lines · 100%

