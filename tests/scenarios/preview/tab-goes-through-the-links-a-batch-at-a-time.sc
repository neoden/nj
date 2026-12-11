# There are 26 letters, and a screen may show more links than that. Tab
# then gives the letters to the first 26 links; Tab again gives them to
# the next 26, and so on. After the last batch Tab takes the letters away.
# Esc takes them away from any batch. A letter picks the link that shows
# it now. Here the screen has 30 links: two batches, of 26 and of 4.

%file a.md "[l01](http://x/01) [l02](http://x/02) [l03](http://x/03) [l04](http://x/04) [l05](http://x/05) [l06](http://x/06) [l07](http://x/07) [l08](http://x/08) [l09](http://x/09) [l10](http://x/10) [l11](http://x/11) [l12](http://x/12) [l13](http://x/13) [l14](http://x/14) [l15](http://x/15) [l16](http://x/16) [l17](http://x/17) [l18](http://x/18) [l19](http://x/19) [l20](http://x/20) [l21](http://x/21) [l22](http://x/22) [l23](http://x/23) [l24](http://x/24) [l25](http://x/25) [l26](http://x/26) [l27](http://x/27) [l28](http://x/28) [l29](http://x/29) [l30](http://x/30)\n"
%start a.md
size 64 6
key Alt+V
key Tab

--- the first 26 links have the letters
0|
1| Al01Bl02Cl03Dl04El05Fl06Gl07Hl08Il09Jl10Kl11Ll12Ml13Nl14Ol15
 | #   #   #   #   #   #   #   #   #   #   #   #   #   #   #
2| Pl16Ql17Rl18Sl19Tl20Ul21Vl22Wl23Xl24Yl25Zl26 l27 l28 l29 l30
 | #   #   #   #   #   #   #   #   #   #   #
3-4|
5| Pick a link                   a.md · Markdown · 2 lines · 100%

key Tab

--- the next four have them
1|  l01 l02 l03 l04 l05 l06 l07 l08 l09 l10 l11 l12 l13 l14 l15
2|  l16 l17 l18 l19 l20 l21 l22 l23 l24 l25 l26Al27Bl28Cl29Dl30
 |                                             #   #   #   #

type "b"

--- `b` is now the 28th link
2|  l16 l17 l18 l19 l20 l21 l22 l23 l24 l25 l26 l27 l28 l29 l30
 |                                                  ~~~
5| http://x/28                   a.md · Markdown · 2 lines · 100%

key Tab
key Tab
key Tab

--- three times Tab: the first batch, the second, and the letters go
same

key Tab
key Tab
key Esc

--- Esc on the second batch takes the letters away at once
same

