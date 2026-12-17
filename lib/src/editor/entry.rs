// SPDX-License-Identifier: GPL-3.0-only
//! Typing music, the way Sibelius takes it from the keypad: letters
//! enter notes at the octave nearest to the note before (the first one
//! nearest to the middle of the staff), Shift and a letter adds a note
//! above to the chord, 0 a rest, 1 to 6 choose the value of the notes
//! to come (32nd to whole) and `.` dots it; 7, 8 and 9 make the note
//! before the caret natural, sharp or flat, `~` ties it.

use super::{Action, Caret, Editor};
use crate::music::{Duration, Event, Pitch, STEP_NAMES};

impl Editor {
    /// Handles a typed character.
    pub(super) fn typed(&mut self, c: char) -> Action {
        let step = |c: char| STEP_NAMES.iter().position(|&n| n == c).map(|s| s as u8);
        match c {
            'a'..='g' => step(c).map_or(Action::None, |s| self.enter_note(s)),
            'A'..='G' => {
                step(c.to_ascii_lowercase()).map_or(Action::None, |s| self.add_to_chord(s))
            }
            '0' => self.enter_rest(),
            '1'..='6' => self.set_value(b'6' - c as u8),
            '7' => self.alter_last(|_| 0),
            '8' => self.alter_last(|a| (a + 1).min(2)),
            '9' => self.alter_last(|a| (a - 1).max(-2)),
            '.' => self.toggle_dot(),
            '~' => self.toggle_tie(),
            _ => Action::None,
        }
    }

    /// The pitch `step` gets at the caret: its octave nearest to `near`,
    /// its accidental from the key.
    fn pitch_at_caret(&self, step: u8, near: Pitch) -> Pitch {
        let staff = &self.doc.score.staves[self.caret.staff];
        let (_, key, _) = staff.context(self.caret.event);
        Pitch {
            alter: key.alter(step),
            ..Pitch::nearest(step, near)
        }
    }

    fn insert(&mut self, event: Event) -> Action {
        let Caret { staff, event: at } = self.caret;
        self.doc.edit(|s| s.staves[staff].events.insert(at, event));
        self.caret.event += 1;
        Action::Redraw
    }

    fn enter_note(&mut self, step: u8) -> Action {
        let near = self.doc.score.staves[self.caret.staff].pitch_before(self.caret.event);
        let pitch = self.pitch_at_caret(step, near);
        self.insert(Event::Note {
            pitches: vec![pitch],
            duration: self.duration,
            tie: false,
        })
    }

    pub(super) fn enter_rest(&mut self) -> Action {
        self.insert(Event::Rest(self.duration))
    }

    /// Adds `step` above the highest note of the chord before the caret.
    fn add_to_chord(&mut self, step: u8) -> Action {
        let Some(Event::Note { pitches, .. }) = self.event_before() else {
            return self.say("Shift and a letter add to the note before the caret");
        };
        let top = pitches.iter().map(|p| p.diatonic()).max().unwrap_or(0);
        let up = (i32::from(step) - top.rem_euclid(7) + 6).rem_euclid(7) + 1;
        let pitch = self.pitch_at_caret(step, Pitch::from_diatonic(top + up));
        self.change_before(|e| {
            if let Event::Note { pitches, .. } = e {
                pitches.push(pitch);
            }
        })
    }

    /// The value 0 (whole) to 5 (32nd) for the notes to come.
    pub(super) fn set_value(&mut self, log: u8) -> Action {
        self.duration = Duration::new(log.min(Duration::MAX_LOG), 0);
        Action::Redraw
    }

    /// Dots the notes to come, or stops dotting them.
    pub(super) fn toggle_dot(&mut self) -> Action {
        self.duration.dots = u8::from(self.duration.dots == 0);
        Action::Redraw
    }

    /// Changes the accidental of every note of the chord before the
    /// caret.
    pub(super) fn alter_last(&mut self, alter: impl Fn(i8) -> i8) -> Action {
        self.change_pitches(|p| Pitch {
            alter: alter(p.alter),
            ..p
        })
    }

    pub(super) fn toggle_tie(&mut self) -> Action {
        if !matches!(self.event_before(), Some(Event::Note { .. })) {
            return self.say("No note before the caret to tie");
        }
        self.change_before(|e| {
            if let Event::Note { tie, .. } = e {
                *tie = !*tie;
            }
        })
    }

    /// Moves the chord before the caret by `steps` diatonic steps,
    /// accidentals following the key; octaves keep them.
    pub(super) fn move_pitch(&mut self, steps: i32) -> Action {
        let staff = &self.doc.score.staves[self.caret.staff];
        let (_, key, _) = staff.context(self.caret.event);
        self.change_pitches(|p| {
            let moved = Pitch::from_diatonic(p.diatonic() + steps);
            let alter = if steps % 7 == 0 {
                p.alter
            } else {
                key.alter(moved.step)
            };
            Pitch { alter, ..moved }
        })
    }

    fn change_pitches(&mut self, change: impl Fn(Pitch) -> Pitch) -> Action {
        if !matches!(self.event_before(), Some(Event::Note { .. })) {
            return self.say("No note before the caret");
        }
        self.change_before(|e| {
            if let Event::Note { pitches, .. } = e {
                pitches.iter_mut().for_each(|p| *p = change(*p));
            }
        })
    }

    pub(super) fn event_before(&self) -> Option<&Event> {
        let at = self.caret.event.checked_sub(1)?;
        self.doc.score.staves[self.caret.staff].events.get(at)
    }

    /// Changes the event before the caret, if there is one.
    fn change_before(&mut self, change: impl FnOnce(&mut Event)) -> Action {
        let Some(at) = self.caret.event.checked_sub(1) else {
            return Action::None;
        };
        let staff = self.caret.staff;
        self.doc.edit(|s| change(&mut s.staves[staff].events[at]));
        Action::Redraw
    }

    /// Deletes the event before the caret (`back`) or at it.
    pub(super) fn delete(&mut self, back: bool) -> Action {
        let Caret { staff, event } = self.caret;
        let at = if back {
            event.checked_sub(1)
        } else {
            Some(event)
        };
        let len = self.doc.score.staves[staff].events.len();
        let Some(at) = at.filter(|&a| a < len) else {
            return Action::None;
        };
        self.doc.edit(|s| {
            s.staves[staff].events.remove(at);
        });
        self.caret.event = at;
        Action::Redraw
    }

    /// Moves the caret by `by` events within its staff.
    pub(super) fn move_caret(&mut self, by: isize) -> Action {
        let len = self.doc.score.staves[self.caret.staff].events.len();
        self.caret.event = self.caret.event.saturating_add_signed(by).min(len);
        Action::Redraw
    }

    /// Moves the caret to the staff `by` away, to the note or rest
    /// starting at the same time or the first after it.
    pub(super) fn move_staff(&mut self, by: isize) -> Action {
        let staves = &self.doc.score.staves;
        let target = self
            .caret
            .staff
            .saturating_add_signed(by)
            .min(staves.len() - 1);
        let time = staves[self.caret.staff].start_of(self.caret.event);
        let events = &staves[target].events;
        let mut t = 0;
        let mut at = events.len();
        for (i, e) in events.iter().enumerate() {
            if t >= time && e.ticks() > 0 {
                at = i;
                break;
            }
            t += e.ticks();
        }
        self.caret = Caret {
            staff: target,
            event: at,
        };
        Action::Redraw
    }
}

#[cfg(test)]
mod tests {
    use super::super::{run_str, test_editor, typed};
    use crate::lily;
    use crate::music::Event;

    /// The music of the first staff after the opening clef, key and time,
    /// as LilyPond writes it, after `commands` and typing `keys`.
    fn music(commands: &str, keys: &str) -> String {
        let mut ed = test_editor();
        for command in commands.lines().filter(|l| !l.is_empty()) {
            run_str(&mut ed, command);
        }
        typed(&mut ed, keys);
        let text = lily::write(&ed.doc.score);
        let start = text.find("\\time 4/4").expect("the time") + "\\time 4/4".len();
        let end = text[start..]
            .find("\n  }")
            .map_or(text.len(), |e| start + e);
        let words: Vec<&str> = text[start..end]
            .split_whitespace()
            .filter(|w| !matches!(*w, "|" | "\\bar" | "\"|.\""))
            .collect();
        words.join(" ")
    }

    #[test]
    fn typing_enters_music() {
        let cases = [
            ("", "cdefgabc", "c''4 d''4 e''4 f''4 g''4 a''4 b''4 c'''4"),
            ("", "cgc", "c''4 g'4 c''4"),
            ("", "5c3d.e", "c''2 d''8 e''8."),
            ("", "3c", "c''8"),
            ("", "c8e9g7", "cis''4 ees''4 g''4"),
            ("", "0c40", "r4 c''4 r4"),
            ("", "cEG", "<c'' e'' g''>4"),
            ("", "c~c", "c''4 ~ c''4"),
            ("CLEF \"bass\"", "c", "\\clef bass c4"),
            ("KEY \"d major\"", "fc", "\\key d \\major fis'4 cis'4"),
        ];
        for (commands, keys, want) in cases {
            assert_eq!(music(commands, keys), want, "{keys}");
        }
    }

    #[test]
    fn editing_the_note_before_the_caret() {
        let mut ed = test_editor();
        typed(&mut ed, "ce");
        run_str(&mut ed, "PITCHUP");
        run_str(&mut ed, "OCTAVEUP");
        run_str(&mut ed, "LEFT");
        run_str(&mut ed, "PITCHDOWN");
        let notes: Vec<String> = ed.doc.score.staves[0]
            .events
            .iter()
            .filter_map(|e| match e {
                Event::Note { pitches, .. } => Some(lily::pitch_text(pitches[0])),
                _ => None,
            })
            .collect();
        assert_eq!(notes, ["b'", "f'''"]);
        run_str(&mut ed, "DELETEBACK");
        run_str(&mut ed, "DELETE");
        assert_eq!(
            ed.doc.score.staves[0].events.len(),
            3,
            "clef, key and time left"
        );
    }

    #[test]
    fn the_caret_keeps_its_time_between_staves() {
        let mut ed = test_editor();
        typed(&mut ed, "5cd");
        run_str(&mut ed, "STAFFADD \"bass\"");
        typed(&mut ed, "ef");
        run_str(&mut ed, "STAFFUP");
        assert_eq!((ed.caret.staff, ed.caret.event), (0, 5), "at the end");
        run_str(&mut ed, "LEFT");
        run_str(&mut ed, "STAFFDOWN");
        assert_eq!(
            (ed.caret.staff, ed.caret.event),
            (1, 4),
            "at the second half note"
        );
    }
}
