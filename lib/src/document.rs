// SPDX-License-Identifier: GPL-3.0-only
//! A score being edited: where it is saved, whether it changed, and undo
//! history as whole snapshots (scores are small).

use std::io;
use std::path::PathBuf;

use crate::lily;
use crate::music::Score;

const UNDO_LIMIT: usize = 200;

/// A score with its file and history.
#[derive(Default)]
pub struct Document {
    pub score: Score,
    pub path: Option<PathBuf>,
    version: u64,
    saved: u64,
    undo: Vec<(Score, u64)>,
    redo: Vec<(Score, u64)>,
    edits: u64,
}

impl Document {
    /// Reads a LilyPond file.
    pub fn open(path: PathBuf) -> io::Result<Document> {
        let text = wimp::store::read_to_string(&path)?;
        let score = lily::read(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        Ok(Document {
            score,
            path: Some(path),
            ..Document::default()
        })
    }

    /// A score kept from an earlier run, from `path` or not, with
    /// unsaved changes or not. Without its history.
    pub fn kept(score: Score, path: Option<PathBuf>, modified: bool) -> Document {
        let version = u64::from(modified);
        Document {
            score,
            path,
            version,
            edits: version,
            ..Document::default()
        }
    }

    /// Whether there are unsaved changes.
    pub fn modified(&self) -> bool {
        self.version != self.saved
    }

    /// A number that changes with every edit, undo and redo.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Changes the score through `change`, recording it for undo.
    pub fn edit(&mut self, change: impl FnOnce(&mut Score)) {
        self.undo.push((self.score.clone(), self.version));
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        change(&mut self.score);
        self.edits += 1;
        self.version = self.edits;
    }

    /// Goes back one edit; false if there is none.
    pub fn undo(&mut self) -> bool {
        step(
            &mut self.undo,
            &mut self.redo,
            &mut self.score,
            &mut self.version,
        )
    }

    /// Redoes an undone edit; false if there is none.
    pub fn redo(&mut self) -> bool {
        step(
            &mut self.redo,
            &mut self.undo,
            &mut self.score,
            &mut self.version,
        )
    }

    /// Writes the score to its file.
    pub fn save(&mut self) -> io::Result<PathBuf> {
        let path = self
            .path
            .clone()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no file name"))?;
        wimp::store::write(&path, lily::write(&self.score))?;
        self.saved = self.version;
        Ok(path)
    }
}

fn step(
    from: &mut Vec<(Score, u64)>,
    to: &mut Vec<(Score, u64)>,
    score: &mut Score,
    version: &mut u64,
) -> bool {
    let Some((s, v)) = from.pop() else {
        return false;
    };
    to.push((std::mem::replace(score, s), *version));
    *version = v;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::{Clef, Event};

    #[test]
    fn edits_undo_and_redo() {
        let mut doc = Document::default();
        assert!(!doc.modified());
        doc.edit(|s| s.staves[0].events.push(Event::Clef(Clef::Bass)));
        assert!(doc.modified());
        assert!(doc.undo());
        assert!(!doc.modified());
        assert_eq!(doc.score, Score::default());
        assert!(doc.redo());
        assert_eq!(
            doc.score.staves[0].events.last(),
            Some(&Event::Clef(Clef::Bass))
        );
        assert!(!doc.redo());
    }

    #[test]
    fn saves_and_opens_lilypond() {
        let path = std::env::temp_dir().join(format!("rsscore-doc-{}.ly", std::process::id()));
        let mut doc = Document {
            path: Some(path.clone()),
            ..Document::default()
        };
        doc.edit(|s| s.set_field("title", "Test"));
        doc.save().expect("saved");
        assert!(!doc.modified());
        let opened = Document::open(path.clone()).expect("opened");
        std::fs::remove_file(&path).expect("cleanup");
        assert_eq!(opened.score, doc.score);
    }
}
