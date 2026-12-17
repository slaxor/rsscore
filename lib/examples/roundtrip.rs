// SPDX-License-Identifier: GPL-3.0-only
//! Reads LilyPond files and writes them back as stich does, to stdout.
//! `cargo run -p stich --example roundtrip -- file.ly...`

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    for path in std::env::args().skip(1) {
        let score = stich::lily::read(&std::fs::read_to_string(&path)?)
            .map_err(|e| format!("{path}: {e}"))?;
        print!("{}", stich::lily::write(&score));
    }
    Ok(())
}
