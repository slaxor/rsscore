//! Files: opening and saving LilyPond files through wimp's file picker,
//! and engraving with LilyPond for PDF files and printing. LilyPond runs
//! on a copy of the score in a temporary file, so what is printed is
//! what is shown, saved or not.

use std::path::{Path, PathBuf};
use std::process::Command;

use wimp::canvas::{Canvas, Rect};
use wimp::filepicker::{FilePicker, PickEvent};
use wimp::input::Input;

use super::{Action, Editor};
use crate::lily;

/// What the chosen file is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Purpose {
    Save,
    Open,
    ExportPdf,
}

impl Editor {
    /// Shows the picker for `purpose`, next to the score's file.
    pub(super) fn pick(&mut self, purpose: Purpose) -> Action {
        let current = self.doc.path.clone();
        let picker = match purpose {
            Purpose::Open => FilePicker::open(current.as_deref()),
            Purpose::Save => {
                let path = current.unwrap_or_else(|| PathBuf::from("Untitled.ly"));
                FilePicker::save(Some(&path))
            }
            Purpose::ExportPdf => {
                let path = current.unwrap_or_else(|| PathBuf::from("Untitled.ly"));
                FilePicker::save(Some(&path.with_extension("pdf")))
            }
        };
        self.popups.close();
        self.prompt = None;
        self.picker = Some((picker, purpose));
        Action::Redraw
    }

    /// Input while the picker is open; `None` when it is not.
    pub(super) fn picker_input(&mut self, input: Input) -> Option<Action> {
        let (picker, purpose) = self.picker.as_mut()?;
        let purpose = *purpose;
        let bounds = Rect::new(0, 0, self.furniture.w, self.furniture.h);
        Some(match picker.handle(input, bounds, &self.config.font) {
            PickEvent::None => Action::None,
            PickEvent::Redraw => Action::Redraw,
            PickEvent::Cancelled => {
                self.picker = None;
                Action::Redraw
            }
            PickEvent::Chosen(path) => {
                self.picker = None;
                Action::Redraw.and(self.picked(purpose, path))
            }
        })
    }

    fn picked(&mut self, purpose: Purpose, path: PathBuf) -> Action {
        match purpose {
            Purpose::Open => Action::Open(path),
            Purpose::Save => {
                self.doc.path = Some(path);
                self.save()
            }
            Purpose::ExportPdf => match self.engrave(&path) {
                Ok(()) => self.say(format!("Engraved {}", path.display())),
                Err(e) => self.say(e),
            },
        }
    }

    pub(super) fn save(&mut self) -> Action {
        match self.doc.save() {
            Ok(path) => self.say(format!("Saved {}", path.display())),
            Err(e) => self.say(format!("Not saved: {e}")),
        }
    }

    /// Has LilyPond engrave the score into the PDF file `pdf`.
    fn engrave(&self, pdf: &Path) -> Result<(), String> {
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

    pub(super) fn draw_picker(&self, canvas: &mut Canvas) {
        if let Some((picker, _)) = &self.picker {
            let bounds = Rect::new(0, 0, self.furniture.w, self.furniture.h);
            picker.draw(canvas, bounds, &self.config.font);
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

#[cfg(test)]
mod tests {
    use super::super::{Input, run_str, test_editor, typed};
    use super::*;
    use wimp::keymap::{Key, Stroke};

    #[test]
    fn save_and_open_through_the_picker() {
        let path = std::env::temp_dir().join(format!("stich-pick-{}.ly", std::process::id()));
        let mut ed = test_editor();
        typed(&mut ed, "ceg");
        run_str(&mut ed, "QUICKSAVE");
        assert!(ed.picker.is_some(), "untitled scores ask for a name");
        ed.handle(Input::Key(Stroke {
            key: Key::Char('u'),
            ctrl: true,
            shift: false,
        }));
        typed(&mut ed, &path.display().to_string());
        ed.handle(Input::Key(Stroke::plain(Key::Return)));
        assert!(path.is_file());
        run_str(&mut ed, "OPEN");
        typed(&mut ed, &path.display().to_string());
        let opened = ed.handle(Input::Key(Stroke::plain(Key::Return)));
        let text = std::fs::read_to_string(&path).expect("saved");
        std::fs::remove_file(&path).expect("cleanup");
        assert_eq!(opened, Action::Open(path));
        assert!(text.contains("c''4 e''4 g''4"), "{text}");
    }

    #[cfg(unix)]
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
