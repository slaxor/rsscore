// SPDX-License-Identifier: GPL-3.0-only
//! No LilyPond in the browser: engraving and printing say so. Save
//! downloads the `.ly` file, which LilyPond engraves elsewhere.

use std::path::Path;

use super::{Action, Editor};

const NO_LILYPOND: &str = "No LilyPond in the browser: Save downloads the .ly for it";

impl Editor {
    pub(super) fn engrave(&self, _pdf: &Path) -> Result<(), String> {
        Err(NO_LILYPOND.into())
    }

    pub(super) fn print(&mut self) -> Action {
        self.say(NO_LILYPOND)
    }
}
