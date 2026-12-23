// SPDX-License-Identifier: GPL-3.0-only
//! Help text for `--help`: typing, keys and every command.

use std::fmt::Write;

use super::commands::COMMANDS;
use crate::config::Config;

const TYPING: &str = "\
Typing music (as on Sibelius' keypad):
  a-g        a note at the nearest octave, sharp or flat as the key says
  Shift a-g  add a note above to the chord before the caret
  0          a rest
  1-6        value of the notes to come: 32nd, 16th, 8th, quarter, half, whole
  .          dot the notes to come, or stop dotting them
  7 8 9      natural, sharp, flat on the note before the caret
  ~          tie the note before the caret to the next
Mouse: Select puts the caret, Menu opens the window menu.
";

/// The help text for `config`.
pub fn text(config: &Config) -> String {
    let mut out = String::from(TYPING);
    out.push_str("\nKeys:\n");
    for (stroke, calls) in config.keys.bindings() {
        let calls = wimp::command::render(calls);
        writeln!(out, "  {:<10} {calls}", stroke.to_string()).expect("writing to a String");
    }
    out.push_str("\nCommands (keys and menus files in ~/.config/rsscore):\n");
    for c in COMMANDS {
        writeln!(out, "  {:<12} {}", c.name, c.help).expect("writing to a String");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_typing_keys_and_commands() {
        let text = text(&Config::builtin());
        for want in ["Shift a-g", "Up         PITCHUP", "EXPORTPDF"] {
            assert!(text.contains(want), "{want}");
        }
    }
}
