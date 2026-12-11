# While a list is open the left half of the status bar counts what is left
# of it. That does not take away what the editor was saying there: three
# cursors are still three cursors with the palette over them, and the
# count of them stays beside the count of the list.

size 50 12
paste "one\ntwo\nthree"
key Ctrl+Home
key Shift+Alt+Down
key Shift+Alt+Down

--- three cursors, and the status bar says so
 0|1 one
  |  ^
 1|2 two
  |  ^
 2|3 three
  |  ^
 3-10|
11| 3 cursors      [scratch]* · Text · 3 lines · 1:1

key Ctrl+Shift+P
type "sa"

--- the palette open: its count first, the cursors after it
 1|──────────────────────────────────────────────────
 2|   Toggle soft wrap                         Alt+Z
 3|   Add cursor above                  Alt+Shift+Up
 4|   Set language
 5|   Select all occurrences            Ctrl+Shift+L
 6|   Select all                              Ctrl+A
 7|   Save as                           Ctrl+Shift+S
 8|   Save                                    Ctrl+S
  |~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
 9| > sa
  |     ^
10|──────────────────────────────────────────────────
11| 7/28 · 3 cursors …ratch]* · Text · 3 lines · 1:1

