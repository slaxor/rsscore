// SPDX-License-Identifier: GPL-3.0-only
//! The music: a score of staves, each a sequence of notes, rests and
//! changes of clef, key and time, in the terms LilyPond uses.

/// Note names in LilyPond's default (Dutch) spelling, C to B.
pub const STEP_NAMES: [char; 7] = ['c', 'd', 'e', 'f', 'g', 'a', 'b'];

/// Ticks in a whole note: a 32nd with two dots is still whole ticks.
pub const WHOLE: u32 = 256;

/// A pitch: `step` 0 (C) to 6 (B), `alter` in semitones (-2 to 2),
/// `octave` as LilyPond counts it: `c` is the C below middle C (0),
/// `c'` middle C (1), `c,` the C below that (-1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pitch {
    pub step: u8,
    pub alter: i8,
    pub octave: i8,
}

impl Pitch {
    pub const fn new(step: u8, alter: i8, octave: i8) -> Pitch {
        Pitch {
            step,
            alter,
            octave,
        }
    }

    /// Steps from LilyPond's `c`, ignoring accidentals.
    pub fn diatonic(self) -> i32 {
        i32::from(self.octave) * 7 + i32::from(self.step)
    }

    /// The pitch `steps` diatonic steps away, without accidental.
    pub fn from_diatonic(steps: i32) -> Pitch {
        Pitch::new(steps.rem_euclid(7) as u8, 0, steps.div_euclid(7) as i8)
    }

    /// The pitch of `step` nearest to `near`, as Sibelius picks the
    /// octave of a typed note.
    pub fn nearest(step: u8, near: Pitch) -> Pitch {
        let from = near.diatonic();
        let up = (i32::from(step) - from.rem_euclid(7)).rem_euclid(7);
        let steps = if up <= 3 { from + up } else { from + up - 7 };
        Pitch::from_diatonic(steps)
    }

    /// Semitones above LilyPond's `c`, for comparing pitches.
    pub fn semitones(self) -> i32 {
        const SCALE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
        i32::from(self.octave) * 12 + SCALE[usize::from(self.step)] + i32::from(self.alter)
    }
}

/// A note value: `log` 0 is a whole note, 1 a half, 2 a quarter, up to
/// 5, a 32nd; each dot adds half the value before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Duration {
    pub log: u8,
    pub dots: u8,
}

impl Duration {
    pub const QUARTER: Duration = Duration { log: 2, dots: 0 };
    /// The shortest value: a 32nd.
    pub const MAX_LOG: u8 = 5;

    pub const fn new(log: u8, dots: u8) -> Duration {
        Duration { log, dots }
    }

    /// Length in ticks, [`WHOLE`] to a whole note.
    pub fn ticks(self) -> u32 {
        let base = WHOLE >> self.log;
        (0..=u32::from(self.dots)).map(|d| base >> d).sum()
    }

    /// The value as LilyPond writes it: `4`, `8.`, `1`.
    pub fn lily(self) -> String {
        format!("{}{}", 1u32 << self.log, ".".repeat(usize::from(self.dots)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clef {
    Treble,
    Bass,
    Alto,
    Tenor,
}

impl Clef {
    pub const ALL: [Clef; 4] = [Clef::Treble, Clef::Bass, Clef::Alto, Clef::Tenor];

    pub fn name(self) -> &'static str {
        match self {
            Clef::Treble => "treble",
            Clef::Bass => "bass",
            Clef::Alto => "alto",
            Clef::Tenor => "tenor",
        }
    }

    /// The clef called `name`, with LilyPond's other names for them.
    pub fn parse(name: &str) -> Option<Clef> {
        match name {
            "treble" | "violin" | "G" | "G2" => Some(Clef::Treble),
            "bass" | "F" => Some(Clef::Bass),
            "alto" | "C" => Some(Clef::Alto),
            "tenor" => Some(Clef::Tenor),
            _ => None,
        }
    }

    /// The pitch on the middle line of the staff.
    pub fn middle(self) -> Pitch {
        match self {
            Clef::Treble => Pitch::new(6, 0, 1),
            Clef::Bass => Pitch::new(1, 0, 0),
            Clef::Alto => Pitch::new(0, 0, 1),
            Clef::Tenor => Pitch::new(5, 0, 0),
        }
    }
}

/// A key signature: sharps (positive) or flats (negative), and whether
/// the key is named as minor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Key {
    pub fifths: i8,
    pub minor: bool,
}

impl Key {
    /// The order sharps are added in; flats go the other way.
    pub const SHARPS: [u8; 7] = [3, 0, 4, 1, 5, 2, 6];

    /// The alteration the key gives `step`.
    pub fn alter(self, step: u8) -> i8 {
        let count = usize::from(self.fifths.unsigned_abs());
        let order = Key::SHARPS.iter();
        if self.fifths > 0 {
            i8::from(order.take(count).any(|&s| s == step))
        } else {
            -i8::from(order.rev().take(count).any(|&s| s == step))
        }
    }

    /// The tonic, as LilyPond names keys: `\key g \major`.
    pub fn tonic(self) -> Pitch {
        let major = (i32::from(self.fifths) * 4).rem_euclid(7) as u8;
        let step = if self.minor { (major + 5) % 7 } else { major };
        Pitch::new(step, self.alter(step), 0)
    }

    /// The key whose tonic is `tonic`, major or minor; `None` beyond
    /// seven sharps or flats.
    pub fn of(tonic: Pitch, minor: bool) -> Option<Key> {
        let major = if minor {
            Pitch::new((tonic.step + 2) % 7, 0, 0)
        } else {
            tonic
        };
        let alter = if minor {
            relative_major_alter(tonic)
        } else {
            tonic.alter
        };
        (-7..=7)
            .map(|fifths| Key {
                fifths,
                minor: false,
            })
            .find(|k| {
                let t = k.tonic();
                t.step == major.step && t.alter == alter
            })
            .map(|k| Key { minor, ..k })
    }
}

/// The alteration of the relative major's tonic of the minor key on
/// `tonic`: a minor third up.
fn relative_major_alter(tonic: Pitch) -> i8 {
    let up = Pitch::new((tonic.step + 2) % 7, 0, tonic.octave);
    let third = tonic.semitones() + 3 - up.semitones();
    let wrapped = if third > 6 { third - 12 } else { third };
    wrapped as i8
}

/// A time signature, `beats` of `unit` notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Time {
    pub beats: u8,
    pub unit: u8,
}

impl Time {
    pub const COMMON: Time = Time { beats: 4, unit: 4 };

    /// Ticks in a bar.
    pub fn bar(self) -> u32 {
        u32::from(self.beats) * (WHOLE / u32::from(self.unit.max(1)))
    }
}

/// One thing in a staff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A note or chord; `tie` ties it to the next one.
    Note {
        pitches: Vec<Pitch>,
        duration: Duration,
        tie: bool,
    },
    Rest(Duration),
    Clef(Clef),
    Key(Key),
    Time(Time),
}

impl Event {
    /// How long it lasts, in ticks; changes take no time.
    pub fn ticks(&self) -> u32 {
        match self {
            Event::Note { duration, .. } | Event::Rest(duration) => duration.ticks(),
            _ => 0,
        }
    }
}

/// A staff: a name to show before it and what it plays.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Staff {
    pub name: String,
    pub events: Vec<Event>,
}

impl Staff {
    /// A staff starting with `clef`.
    pub fn with_clef(clef: Clef) -> Staff {
        Staff {
            name: String::new(),
            events: vec![Event::Clef(clef)],
        }
    }

    /// The clef, key and time in force before event `at`.
    pub fn context(&self, at: usize) -> (Clef, Key, Time) {
        let mut context = (Clef::Treble, Key::default(), Time::COMMON);
        for e in &self.events[..at.min(self.events.len())] {
            match e {
                Event::Clef(c) => context.0 = *c,
                Event::Key(k) => context.1 = *k,
                Event::Time(t) => context.2 = *t,
                _ => {}
            }
        }
        context
    }

    /// The last pitch before event `at`, else the middle of the clef.
    pub fn pitch_before(&self, at: usize) -> Pitch {
        let before = &self.events[..at.min(self.events.len())];
        before
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::Note { pitches, .. } => pitches.first().copied(),
                _ => None,
            })
            .unwrap_or_else(|| self.context(at).0.middle())
    }

    /// Ticks from the start to event `at`.
    pub fn start_of(&self, at: usize) -> u32 {
        self.events[..at.min(self.events.len())]
            .iter()
            .map(Event::ticks)
            .sum()
    }

    /// Ticks the staff lasts.
    pub fn length(&self) -> u32 {
        self.events.iter().map(Event::ticks).sum()
    }
}

/// A whole piece.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    /// LilyPond's header fields in order: `title`, `composer` and any
    /// others the file had.
    pub header: Vec<(String, String)>,
    pub staves: Vec<Staff>,
    /// The staves are one instrument's (a piano's), joined by a brace.
    pub piano: bool,
}

impl Default for Score {
    fn default() -> Self {
        Score {
            header: Vec::new(),
            staves: vec![Staff {
                name: String::new(),
                events: vec![
                    Event::Clef(Clef::Treble),
                    Event::Key(Key::default()),
                    Event::Time(Time::COMMON),
                ],
            }],
            piano: false,
        }
    }
}

impl Score {
    /// When bars end, in ticks: by the time signatures of the first
    /// staff, which in LilyPond hold for every staff. The last is at or
    /// after the end of the longest staff.
    pub fn bar_times(&self) -> Vec<u32> {
        let end = self.staves.iter().map(Staff::length).max().unwrap_or(0);
        let changes: Vec<(u32, Time)> = self.staves.first().map_or(Vec::new(), |staff| {
            let mut t = 0;
            let mut changes = Vec::new();
            for e in &staff.events {
                if let Event::Time(time) = e {
                    changes.push((t, *time));
                }
                t += e.ticks();
            }
            changes
        });
        let mut bars = Vec::new();
        let (mut start, mut time) = (0, Time::COMMON);
        let mut changes = changes.into_iter().peekable();
        while start < end {
            while let Some((_, new)) = changes.next_if(|(at, _)| *at <= start) {
                time = new;
            }
            let bar = start + time.bar();
            let next = changes.peek().map_or(bar, |(at, _)| bar.min(*at));
            bars.push(next);
            start = next;
        }
        bars
    }

    /// The header field `name`, empty if missing.
    pub fn field(&self, name: &str) -> &str {
        self.header
            .iter()
            .find(|(n, _)| n == name)
            .map_or("", |(_, v)| v.as_str())
    }

    /// Sets header field `name`; an empty value removes it.
    pub fn set_field(&mut self, name: &str, value: &str) {
        let at = self.header.iter().position(|(n, _)| n == name);
        match (at, value.is_empty()) {
            (Some(i), true) => {
                self.header.remove(i);
            }
            (Some(i), false) => self.header[i].1 = value.into(),
            (None, false) => self.header.push((name.into(), value.into())),
            (None, true) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        let cases = [
            (Duration::new(0, 0), 256, "1"),
            (Duration::new(2, 0), 64, "4"),
            (Duration::new(2, 1), 96, "4."),
            (Duration::new(3, 2), 56, "8.."),
            (Duration::new(5, 0), 8, "32"),
        ];
        for (d, ticks, lily) in cases {
            assert_eq!((d.ticks(), d.lily().as_str()), (ticks, lily));
        }
    }

    #[test]
    fn typed_notes_go_to_the_nearest_octave() {
        let c1 = Pitch::new(0, 0, 1);
        let cases = [
            (4, c1, Pitch::new(4, 0, 0)),
            (2, c1, Pitch::new(2, 0, 1)),
            (5, c1, Pitch::new(5, 0, 0)),
            (3, c1, Pitch::new(3, 0, 1)),
            (6, c1, Pitch::new(6, 0, 0)),
            (0, Pitch::new(6, 0, 1), Pitch::new(0, 0, 2)),
        ];
        for (step, near, want) in cases {
            assert_eq!(Pitch::nearest(step, near), want, "{step} near {near:?}");
        }
    }

    #[test]
    fn keys_alter_steps_and_name_their_tonic() {
        let cases = [
            (0, false, Pitch::new(0, 0, 0)),
            (1, false, Pitch::new(4, 0, 0)),
            (-1, false, Pitch::new(3, 0, 0)),
            (-3, false, Pitch::new(2, -1, 0)),
            (0, true, Pitch::new(5, 0, 0)),
            (-1, true, Pitch::new(1, 0, 0)),
            (3, true, Pitch::new(3, 1, 0)),
            (6, false, Pitch::new(3, 1, 0)),
        ];
        for (fifths, minor, tonic) in cases {
            let key = Key { fifths, minor };
            assert_eq!(key.tonic(), tonic, "{key:?}");
            assert_eq!(Key::of(tonic, minor), Some(key), "{tonic:?} minor {minor}");
        }
        let d_major = Key {
            fifths: 2,
            minor: false,
        };
        assert_eq!(
            (0..7).map(|s| d_major.alter(s)).collect::<Vec<_>>(),
            [1, 0, 0, 1, 0, 0, 0]
        );
        let e_flat = Key {
            fifths: -3,
            minor: false,
        };
        assert_eq!(
            (0..7).map(|s| e_flat.alter(s)).collect::<Vec<_>>(),
            [0, 0, -1, 0, 0, -1, -1]
        );
    }

    #[test]
    fn bars_follow_the_first_staff() {
        let note = |log| Event::Rest(Duration::new(log, 0));
        let staff = |events: Vec<Event>| Staff {
            name: String::new(),
            events,
        };
        let cases = [
            (vec![staff(vec![note(1), note(1)])], vec![256]),
            (vec![staff(vec![note(1), note(0)])], vec![256, 512]),
            (vec![staff(vec![note(0), note(0)])], vec![256, 512]),
            (
                vec![staff(vec![
                    Event::Time(Time { beats: 3, unit: 4 }),
                    note(1),
                    note(1),
                ])],
                vec![192, 384],
            ),
            (
                vec![
                    staff(vec![
                        Event::Time(Time { beats: 3, unit: 4 }),
                        note(1),
                        note(2),
                    ]),
                    staff(vec![note(0), note(0)]),
                ],
                vec![192, 384, 576],
            ),
            (
                vec![staff(vec![
                    note(2),
                    Event::Time(Time { beats: 2, unit: 4 }),
                    note(1),
                ])],
                vec![64, 192],
            ),
        ];
        for (staves, bars) in cases {
            let score = Score {
                staves,
                ..Score::default()
            };
            assert_eq!(score.bar_times(), bars);
        }
    }

    #[test]
    fn staves_know_their_context() {
        let staff = Staff {
            name: String::new(),
            events: vec![
                Event::Clef(Clef::Bass),
                Event::Time(Time { beats: 3, unit: 4 }),
                Event::Rest(Duration::QUARTER),
                Event::Note {
                    pitches: vec![Pitch::new(4, 0, -1)],
                    duration: Duration::QUARTER,
                    tie: false,
                },
            ],
        };
        assert_eq!(staff.context(4).0, Clef::Bass);
        assert_eq!(staff.context(4).2.bar(), 192);
        assert_eq!(staff.pitch_before(3), Clef::Bass.middle());
        assert_eq!(staff.pitch_before(4), Pitch::new(4, 0, -1));
        assert_eq!((staff.start_of(3), staff.length()), (64, 128));
    }
}
