// SPDX-License-Identifier: GPL-3.0-only
//! Reads LilyPond files and writes them back as rsscore does, to stdout.
//! `cargo run -p rsscore --example roundtrip -- file.ly...`

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    for path in std::env::args().skip(1) {
        let score = rsscore::lily::read(&std::fs::read_to_string(&path)?)
            .map_err(|e| format!("{path}: {e}"))?;
        print!("{}", rsscore::lily::write(&score));
    }
    Ok(())
}
