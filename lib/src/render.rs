// SPDX-License-Identifier: GPL-3.0-only
//! Drawing a laid out score into a pixmap with tiny-skia: glyphs, lines
//! and ties. Text marks are left to the window, which has the toolkit
//! font.

use tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, PixmapMut, Stroke, Transform};

use crate::engrave::{Layout, Mark};
use crate::glyph::Glyphs;

/// Thickness of a tie in the middle, in staff spaces.
const TIE_MIDDLE: f32 = 0.22;

/// Where the score goes: `k` pixels per staff space, and the staff
/// space coordinates shown at the pixmap's top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub k: f64,
    pub left: f64,
    pub top: f64,
}

impl View {
    fn transform(&self) -> Transform {
        let k = self.k as f32;
        Transform::from_row(
            k,
            0.0,
            0.0,
            k,
            -(self.left * self.k) as f32,
            -(self.top * self.k) as f32,
        )
    }

    /// Pixel of staff space point `x, y`.
    pub fn px(&self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.left) * self.k, (y - self.top) * self.k)
    }

    /// Staff space point of pixel `x, y`.
    pub fn at(&self, x: f64, y: f64) -> (f64, f64) {
        (x / self.k + self.left, y / self.k + self.top)
    }
}

/// Draws the marks of `layout` other than text in black.
pub fn render(layout: &Layout, glyphs: &Glyphs, pixmap: &mut PixmapMut, view: View) {
    let mut paint = Paint::default();
    paint.set_color(Color::BLACK);
    paint.anti_alias = true;
    let base = view.transform();
    let height = f64::from(pixmap.height()) / view.k;
    let shown = |y0: f64, y1: f64| y1 >= view.top - 8.0 && y0 <= view.top + height + 8.0;
    for mark in &layout.marks {
        match *mark {
            Mark::Glyph { ch, x, y, scale } if shown(y - 8.0 * scale, y + 8.0 * scale) => {
                if let Some(path) = glyphs.get(ch) {
                    let place = Transform::from_row(
                        scale as f32,
                        0.0,
                        0.0,
                        scale as f32,
                        x as f32,
                        y as f32,
                    );
                    pixmap.fill_path(
                        path,
                        &paint,
                        FillRule::Winding,
                        base.pre_concat(place),
                        None,
                    );
                }
            }
            Mark::Line {
                x0,
                y0,
                x1,
                y1,
                width,
            } if shown(y0.min(y1), y0.max(y1)) => {
                let mut b = PathBuilder::new();
                b.move_to(x0 as f32, y0 as f32);
                b.line_to(x1 as f32, y1 as f32);
                if let Some(path) = b.finish() {
                    let stroke = Stroke {
                        width: width as f32,
                        line_cap: LineCap::Butt,
                        ..Stroke::default()
                    };
                    pixmap.stroke_path(&path, &paint, &stroke, base, None);
                }
            }
            Mark::Tie { x0, x1, y, up } if shown(y - 2.0, y + 2.0) => {
                if let Some(path) = tie(x0 as f32, x1 as f32, y as f32, up) {
                    pixmap.fill_path(&path, &paint, FillRule::Winding, base, None);
                }
            }
            _ => {}
        }
    }
}

/// A tie as a filled crescent from `x0` to `x1`.
fn tie(x0: f32, x1: f32, y: f32, up: bool) -> Option<tiny_skia::Path> {
    let length = x1 - x0;
    if length <= 0.0 {
        return None;
    }
    let sign = if up { -1.0 } else { 1.0 };
    let height = (0.12 * length + 0.4).min(1.4) * sign;
    let (a, b) = (x0 + length / 4.0, x1 - length / 4.0);
    let inner = y + height;
    let outer = inner + TIE_MIDDLE * sign;
    let mut p = PathBuilder::new();
    p.move_to(x0, y);
    p.cubic_to(a, inner, b, inner, x1, y);
    p.cubic_to(b, outer, a, outer, x0, y);
    p.close();
    p.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    #[test]
    fn marks_land_where_the_view_puts_them() {
        let layout = Layout {
            marks: vec![
                Mark::Line {
                    x0: 1.0,
                    y0: 2.0,
                    x1: 9.0,
                    y1: 2.0,
                    width: 0.5,
                },
                Mark::Glyph {
                    ch: crate::glyph::notehead(2),
                    x: 4.0,
                    y: 5.0,
                    scale: 1.0,
                },
            ],
            ..Layout::default()
        };
        let mut pixmap = Pixmap::new(100, 100).expect("a pixmap");
        let view = View {
            k: 10.0,
            left: 0.0,
            top: 0.0,
        };
        render(&layout, &Glyphs::load(), &mut pixmap.as_mut(), view);
        let alpha = |x: u32, y: u32| pixmap.pixel(x, y).map_or(0, |p| p.alpha());
        assert_eq!(alpha(50, 20), 255, "the line");
        assert_eq!(alpha(50, 30), 0, "nothing between");
        assert_eq!(alpha(46, 50), 255, "the notehead");
        assert_eq!(view.at(46.0, 50.0), (4.6, 5.0));
    }

    #[test]
    fn ties_bow_their_way() {
        let up = tie(0.0, 4.0, 0.0, true).expect("a tie").bounds();
        let down = tie(0.0, 4.0, 0.0, false).expect("a tie").bounds();
        assert!(up.bottom() <= 0.01 && up.top() < -0.5, "{up:?}");
        assert!(down.top() >= -0.01 && down.bottom() > 0.5, "{down:?}");
    }
}
