\version "2.24.0"
\header { title = "Two clefs" }
music = \relative c' { \key fis \minor \time 3/4 fis8. gis16 a4 <cis e>4 ~ | <cis e>2. | \clef alto a,4 b c | \time 2/4 r2 }
\score {
  <<
    \new Staff \with { instrumentName = "Viola" } \music
    \new Staff { \clef tenor \key fis \minor c'2. ~ c'2. eis2 r4 r2 }
  >>
  \layout { }
  \midi { }
}
