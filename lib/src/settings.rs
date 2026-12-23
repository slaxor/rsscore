// SPDX-License-Identifier: GPL-3.0-only
//! Settings kept between runs, in a small text file: one `name value`
//! per line, `|` starts a comment.
//!
//! ```text
//! lilypond lilypond
//! print lp -o print-scaling=none
//! ```

use std::io;
use std::path::PathBuf;

/// The commands rsscore runs, and the file they are kept in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub path: Option<PathBuf>,
    /// LilyPond, run as `lilypond --output=score score.ly`.
    pub lilypond: String,
    /// The command PRINT hands LilyPond's PDF to.
    pub print: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            path: None,
            lilypond: "lilypond".into(),
            print: "lp -o print-scaling=none".into(),
        }
    }
}

impl Settings {
    /// Settings from `text`; lines it cannot use are reported and
    /// skipped.
    pub fn parse(text: &str) -> (Settings, Vec<String>) {
        let mut s = Settings::default();
        let mut problems = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('|').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            match line.split_once(char::is_whitespace) {
                Some(("lilypond", value)) => s.lilypond = value.trim().into(),
                Some(("print", value)) => s.print = value.trim().into(),
                _ => problems.push(format!("line {}: {line}", n + 1)),
            }
        }
        (s, problems)
    }

    pub fn to_text(&self) -> String {
        format!(
            "| rsscore settings\nlilypond {}\nprint {}\n",
            self.lilypond, self.print
        )
    }

    /// Writes the settings to their file, if they have one.
    pub fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            wimp::store::create_dir_all(dir)?;
        }
        wimp::store::write(path, self.to_text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        let cases = [
            ("", Settings::default(), 0),
            (
                "lilypond /opt/lilypond/bin/lilypond | own build\nprint lpr\n",
                Settings {
                    lilypond: "/opt/lilypond/bin/lilypond".into(),
                    print: "lpr".into(),
                    ..Settings::default()
                },
                0,
            ),
            ("zoom 2\nprint", Settings::default(), 2),
        ];
        for (text, want, problems) in cases {
            let (got, found) = Settings::parse(text);
            assert_eq!((got, found.len()), (want, problems), "{text:?}");
        }
        let s = Settings::default();
        assert_eq!(Settings::parse(&s.to_text()), (s, Vec::new()));
    }
}
