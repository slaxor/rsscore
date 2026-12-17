// SPDX-License-Identifier: GPL-3.0-only
//! Engraving with LilyPond, for PDF files and printing. LilyPond runs on
//! a copy of the score in a temporary file, so what is printed is what
//! is shown, saved or not.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Action, Editor};
use crate::lily;

impl Editor {
    /// Has LilyPond engrave the score into the PDF file `pdf`.
    pub(super) fn engrave(&self, pdf: &Path) -> Result<(), String> {
        let source = temp_path("ly");
        std::fs::write(&source, lily::write(&self.doc.score))
            .map_err(|e| format!("{}: {e}", source.display()))?;
        let lilypond = self.config.settings.borrow().lilypond.clone();
        let result = run(
            &lilypond,
            &[&format!("--output={}", pdf.with_extension("").display())],
            &source,
        );
        if let Err(e) = std::fs::remove_file(&source) {
            eprintln!("stich: {}: {e}", source.display());
        }
        result
    }

    /// Engraves the score and hands the PDF to the print command.
    pub(super) fn print(&mut self) -> Action {
        let pdf = temp_path("pdf");
        let printed = self.engrave(&pdf).and_then(|()| {
            let print = self.config.settings.borrow().print.clone();
            run(&print, &[], &pdf)
        });
        if pdf.exists()
            && let Err(e) = std::fs::remove_file(&pdf)
        {
            eprintln!("stich: {}: {e}", pdf.display());
        }
        match printed {
            Ok(()) => self.say("Printed"),
            Err(e) => self.say(e),
        }
    }
}

/// A file for this process in the temporary directory.
fn temp_path(extension: &str) -> PathBuf {
    std::env::temp_dir().join(format!("stich-{}.{extension}", std::process::id()))
}

/// Runs `command` (words split at spaces) with `args` and `file`; on
/// failure the last line it wrote to stderr.
fn run(command: &str, args: &[&str], file: &Path) -> Result<(), String> {
    let mut words = command.split_whitespace();
    let program = words.next().ok_or("No command in the settings")?;
    let out = Command::new(program)
        .args(words)
        .args(args)
        .arg(file)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let last = err
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("failed");
    Err(format!("{program}: {last}"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::super::test_editor;
    use super::*;

    #[test]
    fn engraving_failures_name_the_program() {
        let cases = [
            ("true", Ok(())),
            ("stich-no-such-lilypond", Err("stich-no-such-lilypond: ")),
            ("false", Err("false: failed")),
        ];
        for (command, want) in cases {
            let ed = test_editor();
            ed.config.settings.borrow_mut().lilypond = command.into();
            let got = ed.engrave(&temp_path("test.pdf"));
            match (got, want) {
                (Ok(()), Ok(())) => {}
                (Err(e), Err(start)) => assert!(e.starts_with(start), "{command}: {e}"),
                (got, want) => panic!("{command}: {got:?}, wanted {want:?}"),
            }
        }
    }
}
