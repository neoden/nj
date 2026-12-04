# Reloading a file changed from outside reads all of it and compares it
# with the buffer line by line, which costs the same whatever changed.
# On top of that every changed line is an edit of its own, so the memory
# and the time grow as the number of changed lines, and must grow no
# faster: finding the place of each change by walking the text from its
# start, or the changes made so far, would.
#
# The file is the same two million short lines in every pass. Every
# other line of its first part gets a letter added, so that each changed
# line is apart from the next: from a thousand such lines to a million.
#
# Plain text only: a file with a grammar is parsed again after the
# reload, which is not what this checks.

%for CHANGES 8 64 512 4K 32K
%shell seq 70000 > big.txt
%start big.txt
size 40 6

%shell N=$(numfmt --from=iec $CHANGES); awk -v n=$N 'NR % 2 && NR <= 2 * n { print $0 "x"; next } { print }' big.txt > new.txt && mv new.txt big.txt
wait

%measure reload
type "r"
?memory reload linear
?time reload linear
