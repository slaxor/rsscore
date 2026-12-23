// SPDX-License-Identifier: GPL-3.0-only
//! Engraves a LilyPond file as rsscore shows it, into a PPM image.
//! `cargo run -p rsscore --example engrave -- in.ly out.ppm [pixels]`

use std::error::Error;

use rsscore::engrave;
use rsscore::glyph::Glyphs;
use rsscore::render::{self, View};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, rest @ ..] = args.as_slice() else {
        return Err("usage: engrave in.ly out.ppm [pixels]".into());
    };
    let width: u32 = rest.first().map_or(Ok(1000), |w| w.parse())?;
    let score = rsscore::lily::read(&std::fs::read_to_string(input)?)?;
    let k = 8.0;
    let layout = engrave::layout(&score, f64::from(width) / k);
    let height = (layout.height * k).ceil() as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height.max(1)).ok_or("image too large")?;
    pixmap.fill(tiny_skia::Color::WHITE);
    let view = View {
        k,
        left: 0.0,
        top: 0.0,
    };
    render::render(&layout, &Glyphs::load(), &mut pixmap.as_mut(), view);
    let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
    for px in pixmap.data().chunks(4) {
        ppm.extend_from_slice(&px[..3]);
    }
    std::fs::write(output, ppm)?;
    Ok(())
}
