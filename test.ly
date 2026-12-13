\version "2.24.0"

\header {
  title = "Hallo schöne Winterzeit"
  composer = "Ich Selber"
}

\score {
  \new Staff {
    \clef tenor \clef alto \clef treble \key ees \major \time 6/8 f'4 aes'4 d'4 |
    d'4 d'4 d'4. \bar "|."
  }
  \layout { }
}
