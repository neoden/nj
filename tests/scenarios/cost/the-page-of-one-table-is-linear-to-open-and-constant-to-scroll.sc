# The page of the preview is built from all of the text, so opening it
# costs memory and time in proportion to the size of the file, and must
# cost no more. After that the page costs what the screen holds: a frame,
# a row or a screen of scrolling, and a jump to either end do not grow
# with the file.
#
# Here the whole file is one table. A table is not a unit of the page:
# each of its records is. The columns are measured once, when the page is
# built, and a record is laid out from that without reading the others.

# The smallest file is several screens long. The reader keeps where the
# rows of the units it has laid out start, and in a file of a screen or
# two the end was laid out already while scrolling at the start: it would
# cost less there than in any larger file, and read as a growth.
#
# The file ends at a whole line. Cut at the size, its last record would be
# another piece of a row at every size, and the last screen would differ
# from size to size by more than any growth looked for.

%for SIZE 8K 32K 200K 2M 8M
%shell mkfifo big.md; ( (printf '| Name | Meaning |\n|---|---|\n'; yes '| a cell of words | another *cell*, with more words in it |') | head -c $SIZE | head -n -1 > big.md &)
%start big.md
size 60 20
# The syntax tree of the text is parsed in the background. It is waited
# for here, so that its cost is not counted as the page's.
wait

%measure open
key Alt+V
?memory open linear
?time open linear

# A step each way that is not measured: the first frames vary more from
# pass to pass than the growth looked for.
key Down
key Up

%measure at_start
key Down
key PageDown
key Up
key PageUp
?memory at_start constant
?time at_start log

key End
%measure at_end
key Up
key PageUp
key Down
key PageDown
?memory at_end constant
?time at_end log

key Home
%measure jumps
key End
key Home
?memory jumps constant
?time jumps log
