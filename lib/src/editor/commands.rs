// SPDX-License-Identifier: GPL-3.0-only
//! Commands, named as in keys and menus files. Each has help text for
//! menus and `--help`, and a handler.

use wimp::command::Call;
use wimp::popups::MenuHost;

use super::files::Purpose;
use super::lilypond::Then;
use super::prompt::Ask;
use super::{Action, Caret, Editor};
use crate::lily;
use crate::music::{Clef, Event, Key, Score, Staff, Time};

type Handler = fn(&mut Editor, &Call) -> Action;

/// A command: name, help text, handler.
pub struct Command {
    pub name: &'static str,
    pub help: &'static str,
    run: Handler,
}

const fn cmd(name: &'static str, help: &'static str, run: Handler) -> Command {
    Command { name, help, run }
}

/// Every command rsscore knows.
pub static COMMANDS: &[Command] = &[
    cmd(
        "INFO",
        "Which rsscore this is: version, authors, license",
        |ed, _| {
            ed.info.open(&ed.config.about);
            Action::Redraw
        },
    ),
    cmd("SAVE", "Save under a name you can change", |ed, _| {
        ed.pick(Purpose::Save)
    }),
    cmd("QUICKSAVE", "Save under the current name", |ed, _| {
        if ed.doc.path.is_some() {
            ed.save()
        } else {
            ed.pick(Purpose::Save)
        }
    }),
    cmd("OPEN", "Open a LilyPond file in a new window", |ed, _| {
        ed.pick(Purpose::Open)
    }),
    cmd("NEWFILE", "Open a window on a new score", |ed, _| {
        wimp::app::View::new_window(ed).map_or(Action::None, |e| Action::Open(Box::new(e)))
    }),
    cmd(
        "CLOSEWINDOW",
        "Close this window, asking if changes would be lost",
        |ed, _| ed.request_close(),
    ),
    cmd(
        "EXPORTPDF",
        "Engrave the score with LilyPond into a PDF file",
        |ed, _| ed.pick(Purpose::ExportPdf),
    ),
    cmd(
        "PRINT",
        "Engrave the score with LilyPond and print it",
        |ed, _| ed.engrave(Then::Print),
    ),
    cmd("UNDO", "Undo the last change", |ed, _| {
        let done = ed.doc.undo();
        ed.after_history(done, "Nothing to undo")
    }),
    cmd("REDO", "Redo the last undone change", |ed, _| {
        let done = ed.doc.redo();
        ed.after_history(done, "Nothing to redo")
    }),
    cmd("LEFT", "Move the caret back", |ed, _| ed.move_caret(-1)),
    cmd("RIGHT", "Move the caret on", |ed, _| ed.move_caret(1)),
    cmd(
        "HOME",
        "Move the caret to the start of the staff",
        |ed, _| ed.move_caret(isize::MIN),
    ),
    cmd("END", "Move the caret to the end of the staff", |ed, _| {
        ed.move_caret(isize::MAX)
    }),
    cmd("STAFFUP", "Move the caret to the staff above", |ed, _| {
        ed.move_staff(-1)
    }),
    cmd("STAFFDOWN", "Move the caret to the staff below", |ed, _| {
        ed.move_staff(1)
    }),
    cmd(
        "PITCHUP",
        "Raise the note before the caret a step",
        |ed, _| ed.move_pitch(1),
    ),
    cmd(
        "PITCHDOWN",
        "Lower the note before the caret a step",
        |ed, _| ed.move_pitch(-1),
    ),
    cmd(
        "OCTAVEUP",
        "Raise the note before the caret an octave",
        |ed, _| ed.move_pitch(7),
    ),
    cmd(
        "OCTAVEDOWN",
        "Lower the note before the caret an octave",
        |ed, _| ed.move_pitch(-7),
    ),
    cmd(
        "SHARPEN",
        "Raise the note before the caret a semitone",
        |ed, _| ed.alter_last(|a| (a + 1).min(2)),
    ),
    cmd(
        "FLATTEN",
        "Lower the note before the caret a semitone",
        |ed, _| ed.alter_last(|a| (a - 1).max(-2)),
    ),
    cmd(
        "NATURAL",
        "Take the accidental off the note before the caret",
        |ed, _| ed.alter_last(|_| 0),
    ),
    cmd(
        "TIE",
        "Tie the note before the caret to the next",
        |ed, _| ed.toggle_tie(),
    ),
    cmd(
        "DOT",
        "Dot the notes to come, or stop dotting them",
        |ed, _| ed.toggle_dot(),
    ),
    cmd(
        "DURATION",
        "Value of the notes to come: 0 whole, 1 half, 2 quarter ... 5 32nd",
        |ed, call| match call.int().and_then(|n| u8::try_from(n).ok()) {
            Some(log) => ed.set_value(log),
            None => ed.say("DURATION needs 0 (whole) to 5 (32nd)"),
        },
    ),
    cmd("REST", "Enter a rest", |ed, _| ed.enter_rest()),
    cmd("DELETE", "Delete what follows the caret", |ed, _| {
        ed.delete(false)
    }),
    cmd("DELETEBACK", "Delete what is before the caret", |ed, _| {
        ed.delete(true)
    }),
    cmd(
        "SCROLL",
        "Scroll: \"Up\", \"Down\", \"PageUp\" or \"PageDown\"",
        |ed, call| {
            let page = ed.score_rect().h;
            match call.str() {
                Some("Up") => ed.scroll_px(-super::ARROW_PX),
                Some("Down") => ed.scroll_px(super::ARROW_PX),
                Some("PageUp") => ed.scroll_px(-page),
                Some("PageDown") => ed.scroll_px(page),
                _ => ed.say("SCROLL needs \"Up\", \"Down\", \"PageUp\" or \"PageDown\""),
            }
        },
    ),
    cmd(
        "CLEF",
        "Put a clef at the caret: \"treble\", \"bass\", \"alto\" or \"tenor\"",
        |ed, call| match call.str().and_then(Clef::parse) {
            Some(clef) => ed.insert_change(Event::Clef(clef)),
            None => ed.say("CLEF needs \"treble\", \"bass\", \"alto\" or \"tenor\""),
        },
    ),
    cmd(
        "KEY",
        "Put a key signature at the caret, e.g. \"g major\", \"fis minor\"; asks without one",
        |ed, call| match call.str() {
            Some(text) => ed.key_from(text),
            None => ed.ask(Ask::Key, ""),
        },
    ),
    cmd(
        "TIME",
        "Put a time signature at the caret, e.g. \"3/4\"; asks without one",
        |ed, call| match call.str() {
            Some(text) => ed.time_from(text),
            None => ed.ask(Ask::Time, ""),
        },
    ),
    cmd("TITLE", "Set the title", |ed, _| {
        let title = ed.doc.score.field("title").to_owned();
        ed.ask(Ask::Field("title"), &title)
    }),
    cmd("COMPOSER", "Set the composer", |ed, _| {
        let composer = ed.doc.score.field("composer").to_owned();
        ed.ask(Ask::Field("composer"), &composer)
    }),
    cmd(
        "STAFFADD",
        "Add a staff below the caret's, with a clef: \"treble\", \"bass\" ...",
        |ed, call| {
            let clef = call.str().and_then(Clef::parse).unwrap_or(Clef::Treble);
            ed.add_staff(clef)
        },
    ),
    cmd("STAFFDELETE", "Delete the caret's staff", |ed, _| {
        ed.delete_staff()
    }),
    cmd("STAFFNAME", "Name the caret's staff", |ed, _| {
        let name = ed.doc.score.staves[ed.caret.staff].name.clone();
        ed.ask(Ask::StaffName, &name)
    }),
    cmd(
        "PIANO",
        "Join the staves with a brace as one instrument's",
        |ed, _| {
            ed.doc.edit(|s| s.piano = !s.piano);
            Action::Redraw
        },
    ),
    cmd(
        "ZOOM",
        "Size of the music: pixels between two staff lines",
        |ed, call| match call.int().filter(|n| (4..=40).contains(n)) {
            Some(px) => {
                ed.zoom = px as f64;
                ed.clamp_scroll();
                Action::Redraw
            }
            None => ed.say("ZOOM needs 4 to 40 pixels"),
        },
    ),
];

fn find(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name == name)
}

impl Editor {
    /// Runs `calls` in order.
    pub fn run(&mut self, calls: &[Call]) -> Action {
        let action = calls.iter().fold(Action::None, |action, call| {
            let next = match find(&call.name) {
                Some(c) => (c.run)(self, call),
                None => self.say(format!("Unknown command {}", call.name)),
            };
            action.and(next)
        });
        self.show_caret();
        action
    }

    fn after_history(&mut self, done: bool, nothing: &str) -> Action {
        if !done {
            return self.say(nothing);
        }
        let staves = self.doc.score.staves.len();
        self.caret.staff = self.caret.staff.min(staves - 1);
        let events = self.doc.score.staves[self.caret.staff].events.len();
        self.caret.event = self.caret.event.min(events);
        Action::Redraw
    }

    /// Puts a clef, key or time change at the caret.
    fn insert_change(&mut self, event: Event) -> Action {
        let Caret { staff, event: at } = self.caret;
        self.doc.edit(|s| s.staves[staff].events.insert(at, event));
        self.caret.event += 1;
        Action::Redraw
    }

    /// A key from text such as `g major` or `fis minor`.
    pub(super) fn key_from(&mut self, text: &str) -> Action {
        let words: Vec<&str> = text.split_whitespace().collect();
        let key = match words.as_slice() {
            [tonic, mode @ ("major" | "minor")] => {
                lily::read_pitch(tonic).and_then(|p| Key::of(p, *mode == "minor"))
            }
            _ => None,
        };
        match key {
            Some(key) => self.insert_change(Event::Key(key)),
            None => self.say(format!(
                "Not a key: {text} (try \"g major\", \"fis minor\")"
            )),
        }
    }

    /// A time signature from text such as `3/4`.
    pub(super) fn time_from(&mut self, text: &str) -> Action {
        let parsed = text.trim().split_once('/').and_then(|(b, u)| {
            let (beats, unit) = (b.trim().parse::<u8>().ok()?, u.trim().parse::<u8>().ok()?);
            (beats > 0 && matches!(unit, 1 | 2 | 4 | 8 | 16 | 32)).then_some(Time { beats, unit })
        });
        match parsed {
            Some(time) => self.insert_change(Event::Time(time)),
            None => self.say(format!("Not a time signature: {text} (try \"3/4\")")),
        }
    }

    /// Adds a staff with `clef` below the caret's, with the first
    /// staff's opening key and time, and moves the caret to it.
    fn add_staff(&mut self, clef: Clef) -> Action {
        let first = &self.doc.score.staves[0];
        let (_, key, time) =
            first.context(first.events.iter().take_while(|e| e.ticks() == 0).count());
        let staff = Staff {
            name: String::new(),
            events: vec![Event::Clef(clef), Event::Key(key), Event::Time(time)],
        };
        let at = self.caret.staff + 1;
        self.doc.edit(|s| s.staves.insert(at, staff));
        self.caret = Caret {
            staff: at,
            event: 3,
        };
        Action::Redraw
    }

    fn delete_staff(&mut self) -> Action {
        if self.doc.score.staves.len() == 1 {
            return self.say("A score keeps at least one staff");
        }
        let at = self.caret.staff;
        self.doc.edit(|s: &mut Score| {
            s.staves.remove(at);
        });
        let staff = at.min(self.doc.score.staves.len() - 1);
        self.caret = Caret {
            staff,
            event: self.doc.score.staves[staff].events.len(),
        };
        Action::Redraw
    }
}

impl MenuHost for Editor {
    fn known(&self, calls: &[Call]) -> bool {
        calls.iter().all(|c| find(&c.name).is_some())
    }

    fn ticked(&self, calls: &[Call]) -> bool {
        let [call] = calls else {
            return false;
        };
        match call.name.as_str() {
            "DURATION" => call.int() == Some(i64::from(self.duration.log)),
            "DOT" => self.duration.dots > 0,
            "PIANO" => self.doc.score.piano,
            "ZOOM" => call.int().is_some_and(|n| n as f64 == self.zoom),
            _ => false,
        }
    }

    fn shortcut(&self, calls: &[Call]) -> Option<String> {
        self.config.keys.key_for(calls).map(|s| s.label())
    }

    fn help(&self, calls: &[Call]) -> Option<String> {
        calls
            .first()
            .and_then(|c| find(&c.name))
            .map(|c| c.help.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{run_str, test_editor, typed};
    use super::*;
    use crate::config::Config;
    use wimp::menus::Submenu;

    #[test]
    fn menus_only_name_known_commands() {
        let config = Config::builtin();
        let ed = test_editor();
        for name in config.menus.names() {
            let def = config.menus.get(name).expect("a listed menu");
            for entry in &def.entries {
                if let Some(calls) = &entry.command {
                    assert!(ed.known(calls), "{name}: {}", wimp::command::render(calls));
                }
                if let Some(Submenu::Menu(sub)) = &entry.submenu {
                    assert!(config.menus.get(sub).is_some(), "{name}: {sub}");
                }
            }
        }
        for (stroke, calls) in config.keys.bindings() {
            assert!(ed.known(calls), "{stroke}");
        }
    }

    #[test]
    fn changes_go_in_at_the_caret() {
        let cases = [
            ("CLEF \"bass\"", Event::Clef(Clef::Bass)),
            (
                "KEY \"bes major\"",
                Event::Key(Key {
                    fifths: -2,
                    minor: false,
                }),
            ),
            (
                "KEY \"cis minor\"",
                Event::Key(Key {
                    fifths: 4,
                    minor: true,
                }),
            ),
            ("TIME \"6/8\"", Event::Time(Time { beats: 6, unit: 8 })),
        ];
        for (command, want) in cases {
            let mut ed = test_editor();
            typed(&mut ed, "c");
            run_str(&mut ed, command);
            assert_eq!(ed.doc.score.staves[0].events[4], want, "{command}");
            assert_eq!(ed.caret.event, 5);
        }
        let mut ed = test_editor();
        run_str(&mut ed, "TIME \"5/3\"");
        assert!(
            ed.message
                .as_deref()
                .is_some_and(|m| m.starts_with("Not a time"))
        );
    }

    #[test]
    fn staves_come_and_go() {
        let mut ed = test_editor();
        run_str(&mut ed, "STAFFADD \"bass\"");
        assert_eq!(ed.doc.score.staves.len(), 2);
        assert_eq!(ed.caret, Caret { staff: 1, event: 3 });
        run_str(&mut ed, "STAFFDELETE");
        run_str(&mut ed, "STAFFDELETE");
        assert_eq!(ed.doc.score.staves.len(), 1, "the last one stays");
        run_str(&mut ed, "UNDO");
        run_str(&mut ed, "UNDO");
        assert_eq!(ed.doc.score, Score::default());
        assert_eq!(ed.caret.staff, 0);
    }
}
