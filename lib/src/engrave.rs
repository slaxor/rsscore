// SPDX-License-Identifier: GPL-3.0-only
//! Engraving for the screen: the score laid out in systems that fill a
//! given width, as marks (music font glyphs, lines, ties and text) in
//! staff spaces, y down from the top left. LilyPond does the engraving
//! for print; this is for seeing and editing what is written.
//!
//! Notes starting at the same time line up across staves; space after a
//! note grows with the time to the next one. Systems break at bar lines
//! and are stretched to the full width, all but the last.

use std::collections::HashMap;

use crate::glyph;
use crate::music::{Clef, Duration, Event, Key, Pitch, Score, Time, WHOLE};

/// Gap at the left and right of the page.
pub const MARGIN: f64 = 2.0;
/// From one staff's top line to the next one's in a system.
const STAFF_DISTANCE: f64 = 11.0;
/// Between the bottom staff of one system and the top of the next.
const SYSTEM_GAP: f64 = 9.0;
/// Above the first system, for what reaches above its staff.
const FIRST_SYSTEM_GAP: f64 = 4.0;
const STEM_LENGTH: f64 = 3.5;
const HEAD_WIDTH: f64 = 1.18;
/// Where stems meet black and half noteheads (SMuFL anchors).
const STEM_UP_Y: f64 = 0.168;
const ACCIDENTAL_GAP: f64 = 0.25;
const CLEF_WIDTH: f64 = 3.6;
const TIME_WIDTH: f64 = 2.6;
/// Sharp and flat positions on the treble staff, in steps from the
/// middle line, in the order they are added.
const SHARP_STEPS: [i32; 7] = [4, 1, 5, 2, -1, 3, 0];
const FLAT_STEPS: [i32; 7] = [0, 3, -1, 2, -2, 1, -3];
/// Tenor clef sharps break the pattern to stay on the staff.
const TENOR_SHARP_STEPS: [i32; 7] = [-2, 2, -1, 3, 0, 4, 1];

/// Something to draw.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A music font glyph with its origin at `x, y`, `scale` times its
    /// size (1 on a staff whose spaces are 1).
    Glyph {
        ch: char,
        x: f64,
        y: f64,
        scale: f64,
    },
    Line {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        width: f64,
    },
    /// A tie from `x0` to `x1` at height `y`, bowing up or down.
    Tie { x0: f64, x1: f64, y: f64, up: bool },
    /// Text with its top left at `x, y`; `centre` centres it on `x`,
    /// `right` ends it at `x`.
    Text {
        x: f64,
        y: f64,
        text: String,
        align: Align,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// Where an event of a staff is, for the caret and clicks: the caret
/// before event `event` stands at `x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub staff: usize,
    pub event: usize,
    pub x: f64,
    /// The staff's top line.
    pub top: f64,
}

/// A laid out score.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub marks: Vec<Mark>,
    pub slots: Vec<Slot>,
    pub height: f64,
}

impl Layout {
    /// The slot for the caret before `event` of `staff`; past the end,
    /// the last slot of the staff.
    pub fn slot(&self, staff: usize, event: usize) -> Option<Slot> {
        let mut of_staff = self.slots.iter().filter(|s| s.staff == staff);
        of_staff
            .clone()
            .find(|s| s.event == event)
            .or_else(|| of_staff.next_back())
            .copied()
    }

    /// The slot nearest to `x, y`, for a click.
    pub fn nearest(&self, x: f64, y: f64) -> Option<Slot> {
        let distance = |s: &Slot| {
            let dy = (y - (s.top + 2.0)).abs();
            (dy / 6.0).floor() * 1000.0 + (x - s.x).abs()
        };
        self.slots
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .copied()
    }
}

/// One moment of the score: what each staff has there.
#[derive(Clone, Debug, Default)]
struct Column {
    time: u32,
    /// A bar line comes before the column.
    bar: bool,
    /// Per staff: the changes and the note or rest at this moment, as
    /// event indices.
    changes: Vec<Vec<usize>>,
    notes: Vec<Option<usize>>,
    /// Space for changes, accidentals, the notes, and after them.
    change_width: f64,
    /// Space for time signature changes alone: at the start of a
    /// system, clefs and keys are shown before the first column.
    time_width: f64,
    before: f64,
    after: f64,
}

/// The score laid out `width` staff spaces wide.
pub fn layout(score: &Score, width: f64) -> Layout {
    let mut out = Layout::default();
    let y = header(score, width, MARGIN, &mut out.marks);
    let mut y = y + FIRST_SYSTEM_GAP;
    let columns = columns(score);
    let indent = names_width(score);
    let systems = break_systems(score, &columns, width - 2.0 * MARGIN - indent);
    let last = systems.len().saturating_sub(1);
    let mut accidentals = Accidentals::new(score.staves.len());
    let mut open_ties: Vec<Option<OpenTie>> = vec![None; score.staves.len()];
    for (n, range) in systems.iter().enumerate() {
        let left = MARGIN + if n == 0 { indent } else { 0.0 };
        let system = System {
            score,
            columns: &columns[range.clone()],
            top: y,
            left,
            width: width - MARGIN - left,
            stretch: n != last,
            first: n == 0,
            last: n == last,
        };
        system.draw(&mut out, &mut accidentals, &mut open_ties);
        y += system.height() + SYSTEM_GAP;
    }
    if columns.is_empty() {
        y += STAFF_DISTANCE;
    }
    out.height = y;
    out
}

/// Title and composer above the music; returns where the music starts.
fn header(score: &Score, width: f64, y: f64, marks: &mut Vec<Mark>) -> f64 {
    let (title, composer) = (score.field("title"), score.field("composer"));
    if title.is_empty() && composer.is_empty() {
        return y;
    }
    if !title.is_empty() {
        marks.push(Mark::Text {
            x: width / 2.0,
            y,
            text: title.into(),
            align: Align::Centre,
        });
    }
    if !composer.is_empty() {
        marks.push(Mark::Text {
            x: width - MARGIN,
            y: y + 2.5,
            text: composer.into(),
            align: Align::Right,
        });
    }
    y + 7.0
}

/// Room for staff names before the first system.
fn names_width(score: &Score) -> f64 {
    let longest = score
        .staves
        .iter()
        .map(|s| s.name.chars().count())
        .max()
        .unwrap_or(0);
    if longest == 0 {
        0.0
    } else {
        longest as f64 * 1.1 + 1.5
    }
}

/// The moments of the score with what each staff has at them.
fn columns(score: &Score) -> Vec<Column> {
    let staves = score.staves.len();
    let mut by_time: HashMap<u32, Column> = HashMap::new();
    for (s, staff) in score.staves.iter().enumerate() {
        let mut t = 0;
        for (i, e) in staff.events.iter().enumerate() {
            let column = by_time.entry(t).or_insert_with(|| Column {
                time: t,
                changes: vec![Vec::new(); staves],
                notes: vec![None; staves],
                ..Column::default()
            });
            match e {
                Event::Note { .. } | Event::Rest(_) => column.notes[s] = Some(i),
                _ => column.changes[s].push(i),
            }
            t += e.ticks();
        }
    }
    let mut columns: Vec<Column> = by_time.into_values().collect();
    columns.sort_by_key(|c| c.time);
    let bars = score.bar_times();
    for column in &mut columns {
        column.bar = column.time > 0 && bars.contains(&column.time);
    }
    let times: Vec<u32> = columns.iter().map(|c| c.time).collect();
    for (n, column) in columns.iter_mut().enumerate() {
        let next = times.get(n + 1).copied();
        measure(score, column, next);
    }
    columns
}

/// Sets the widths of `column`, the next one starting at `next`.
fn measure(score: &Score, column: &mut Column, next: Option<u32>) {
    let mut change_width: f64 = 0.0;
    let mut time_width: f64 = 0.0;
    let mut before: f64 = 0.0;
    let mut dotted = false;
    for (s, staff) in score.staves.iter().enumerate() {
        let width: f64 = column.changes[s]
            .iter()
            .map(|&i| match &staff.events[i] {
                Event::Clef(_) => CLEF_WIDTH,
                Event::Key(k) => key_width(*k),
                Event::Time(_) => TIME_WIDTH,
                _ => 0.0,
            })
            .sum();
        change_width = change_width.max(width);
        let times = column.changes[s]
            .iter()
            .filter(|&&i| matches!(staff.events[i], Event::Time(_)));
        time_width = time_width.max(times.count() as f64 * TIME_WIDTH);
        if let Some(Event::Note {
            pitches, duration, ..
        }) = column.notes[s].map(|i| &staff.events[i])
        {
            let any_alter = pitches.iter().any(|p| p.alter != 0);
            before = before.max(if any_alter { 1.4 } else { 0.3 });
            dotted |= duration.dots > 0;
        }
    }
    let gap = next.map_or(WHOLE / 4, |n| n - column.time);
    column.change_width = change_width;
    column.time_width = time_width;
    column.before = before.max(0.3);
    column.after =
        HEAD_WIDTH + 1.0 + 2.4 * (f64::from(gap) / 64.0).powf(0.6) + if dotted { 0.6 } else { 0.0 };
}

fn key_width(k: Key) -> f64 {
    f64::from(k.fifths.unsigned_abs()) * 1.0 + 1.0
}

/// Columns per system: whole bars, as many as fit in `width`.
fn break_systems(score: &Score, columns: &[Column], width: f64) -> Vec<std::ops::Range<usize>> {
    let mut systems = Vec::new();
    let mut start = 0;
    let mut used = start_width(score, columns, 0);
    let mut bar_start = 0;
    for (n, c) in columns.iter().enumerate() {
        if c.bar {
            bar_start = n;
        }
        let w = c.change_width + c.before + c.after + if c.bar { 1.0 } else { 0.0 };
        if used + w > width && bar_start > start {
            systems.push(start..bar_start);
            start = bar_start;
            used = start_width(score, columns, start)
                + columns[start..n]
                    .iter()
                    .map(|c| c.change_width + c.before + c.after)
                    .sum::<f64>();
        }
        used += w;
    }
    if start < columns.len() || systems.is_empty() {
        systems.push(start..columns.len());
    }
    systems
}

/// Room for the clefs and keys at the start of a system.
fn start_width(score: &Score, columns: &[Column], at: usize) -> f64 {
    let time = columns.get(at).map_or(0, |c| c.time);
    score
        .staves
        .iter()
        .map(|staff| 1.0 + CLEF_WIDTH + key_width(starting(staff, time).1))
        .fold(0.0, f64::max)
}

/// Clef, key and time a system starting at `time` shows: with the
/// changes at `time`.
fn starting(staff: &crate::music::Staff, time: u32) -> (Clef, Key, Time) {
    let mut t = 0;
    for (i, e) in staff.events.iter().enumerate() {
        if t > time || (t == time && e.ticks() > 0) {
            return staff.context(i);
        }
        t += e.ticks();
    }
    staff.context(staff.events.len())
}

/// Which accidentals are in force in the bar, and which pitches the
/// last note tied on, per staff.
struct Accidentals {
    bar: Vec<HashMap<i32, i8>>,
    tied: Vec<Vec<Pitch>>,
}

impl Accidentals {
    fn new(staves: usize) -> Accidentals {
        Accidentals {
            bar: vec![HashMap::new(); staves],
            tied: vec![Vec::new(); staves],
        }
    }

    fn new_bar(&mut self) {
        self.bar.iter_mut().for_each(HashMap::clear);
    }

    /// Whether `p` needs an accidental shown in `staff` under `key`:
    /// not when tied over from the note before. Remembers it for the
    /// rest of the bar.
    fn shown(&mut self, staff: usize, key: Key, p: Pitch) -> bool {
        let state = &mut self.bar[staff];
        let expected = state
            .get(&p.diatonic())
            .copied()
            .unwrap_or(key.alter(p.step));
        state.insert(p.diatonic(), p.alter);
        p.alter != expected && !self.tied[staff].contains(&p)
    }

    /// The note just drawn in `staff` ties these pitches on.
    fn tie(&mut self, staff: usize, pitches: &[Pitch], tie: bool) {
        self.tied[staff] = if tie { pitches.to_vec() } else { Vec::new() };
    }
}

/// A tie waiting for its next note: where it starts (`None`: at the
/// start of the system, continued from the one before), its height
/// from the staff's top line, and its direction.
#[derive(Clone, Copy, Debug)]
struct OpenTie {
    x: Option<f64>,
    dy: f64,
    up: bool,
}

struct System<'a> {
    score: &'a Score,
    columns: &'a [Column],
    top: f64,
    left: f64,
    width: f64,
    stretch: bool,
    first: bool,
    last: bool,
}

impl System<'_> {
    fn height(&self) -> f64 {
        (self.score.staves.len().max(1) - 1) as f64 * STAFF_DISTANCE + 4.0
    }

    fn staff_top(&self, s: usize) -> f64 {
        self.top + s as f64 * STAFF_DISTANCE
    }

    fn right(&self) -> f64 {
        self.left + self.width
    }

    /// Space for column `n`'s changes in this system.
    fn changes_width(&self, n: usize) -> f64 {
        let c = &self.columns[n];
        if n == 0 { c.time_width } else { c.change_width }
    }

    fn draw(&self, out: &mut Layout, accidentals: &mut Accidentals, ties: &mut [Option<OpenTie>]) {
        let start = self.left + start_width(self.score, self.columns, 0);
        let mut x = start;
        let natural: f64 = (0..self.columns.len())
            .map(|n| self.changes_width(n) + self.columns[n].before + self.columns[n].after)
            .sum::<f64>()
            + self.columns.iter().filter(|c| c.bar).count() as f64;
        let end = if self.last {
            (start + natural + 1.0).min(self.right())
        } else {
            self.right()
        };
        self.staves(out, end);
        let note_space: f64 = self.columns.iter().map(|c| c.after).sum();
        let spare = (self.right() - start - natural - 0.5).max(0.0);
        let stretch = if self.stretch && note_space > 0.0 {
            1.0 + spare / note_space
        } else {
            1.0
        };
        for (n, column) in self.columns.iter().enumerate() {
            if column.bar {
                self.barline(out, x + 0.5);
                accidentals.new_bar();
                x += 1.0;
            }
            let changes = self.changes_width(n);
            for s in 0..self.score.staves.len() {
                self.column_of_staff(out, column, s, (n == 0, changes), x, accidentals, ties);
            }
            x += changes + column.before + column.after * stretch;
        }
        self.finish(out, x, ties);
    }

    /// Staff lines, names, the system's bracket line and brace, and the
    /// clefs and keys it starts with.
    fn staves(&self, out: &mut Layout, end: f64) {
        let staves = self.score.staves.len();
        let time = self.columns.first().map_or(0, |c| c.time);
        for (s, staff) in self.score.staves.iter().enumerate() {
            let top = self.staff_top(s);
            for line in 0..5 {
                let y = top + f64::from(line);
                out.marks
                    .push(line_mark(self.left, y, end, y, glyph::STAFF_LINE));
            }
            if self.first && !staff.name.is_empty() {
                out.marks.push(Mark::Text {
                    x: self.left - 1.0,
                    y: top + 1.2,
                    text: staff.name.clone(),
                    align: Align::Right,
                });
            }
            let (clef, key, _) = starting(staff, time);
            clef_marks(&mut out.marks, clef, self.left + 1.0, top);
            key_marks(&mut out.marks, key, clef, self.left + 1.0 + CLEF_WIDTH, top);
        }
        if staves > 1 {
            let bottom = self.staff_top(staves - 1) + 4.0;
            out.marks.push(line_mark(
                self.left,
                self.top,
                self.left,
                bottom,
                glyph::THIN_BARLINE,
            ));
            if self.score.piano {
                out.marks.push(Mark::Glyph {
                    ch: glyph::BRACE,
                    x: self.left - 1.0,
                    y: bottom,
                    scale: (bottom - self.top) / 4.0,
                });
            }
        }
    }

    /// One staff's part of a column at `x`: its changes, then its note
    /// or rest. Clefs and keys of a system's first column are shown at
    /// its start instead.
    #[allow(clippy::too_many_arguments)]
    fn column_of_staff(
        &self,
        out: &mut Layout,
        column: &Column,
        s: usize,
        (first_column, changes_width): (bool, f64),
        x: f64,
        accidentals: &mut Accidentals,
        ties: &mut [Option<OpenTie>],
    ) {
        let staff = &self.score.staves[s];
        let top = self.staff_top(s);
        let mut cx = x;
        for &i in &column.changes[s] {
            let shown_at_start =
                first_column && matches!(staff.events[i], Event::Clef(_) | Event::Key(_));
            out.slots.push(Slot {
                staff: s,
                event: i,
                x: if shown_at_start { self.left + 1.0 } else { cx },
                top,
            });
            if shown_at_start {
                continue;
            }
            let (clef, _, _) = staff.context(i);
            cx += match &staff.events[i] {
                Event::Clef(c) => {
                    clef_marks(&mut out.marks, *c, cx, top);
                    CLEF_WIDTH
                }
                Event::Key(k) => {
                    key_marks(&mut out.marks, *k, clef, cx, top);
                    key_width(*k)
                }
                Event::Time(t) => {
                    time_marks(&mut out.marks, *t, cx, top);
                    TIME_WIDTH
                }
                _ => 0.0,
            };
        }
        let Some(i) = column.notes[s] else {
            return;
        };
        let head_x = x + changes_width + column.before;
        out.slots.push(Slot {
            staff: s,
            event: i,
            x: head_x - column.before.min(0.6),
            top,
        });
        let (clef, key, _) = staff.context(i);
        let placed = event_marks(
            &mut out.marks,
            &staff.events[i],
            head_x,
            top,
            (clef, key, s),
            accidentals,
        );
        if let Some(tie) = ties[s].take() {
            let x0 = tie
                .x
                .unwrap_or(self.left + start_width(self.score, self.columns, 0) - 0.5);
            out.marks.push(Mark::Tie {
                x0,
                x1: head_x - 0.15,
                y: top + tie.dy,
                up: tie.up,
            });
        }
        ties[s] = placed.map(|(dy, up)| OpenTie {
            x: Some(head_x + HEAD_WIDTH + 0.15),
            dy,
            up,
        });
    }

    /// The caret slots at the end of each staff, ties running on into
    /// the next system, and the closing bar line.
    fn finish(&self, out: &mut Layout, x: f64, ties: &mut [Option<OpenTie>]) {
        let right = self.right();
        for (s, staff) in self.score.staves.iter().enumerate() {
            let top = self.staff_top(s);
            let next = self
                .columns
                .iter()
                .rev()
                .find_map(|c| c.notes[s])
                .map_or(staff.events.len(), |i| i + 1);
            let event = if self.last { staff.events.len() } else { next };
            out.slots.push(Slot {
                staff: s,
                event,
                x: x.min(right - 0.6),
                top,
            });
            if let Some(tie) = ties[s].as_mut().filter(|_| !self.last) {
                if let Some(x0) = tie.x {
                    out.marks.push(Mark::Tie {
                        x0,
                        x1: right - 0.3,
                        y: top + tie.dy,
                        up: tie.up,
                    });
                }
                tie.x = None;
            }
        }
        if self.last {
            let bottom = self.staff_top(self.score.staves.len().max(1) - 1) + 4.0;
            let end = (x + 1.0).min(right);
            out.marks.push(line_mark(
                end - 1.0,
                self.top,
                end - 1.0,
                bottom,
                glyph::THIN_BARLINE,
            ));
            out.marks.push(line_mark(
                end - 0.25,
                self.top,
                end - 0.25,
                bottom,
                glyph::THICK_BARLINE,
            ));
        } else {
            self.barline(out, right);
        }
    }

    /// A bar line at `x` through each staff, or the whole system of a
    /// piano.
    fn barline(&self, out: &mut Layout, x: f64) {
        let staves = self.score.staves.len();
        if self.score.piano {
            let bottom = self.staff_top(staves - 1) + 4.0;
            out.marks
                .push(line_mark(x, self.top, x, bottom, glyph::THIN_BARLINE));
            return;
        }
        for s in 0..staves {
            let top = self.staff_top(s);
            out.marks
                .push(line_mark(x, top, x, top + 4.0, glyph::THIN_BARLINE));
        }
    }
}

fn line_mark(x0: f64, y0: f64, x1: f64, y1: f64, width: f64) -> Mark {
    Mark::Line {
        x0,
        y0,
        x1,
        y1,
        width,
    }
}

/// Height on the staff of a position `steps` from the middle line.
fn step_y(top: f64, steps: i32) -> f64 {
    top + 2.0 - f64::from(steps) / 2.0
}

fn clef_marks(marks: &mut Vec<Mark>, clef: Clef, x: f64, top: f64) {
    let (ch, line) = match clef {
        Clef::Treble => (glyph::G_CLEF, 3.0),
        Clef::Bass => (glyph::F_CLEF, 1.0),
        Clef::Alto => (glyph::C_CLEF, 2.0),
        Clef::Tenor => (glyph::C_CLEF, 1.0),
    };
    marks.push(Mark::Glyph {
        ch,
        x: x + 0.5,
        y: top + line,
        scale: 1.0,
    });
}

/// The offset of a clef's key signature from the treble one, in steps.
fn clef_shift(clef: Clef) -> i32 {
    match clef {
        Clef::Treble => 0,
        Clef::Bass => -2,
        Clef::Alto => -1,
        Clef::Tenor => 1,
    }
}

fn key_marks(marks: &mut Vec<Mark>, key: Key, clef: Clef, x: f64, top: f64) {
    let count = usize::from(key.fifths.unsigned_abs());
    let (ch, steps) = match (key.fifths > 0, clef) {
        (true, Clef::Tenor) => (glyph::SHARP, TENOR_SHARP_STEPS),
        (true, _) => (glyph::SHARP, SHARP_STEPS.map(|s| s + clef_shift(clef))),
        (false, _) => (glyph::FLAT, FLAT_STEPS.map(|s| s + clef_shift(clef))),
    };
    for (n, step) in steps.into_iter().take(count).enumerate() {
        marks.push(Mark::Glyph {
            ch,
            x: x + 0.3 + n as f64,
            y: step_y(top, step),
            scale: 1.0,
        });
    }
}

fn time_marks(marks: &mut Vec<Mark>, time: Time, x: f64, top: f64) {
    let symbol = match (time.beats, time.unit) {
        (4, 4) => Some(glyph::COMMON_TIME),
        (2, 2) => Some(glyph::CUT_TIME),
        _ => None,
    };
    if let Some(ch) = symbol {
        marks.push(Mark::Glyph {
            ch,
            x: x + 0.5,
            y: top + 2.0,
            scale: 1.0,
        });
        return;
    }
    for (value, y) in [(time.beats, top + 1.0), (time.unit, top + 3.0)] {
        let digits = value.to_string();
        let width = digits.len() as f64 * 1.8;
        for (n, d) in digits.chars().enumerate() {
            let ch = glyph::time_digit(d);
            marks.push(Mark::Glyph {
                ch,
                x: x + 0.4 + (TIME_WIDTH - 0.8 - width) / 2.0 + n as f64 * 1.8,
                y,
                scale: 1.0,
            });
        }
    }
}

/// The marks of a note or rest with its noteheads at `x`, on staff
/// `staff` under `clef` and `key`; for a tied note, the tie's height
/// from the top line and whether it bows up.
fn event_marks(
    marks: &mut Vec<Mark>,
    event: &Event,
    x: f64,
    top: f64,
    (clef, key, staff): (Clef, Key, usize),
    accidentals: &mut Accidentals,
) -> Option<(f64, bool)> {
    match event {
        Event::Rest(d) => {
            accidentals.tie(staff, &[], false);
            rest_marks(marks, *d, x, top);
            None
        }
        Event::Note {
            pitches,
            duration,
            tie,
        } => {
            let middle = clef.middle().diatonic();
            let mut steps: Vec<(i32, Pitch)> = pitches
                .iter()
                .map(|p| (p.diatonic() - middle, *p))
                .collect();
            steps.sort_by_key(|(s, _)| *s);
            let (low, high) = (steps[0].0, steps[steps.len() - 1].0);
            let down = low + high >= 0;
            let mut acc_column = 0.0;
            let mut last_acc: Option<i32> = None;
            for &(step, pitch) in steps.iter().rev() {
                if accidentals.shown(staff, key, pitch) {
                    if last_acc.is_some_and(|l| l - step < 6) {
                        acc_column += 1.1;
                    } else {
                        acc_column = 0.0;
                    }
                    last_acc = Some(step);
                    marks.push(Mark::Glyph {
                        ch: glyph::accidental(pitch.alter),
                        x: x - ACCIDENTAL_GAP - 1.0 - acc_column,
                        y: step_y(top, step),
                        scale: 1.0,
                    });
                }
            }
            let head = glyph::notehead(duration.log);
            let order: Vec<(i32, Pitch)> = if down {
                steps.iter().rev().copied().collect()
            } else {
                steps.clone()
            };
            let mut previous: Option<(i32, bool)> = None;
            for (step, _) in &order {
                let flipped = previous.is_some_and(|(p, f)| (p - step).abs() == 1 && !f);
                previous = Some((*step, flipped));
                let offset = match (flipped, down) {
                    (false, _) => 0.0,
                    (true, false) => HEAD_WIDTH - glyph::STEM,
                    (true, true) => -(HEAD_WIDTH - glyph::STEM),
                };
                marks.push(Mark::Glyph {
                    ch: head,
                    x: x + offset,
                    y: step_y(top, *step),
                    scale: 1.0,
                });
                ledger_marks(marks, *step, x + offset, top);
                for d in 0..duration.dots {
                    let dot_y = step_y(top, *step) - if step % 2 == 0 { 0.5 } else { 0.0 };
                    let dot_x = x + HEAD_WIDTH + 0.4 + f64::from(d) * 0.6 + offset.max(0.0);
                    marks.push(Mark::Glyph {
                        ch: glyph::DOT,
                        x: dot_x,
                        y: dot_y,
                        scale: 1.0,
                    });
                }
            }
            if duration.log >= 1 {
                stem_marks(marks, *duration, x, top, low, high, down);
            }
            accidentals.tie(staff, pitches, *tie);
            let tie_step = if down { high } else { low };
            let dy = step_y(0.0, tie_step) + if down { -0.7 } else { 0.7 };
            tie.then_some((dy, down))
        }
        _ => None,
    }
}

fn ledger_marks(marks: &mut Vec<Mark>, step: i32, x: f64, top: f64) {
    let lines: Vec<i32> = if step >= 6 {
        (6..=step).step_by(2).collect()
    } else if step <= -6 {
        (step..=-6).filter(|s| s % 2 == 0).collect()
    } else {
        Vec::new()
    };
    for line in lines {
        let y = step_y(top, line);
        marks.push(line_mark(
            x - 0.4,
            y,
            x + HEAD_WIDTH + 0.4,
            y,
            glyph::LEDGER,
        ));
    }
}

fn stem_marks(
    marks: &mut Vec<Mark>,
    duration: Duration,
    x: f64,
    top: f64,
    low: i32,
    high: i32,
    down: bool,
) {
    let extra = f64::from(duration.log.saturating_sub(3)) * 0.75;
    let (stem_x, from, to) = if down {
        let start = step_y(top, high) + STEM_UP_Y;
        let end = (step_y(top, low) + STEM_LENGTH + extra).max(top + 2.0);
        (x + glyph::STEM / 2.0, start, end)
    } else {
        let start = step_y(top, low) - STEM_UP_Y;
        let end = (step_y(top, high) - STEM_LENGTH - extra).min(top + 2.0);
        (x + HEAD_WIDTH - glyph::STEM / 2.0, start, end)
    };
    marks.push(line_mark(stem_x, from, stem_x, to, glyph::STEM));
    if let Some(ch) = glyph::flag(duration.log, down) {
        marks.push(Mark::Glyph {
            ch,
            x: stem_x - glyph::STEM / 2.0,
            y: to,
            scale: 1.0,
        });
    }
}

fn rest_marks(marks: &mut Vec<Mark>, d: Duration, x: f64, top: f64) {
    let y = if d.log == 0 { top + 1.0 } else { top + 2.0 };
    marks.push(Mark::Glyph {
        ch: glyph::rest(d.log),
        x,
        y,
        scale: 1.0,
    });
    for n in 0..d.dots {
        marks.push(Mark::Glyph {
            ch: glyph::DOT,
            x: x + 1.6 + f64::from(n) * 0.6,
            y: top + 1.5,
            scale: 1.0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lily;

    fn laid(src: &str, width: f64) -> (Score, Layout) {
        let score = lily::read(src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let layout = layout(&score, width);
        (score, layout)
    }

    fn glyphs(layout: &Layout, ch: char) -> usize {
        layout
            .marks
            .iter()
            .filter(|m| matches!(m, Mark::Glyph { ch: c, .. } if *c == ch))
            .count()
    }

    #[test]
    fn notes_at_the_same_time_line_up_across_staves() {
        let (_, l) = laid(
            "<< \\new Staff { c'4 d'2 e'4 } \\new Staff { c2 d4 e4 } >>",
            100.0,
        );
        let x = |staff, event| l.slot(staff, event).expect("a slot").x;
        assert_eq!(x(0, 0), x(1, 0), "both start together");
        assert_eq!(x(0, 2), x(1, 2), "e' and e both on beat 4");
        assert!(x(1, 1) > x(0, 1), "d after d'");
    }

    #[test]
    fn accidentals_follow_key_bar_and_ties() {
        let cases = [
            ("{ \\key d \\major fis'4 fis' f' f' }", glyph::NATURAL, 1),
            (
                "{ \\key d \\major fis'4 f' f' f' | fis'1 }",
                glyph::SHARP,
                2,
            ),
            ("{ \\key d \\major fis'4 f' fis' f' }", glyph::SHARP, 2 + 1),
            ("{ c'4 cis' cis' c' }", glyph::SHARP, 1),
            ("{ c'4 cis' cis' c' }", glyph::NATURAL, 1),
            ("{ c'2. cis'4 ~ | cis'1 }", glyph::SHARP, 1),
        ];
        for (src, ch, count) in cases {
            let (_, l) = laid(src, 200.0);
            assert_eq!(glyphs(&l, ch), count, "{src}");
        }
    }

    #[test]
    fn long_music_breaks_into_systems_at_bars() {
        let src = format!("{{ {} }}", "c'4 d' e' f' ".repeat(12));
        let (_, wide) = laid(&src, 400.0);
        let (_, narrow) = laid(&src, 60.0);
        let systems = |l: &Layout| {
            let mut tops: Vec<i64> = l.slots.iter().map(|s| (s.top * 10.0) as i64).collect();
            tops.dedup();
            tops.len()
        };
        assert_eq!(systems(&wide), 1);
        assert!(systems(&narrow) >= 3, "{}", systems(&narrow));
        assert!(narrow.height > wide.height);
        let bar_lines = |l: &Layout| {
            l.marks
                .iter()
                .filter(|m| {
                    matches!(m, Mark::Line { x0, x1, width, .. }
                        if *width == glyph::THIN_BARLINE && x0 == x1)
                })
                .count()
        };
        assert_eq!(
            bar_lines(&wide),
            11 + 1,
            "between the bars and before the final one"
        );
    }

    #[test]
    fn every_event_and_the_end_have_a_slot() {
        let (score, l) = laid(
            "<< \\new Staff { \\clef bass c4 r4 <c e>2 } \\new Staff { R1 } >>",
            120.0,
        );
        for (s, staff) in score.staves.iter().enumerate() {
            for event in 0..=staff.events.len() {
                let slot = l.slot(s, event).expect("a slot");
                assert!(
                    slot.staff == s && slot.event == event,
                    "{s} {event}: {slot:?}"
                );
            }
        }
    }

    #[test]
    fn four_four_shows_as_common_time() {
        let (_, common) = laid("{ \\time 4/4 c'1 }", 100.0);
        let (_, three) = laid("{ \\time 3/4 c'2. }", 100.0);
        assert_eq!(glyphs(&common, glyph::COMMON_TIME), 1);
        assert_eq!(glyphs(&three, glyph::time_digit('3')), 1);
    }
}
