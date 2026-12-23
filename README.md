# stich

Music notation with the look of RISC OS, in the spirit of the notation
programs of the Archimedes days, on the [wimp](https://git.int.m11s.de/slaxor/wimp)
toolkit shared with zap and drawplus. The name comes from *Notenstich*,
German for music engraving.

stich's own file format is [LilyPond](https://lilypond.org): a score is
saved as a plain `.ly` file that LilyPond engraves for print and that
stays readable and editable in any text editor. stich engraves the music
on screen itself for editing; printing and PDF go through LilyPond.

## Use

```sh
stich [file.ly...]
```

Typing music, as on Sibelius' keypad:

| Key | |
|---|---|
| `a`–`g` | a note at the octave nearest the note before, sharp or flat as the key says |
| Shift `a`–`g` | add a note above to the chord before the caret |
| `0` | a rest |
| `1`–`6` | value of the notes to come: 32nd, 16th, 8th, quarter, half, whole |
| `.` | dot the notes to come, or stop dotting them |
| `7` `8` `9` | natural, sharp, flat on the note before the caret |
| `~` or Return | tie the note before the caret to the next |
| Up, Down / Ctrl-Up, Ctrl-Down | move the note before the caret a step / an octave |
| Left, Right, Home, End | move the caret |
| Shift-Up, Shift-Down | to the staff above or below, at the same time |
| Backspace, Delete | delete before or after the caret |

Select puts the caret, Menu opens the window menu: clefs, key and time
signatures, staves (add, delete, name, piano brace), title and composer,
values and accidentals, zoom, saving, PDF export and printing. Keys and
menus can be changed in `~/.config/stich/keys` and `menus` (Zap syntax,
bundled ones in `lib/assets/`); `stich --help` lists every command.

Bar lines follow the time signatures and need no typing. Notes starting
at the same time line up across staves.

## LilyPond

stich writes absolute pitches, every duration and a bar check at every
bar:

```lilypond
\new Staff {
  \clef treble \key d \major \time 3/4 fis'4 a'4 <cis'' e''>4 ~ |
  <cis'' e''>2. |
  \bar "|."
}
```

It reads what it writes, plus what hand-written files often use:
`\relative`, `\fixed`, carried durations, variables, multi-bar rests
(`R1*4`), `\new PianoStaff`, `\new StaffGroup`, `\with { instrumentName
= ... }`, and `\header` fields, all of which are kept. Anything else —
several voices in a staff, slurs, dynamics, lyrics, other note-name
languages — is refused with its line number, so nothing is lost by
opening and saving. `\layout`, `\midi` and `\paper` blocks are not kept.

Menu → Save → Export PDF and Menu → Misc → Print (Ctrl-P) run LilyPond on
the score as shown; printing hands the PDF to the print command. Both
commands are set in `~/.config/stich/settings`:

```
lilypond lilypond
print lp -o print-scaling=none
```

In the browser they run too, on your own computer, once `wimp-agent`
runs there (see wimp's README); the score goes nowhere else. In
`~/.config/wimp/agent`:

```ini
[lilypond]
run = sandboxed

[print]
run = direct
command = lp -o print-scaling=none
call = {file}
```

Keep LilyPond sandboxed: a score can contain code, and LilyPond runs it.

## Not yet

Beams (notes have flags on screen; LilyPond beams them in print), slurs,
dynamics, articulations, several voices in one staff, lyrics, tuplets,
MIDI playback.

## Build & test

```sh
nix develop
just lint
just test
just run some.ly
just engrave some.ly out.ppm 1200
just roundtrip some.ly
```

## License

GPL-3.0-only, see [LICENSE](./LICENSE); trademark term and notices in
[NOTICE](./NOTICE). The bundled Spleen font is BSD-2, see
[LICENSE.spleen](./LICENSE.spleen). The music font is a subset of
[Bravura](https://github.com/steinbergmedia/bravura) by Steinberg, under
the SIL Open Font License; Bravura being a Reserved Font Name, the subset
is called Stich Music. See [LICENSE.stich-music](./LICENSE.stich-music);
`font/subset.py` makes it.
