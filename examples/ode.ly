\version "2.24.0"
\header { title = "Ode an die Freude" composer = "Ludwig van Beethoven" }
\score {
  \new PianoStaff <<
    \new Staff \relative c'' { \clef treble \key d \major \time 4/4
      fis4 fis g a | a g fis e | d d e fis | fis4. e8 e2 |
      fis4 fis g a | a g fis e | d d e fis | e4. d8 d2 |
      <d fis a>2 ~ <d fis a>4 r | cis16 d e fis g a b cis d8 r r4 | bes,1 | c'2. r4 \bar "|." }
    \new Staff \relative c { \clef bass \key d \major d1 | a | d2 a | d a |
      d1 | a | d2 a | a d | d,1 ~ | d | r | r }
  >>
  \layout { }
}
