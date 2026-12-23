// SPDX-License-Identifier: GPL-3.0-only
//! The music font: SMuFL code points of the glyphs rsscore draws, line
//! thicknesses from Bravura's engraving defaults, and the glyph outlines.
//! The font is a subset of Bravura (SIL Open Font License), renamed as
//! the licence asks; `font/subset.py` makes it.

use std::collections::HashMap;

use tiny_skia::{Path, PathBuilder};

/// The bundled font.
pub const FONT: &[u8] = include_bytes!("../assets/stich-music.otf");
/// Font units in a staff space: SMuFL fonts are four spaces to the em.
const UNITS_PER_SPACE: f32 = 250.0;

pub const BRACE: char = '\u{E000}';
pub const G_CLEF: char = '\u{E050}';
pub const C_CLEF: char = '\u{E05C}';
pub const F_CLEF: char = '\u{E062}';
pub const DOT: char = '\u{E1E7}';
/// C for 4/4 and the struck C for 2/2, as LilyPond prints them.
pub const COMMON_TIME: char = '\u{E08A}';
pub const CUT_TIME: char = '\u{E08B}';
pub const FLAT: char = '\u{E260}';
pub const NATURAL: char = '\u{E261}';
pub const SHARP: char = '\u{E262}';
pub const DOUBLE_SHARP: char = '\u{E263}';
pub const DOUBLE_FLAT: char = '\u{E264}';

/// Line thicknesses in staff spaces.
pub const STAFF_LINE: f64 = 0.13;
pub const STEM: f64 = 0.12;
pub const LEDGER: f64 = 0.16;
pub const THIN_BARLINE: f64 = 0.16;
pub const THICK_BARLINE: f64 = 0.5;

/// The notehead of a value: whole, half, or black.
pub fn notehead(log: u8) -> char {
    match log {
        0 => '\u{E0A2}',
        1 => '\u{E0A3}',
        _ => '\u{E0A4}',
    }
}

/// The flag of an 8th to a 32nd, `None` for longer notes.
pub fn flag(log: u8, down: bool) -> Option<char> {
    let n = u32::from(log.checked_sub(3)?.min(2));
    char::from_u32(0xE240 + 2 * n + u32::from(down))
}

/// The rest of a value, whole to 32nd.
pub fn rest(log: u8) -> char {
    char::from_u32(0xE4E3 + u32::from(log.min(5))).unwrap_or('\u{E4E5}')
}

pub fn accidental(alter: i8) -> char {
    match alter {
        2 => DOUBLE_SHARP,
        1 => SHARP,
        -1 => FLAT,
        -2 => DOUBLE_FLAT,
        _ => NATURAL,
    }
}

/// A time signature digit.
pub fn time_digit(d: char) -> char {
    d.to_digit(10)
        .and_then(|n| char::from_u32(0xE080 + n))
        .unwrap_or('\u{E080}')
}

/// Glyph outlines in staff spaces, y down, origin at the glyph's origin.
pub struct Glyphs(HashMap<char, Path>);

impl Glyphs {
    /// The outlines of every glyph in the bundled font.
    pub fn load() -> Glyphs {
        let face = ttf_parser::Face::parse(FONT, 0).expect("the bundled font parses");
        let mut glyphs = HashMap::new();
        let mut points = Vec::new();
        if let Some(table) = face.tables().cmap {
            for sub in table.subtables {
                sub.codepoints(|cp| points.push(cp));
            }
        }
        for cp in points {
            let Some(ch) = char::from_u32(cp) else {
                continue;
            };
            let Some(id) = face.glyph_index(ch) else {
                continue;
            };
            let mut outline = Outline(PathBuilder::new());
            if face.outline_glyph(id, &mut outline).is_some()
                && let Some(path) = outline.0.finish()
            {
                glyphs.insert(ch, path);
            }
        }
        Glyphs(glyphs)
    }

    pub fn get(&self, ch: char) -> Option<&Path> {
        self.0.get(&ch)
    }
}

/// Collects a glyph outline, scaled to staff spaces and turned y down.
struct Outline(PathBuilder);

impl Outline {
    fn at(x: f32, y: f32) -> (f32, f32) {
        (x / UNITS_PER_SPACE, -y / UNITS_PER_SPACE)
    }
}

impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = Outline::at(x, y);
        self.0.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = Outline::at(x, y);
        self.0.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (Outline::at(x1, y1), Outline::at(x, y));
        self.0.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) =
            (Outline::at(x1, y1), Outline::at(x2, y2), Outline::at(x, y));
        self.0.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.0.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_drawn_is_in_the_font() {
        let glyphs = Glyphs::load();
        let mut wanted = vec![BRACE, G_CLEF, C_CLEF, F_CLEF, DOT, COMMON_TIME, CUT_TIME];
        wanted.extend((0..=5).map(rest));
        wanted.extend((0..=2).map(notehead));
        wanted.extend(
            (3..=5)
                .flat_map(|log| [flag(log, false), flag(log, true)])
                .flatten(),
        );
        wanted.extend((-2..=2).map(accidental));
        wanted.extend(('0'..='9').map(time_digit));
        for ch in wanted {
            assert!(glyphs.get(ch).is_some(), "U+{:04X}", u32::from(ch));
        }
    }

    #[test]
    fn noteheads_are_a_staff_space_high() {
        let glyphs = Glyphs::load();
        let b = glyphs.get(notehead(2)).expect("black notehead").bounds();
        assert!((b.height() - 1.0).abs() < 0.05, "{b:?}");
        assert!((b.width() - 1.18).abs() < 0.05, "{b:?}");
    }
}
