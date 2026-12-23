// SPDX-License-Identifier: GPL-3.0-only
//! Files: opening and saving LilyPond files through wimp's file picker,
//! and choosing where an engraved PDF goes.

use std::path::PathBuf;

use wimp::canvas::{Canvas, Rect};
use wimp::filepicker::{FilePicker, PickEvent};
use wimp::filetype::Kind;
use wimp::input::Input;

use super::lilypond::Then;
use super::{Action, Editor};

/// What the chosen file is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Purpose {
    Save,
    Open,
    ExportPdf,
    /// Save, then close the window: the answer to the closing box.
    SaveAndClose,
}

/// Scores, which pickers list unless asked for all files.
const SCORES: Kind = Kind::Extension("ly");

impl Editor {
    /// Shows the picker for `purpose`, next to the score's file.
    pub(super) fn pick(&mut self, purpose: Purpose) -> Action {
        let current = self.doc.path.clone();
        let picker = match purpose {
            Purpose::Open => FilePicker::open(current.as_deref()).only(&[SCORES]),
            Purpose::Save | Purpose::SaveAndClose => {
                let path = current.unwrap_or_else(|| PathBuf::from("Untitled.ly"));
                FilePicker::save(Some(&path)).only(&[SCORES])
            }
            Purpose::ExportPdf => {
                let path = current.unwrap_or_else(|| PathBuf::from("Untitled.ly"));
                FilePicker::save(Some(&path.with_extension("pdf"))).only(&[Kind::Extension("pdf")])
            }
        };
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
            Purpose::Open => self.open_window(path),
            Purpose::Save => {
                self.doc.path = Some(path);
                self.save()
            }
            Purpose::SaveAndClose => {
                self.doc.path = Some(path);
                self.save_and_close()
            }
            Purpose::ExportPdf => self.engrave(Then::Keep(path)),
        }
    }

    pub(super) fn save(&mut self) -> Action {
        match self.doc.save() {
            Ok(path) => match wimp::store::download(&path) {
                Ok(()) => self.say(format!("Saved {}", path.display())),
                Err(e) => self.say(format!("Saved {}, not downloaded: {e}", path.display())),
            },
            Err(e) => self.say(format!("Not saved: {e}")),
        }
    }

    pub(super) fn draw_picker(&self, canvas: &mut Canvas) {
        if let Some((picker, _)) = &self.picker {
            let bounds = Rect::new(0, 0, self.furniture.w, self.furniture.h);
            picker.draw(canvas, bounds, &self.config.font);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Input, run_str, test_editor, typed};
    use super::*;
    use wimp::keymap::{Key, Stroke};

    #[test]
    fn save_and_open_through_the_picker() {
        let path = std::env::temp_dir().join(format!("rsscore-pick-{}.ly", std::process::id()));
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
        let mut fresh = test_editor();
        for (ed, untouched) in [(&mut ed, false), (&mut fresh, true)] {
            run_str(ed, "OPEN");
            typed(ed, &path.display().to_string());
            let window = match (untouched, ed.handle(Input::Key(Stroke::plain(Key::Return)))) {
                (true, Action::Replace(window)) | (false, Action::Open(window)) => window,
                (_, other) => panic!("untouched {untouched}: {other:?}"),
            };
            assert_eq!(window.title(), path.display().to_string());
        }
        let text = std::fs::read_to_string(&path).expect("saved");
        std::fs::remove_file(&path).expect("cleanup");
        assert!(text.contains("c''4 e''4 g''4"), "{text}");
    }
}
