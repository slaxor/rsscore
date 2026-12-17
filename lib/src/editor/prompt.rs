// SPDX-License-Identifier: GPL-3.0-only
//! The status line as a prompt: keys, time signatures and names, typed
//! into a text field after the question.

use wimp::canvas::Rect;
use wimp::field::TextField;
use wimp::keymap::{Key, Stroke};

use super::{Action, Editor};

/// What the prompt asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    Key,
    Time,
    /// A header field such as `title`.
    Field(&'static str),
    StaffName,
}

/// A question in the status line and the answer typed so far.
pub(super) struct Prompt {
    ask: Ask,
    pub(super) text: TextField,
}

impl Prompt {
    pub(super) fn label(&self) -> String {
        match self.ask {
            Ask::Key => "Key (e.g. g major, fis minor): ".into(),
            Ask::Time => "Time signature (e.g. 3/4): ".into(),
            Ask::Field(name) => format!("{}{}: ", name[..1].to_uppercase(), &name[1..]),
            Ask::StaffName => "Staff name: ".into(),
        }
    }
}

impl Editor {
    pub(super) fn ask(&mut self, ask: Ask, initial: &str) -> Action {
        self.popups.close();
        self.prompt = Some(Prompt {
            ask,
            text: TextField::new(initial),
        });
        Action::Redraw
    }

    pub(super) fn prompt_char(&mut self, c: char) -> Action {
        let Some(prompt) = &mut self.prompt else {
            return Action::None;
        };
        prompt.text.insert(c);
        Action::Redraw
    }

    pub(super) fn prompt_key(&mut self, stroke: Stroke) -> Action {
        let Some(prompt) = &mut self.prompt else {
            return Action::None;
        };
        match stroke.key {
            Key::Escape => self.prompt = None,
            Key::Return => {
                let Prompt { ask, text } = self.prompt.take().expect("checked above");
                return self.answer(ask, text.text().trim());
            }
            _ if prompt.text.key(stroke) => {}
            _ => return Action::None,
        }
        Action::Redraw
    }

    /// Where the prompt's text field is in the status line, when there
    /// is a prompt.
    pub(super) fn prompt_field(&self) -> Option<Rect> {
        let prompt = self.prompt.as_ref()?;
        let r = self.status_rect();
        let x = r.x + 4 + self.config.font.str_width(&prompt.label());
        Some(Rect::new(x, r.y + 1, (r.right() - x - 4).max(0), r.h - 1))
    }

    pub(super) fn prompt_click(&mut self, x: i32, field: Rect) -> Action {
        let font = &self.config.font;
        if let Some(prompt) = &mut self.prompt {
            prompt.text.click(x, field, font);
        }
        Action::Redraw
    }

    fn answer(&mut self, ask: Ask, text: &str) -> Action {
        match ask {
            Ask::Field(name) => {
                self.doc.edit(|s| s.set_field(name, text));
                Action::Redraw
            }
            Ask::StaffName => {
                let staff = self.caret.staff;
                self.doc.edit(|s| s.staves[staff].name = text.into());
                Action::Redraw
            }
            _ if text.is_empty() => Action::Redraw,
            Ask::Key => self.key_from(text),
            Ask::Time => self.time_from(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Input, run_str, test_editor, typed};
    use super::*;

    fn enter(ed: &mut super::super::Editor) -> Action {
        ed.handle(Input::Key(Stroke::plain(Key::Return)))
    }

    #[test]
    fn answers_set_the_score() {
        let mut ed = test_editor();
        run_str(&mut ed, "TITLE");
        typed(&mut ed, "Ode");
        enter(&mut ed);
        run_str(&mut ed, "STAFFNAME");
        typed(&mut ed, "Flute");
        enter(&mut ed);
        run_str(&mut ed, "TIME");
        typed(&mut ed, "3/4");
        enter(&mut ed);
        assert_eq!(ed.doc.score.field("title"), "Ode");
        assert_eq!(ed.doc.score.staves[0].name, "Flute");
        assert_eq!(
            ed.doc.score.staves[0].events.len(),
            4,
            "a new time signature"
        );
        run_str(&mut ed, "TITLE");
        ed.handle(Input::Key(Stroke::plain(Key::Backspace)));
        ed.handle(Input::Key(Stroke::plain(Key::Backspace)));
        ed.handle(Input::Key(Stroke::plain(Key::Backspace)));
        enter(&mut ed);
        assert!(ed.doc.score.header.is_empty(), "an empty title is removed");
    }

    #[test]
    fn answers_are_edited_in_the_middle() {
        let mut ed = test_editor();
        run_str(&mut ed, "TITLE");
        typed(&mut ed, "Oe");
        ed.handle(Input::Key(Stroke::plain(Key::Left)));
        typed(&mut ed, "d");
        enter(&mut ed);
        assert_eq!(ed.doc.score.field("title"), "Ode");
    }
}
