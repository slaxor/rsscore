// SPDX-License-Identifier: GPL-3.0-only
//! Engraving with LilyPond, for PDF files and printing. LilyPond works
//! on a copy of the score in the background, so what is printed is what
//! was shown when it started, saved or not.

use std::path::{Path, PathBuf};

use wimp::program::{Event, Program, Running};
use wimp::store;

use super::{Action, Editor};
use crate::lily;

/// The programs, by their names in wimp-agent's configuration.
const LILYPOND: &str = "lilypond";
const PRINT: &str = "print";
const SCORE: &str = "score.ly";
const PDF: &str = "score.pdf";

/// A program at work for the window.
pub(super) struct Job {
    name: &'static str,
    running: Running,
    then: Then,
    pdf: Vec<u8>,
    errors: Vec<u8>,
}

/// What to do when the program is done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Then {
    /// Keep LilyPond's PDF as this file.
    Keep(PathBuf),
    /// Hand it to the print command.
    Print,
    /// Say that it is printed.
    Printed,
}

impl Editor {
    /// Has LilyPond engrave the score.
    pub(super) fn engrave(&mut self, then: Then) -> Action {
        if self.job.is_some() {
            return self.say("LilyPond is still at work");
        }
        let command = words(&self.config.settings.borrow().lilypond);
        let lilypond = Program::new(LILYPOND)
            .command(command)
            .args(["--output=score", SCORE])
            .input(SCORE, lily::write(&self.doc.score))
            .output(PDF);
        self.work(LILYPOND, lilypond, then, "Engraving...")
    }

    fn print(&mut self, pdf: Vec<u8>) -> Action {
        let command = words(&self.config.settings.borrow().print);
        let print = Program::new(PRINT)
            .command(command)
            .args([PDF])
            .input(PDF, pdf);
        self.work(PRINT, print, Then::Printed, "Printing...")
    }

    fn work(&mut self, name: &'static str, program: Program, then: Then, doing: &str) -> Action {
        match program.start() {
            Ok(running) => {
                self.job = Some(Job {
                    name,
                    running,
                    then,
                    pdf: Vec::new(),
                    errors: Vec::new(),
                });
                self.say(doing)
            }
            Err(e) => self.say(e.to_string()),
        }
    }

    /// Takes in what the program did since the last time.
    pub(super) fn follow_job(&mut self) -> Action {
        let Some(mut job) = self.job.take() else {
            return Action::None;
        };
        for event in job.running.events() {
            match event {
                Event::Out(_) => {}
                Event::Err(bytes) => job.errors.extend(bytes),
                Event::Output(file) => job.pdf = file.bytes,
                Event::Ended(Ok(())) => return self.finish(job.then, job.pdf),
                Event::Ended(Err(e)) => {
                    return self.say(format!("{}: {}", job.name, last_line(&job.errors, &e)));
                }
            }
        }
        self.job = Some(job);
        Action::None
    }

    fn finish(&mut self, then: Then, pdf: Vec<u8>) -> Action {
        match then {
            Then::Print => self.print(pdf),
            Then::Printed => self.say("Printed"),
            Then::Keep(path) => match keep(&path, &pdf) {
                Ok(()) => self.say(format!("Engraved {}", path.display())),
                Err(e) => self.say(format!("{}: {e}", path.display())),
            },
        }
    }
}

/// Writes the PDF; in the browser it is downloaded as well.
fn keep(path: &Path, pdf: &[u8]) -> std::io::Result<()> {
    store::write(path, pdf)?;
    store::download(path)
}

/// A command from the settings, split at spaces.
fn words(command: &str) -> Vec<String> {
    command.split_whitespace().map(Into::into).collect()
}

/// The last line a program wrote to say what is wrong, else `otherwise`.
fn last_line(errors: &[u8], otherwise: &str) -> String {
    let errors = String::from_utf8_lossy(errors);
    let last = errors.lines().rev().find(|l| !l.trim().is_empty());
    last.unwrap_or(otherwise).to_owned()
}

#[cfg(all(test, unix))]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::{test_editor, typed};
    use super::*;

    /// An editor with some notes and these commands in its settings.
    fn editor(lilypond: &str, print: &str) -> Editor {
        let mut ed = test_editor();
        typed(&mut ed, "ceg");
        let mut settings = ed.config.settings.borrow_mut();
        settings.lilypond = lilypond.into();
        settings.print = print.into();
        drop(settings);
        ed
    }

    /// What the status line says once nothing is at work any more.
    fn said(ed: &mut Editor) -> String {
        let start = Instant::now();
        while ed.job.is_some() {
            assert!(start.elapsed() < Duration::from_secs(20), "still at work");
            ed.follow_job();
            std::thread::sleep(Duration::from_millis(2));
        }
        ed.message.clone().unwrap_or_default()
    }

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("rsscore-{}-{name}", std::process::id()))
    }

    /// A program in the temporary directory: `body` in a shell.
    fn script(name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = temp(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("written");
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(&path, mode).expect("made a program");
        path
    }

    #[test]
    fn failures_name_the_program() {
        let cases = [
            ("no-such-lilypond", "no-such-lilypond: No such file"),
            ("false", "lilypond: exit status: 1"),
            ("true", "lilypond: score.pdf: No such file"),
            ("", "no command to run"),
        ];
        for (lilypond, want) in cases {
            let mut ed = editor(lilypond, "true");
            ed.engrave(Then::Print);
            let said = said(&mut ed);
            assert!(said.starts_with(want), "{lilypond:?}: {said}");
        }
    }

    #[test]
    fn the_score_becomes_a_file_or_goes_to_the_printer() {
        let lilypond = script("lilypond", "sleep 0.05; cp score.ly score.pdf");
        let paper = temp("paper");
        let print = script("print", &format!("cp \"$1\" {}", paper.display()));
        let pdf = temp("score.pdf");
        let cases = [
            (
                Then::Keep(pdf.clone()),
                &pdf,
                format!("Engraved {}", pdf.display()),
            ),
            (Then::Print, &paper, "Printed".to_owned()),
        ];
        for (then, file, want) in cases {
            let mut ed = editor(
                &lilypond.display().to_string(),
                &print.display().to_string(),
            );
            ed.engrave(then.clone());
            assert_eq!(ed.message.as_deref(), Some("Engraving..."), "at once");
            ed.engrave(then.clone());
            assert_eq!(ed.message.as_deref(), Some("LilyPond is still at work"));
            assert_eq!(said(&mut ed), want, "{then:?}");
            let text = std::fs::read_to_string(file).expect("the score");
            assert!(text.contains("c''4 e''4 g''4"), "{then:?}: {text}");
        }
        for file in [&lilypond, &print, &pdf, &paper] {
            std::fs::remove_file(file).expect("cleanup");
        }
    }
}
