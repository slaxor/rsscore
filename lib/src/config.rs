// SPDX-License-Identifier: GPL-3.0-only
//! Everything windows share: the toolkit font, key bindings, menus, the
//! music font and the settings.

use std::cell::RefCell;

use wimp::font::Font;
use wimp::keymap::{Keymap, KeymapError};
use wimp::menus::{MenuSet, MenusError};

use crate::glyph::Glyphs;
use crate::settings::Settings;

/// Bundled keys source, overridable by the user.
pub const DEFAULT_KEYS: &str = include_str!("../assets/keys");
/// Bundled menus source, overridable by the user.
pub const DEFAULT_MENUS: &str = include_str!("../assets/menus");

/// Shared configuration.
pub struct Config {
    pub font: Font,
    /// What the Info box says.
    pub about: wimp::about::About,
    pub keys: Keymap,
    pub menus: MenuSet,
    pub glyphs: Glyphs,
    pub settings: RefCell<Settings>,
}

/// A configuration source that failed to parse.
#[derive(Debug)]
pub enum ConfigError {
    Keys(KeymapError),
    Menus(MenusError),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Keys(e) => e.fmt(f),
            ConfigError::Menus(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Bundled keys and menus, for tests.
    pub fn builtin() -> Self {
        Self::from_sources(DEFAULT_KEYS, DEFAULT_MENUS).expect("bundled config is valid")
    }

    /// Builds a configuration from keys and menus sources.
    pub fn from_sources(keys: &str, menus: &str) -> Result<Self, ConfigError> {
        Ok(Self {
            font: Font::spleen(),
            about: wimp::about!("rsscore"),
            keys: Keymap::parse(keys).map_err(ConfigError::Keys)?,
            menus: MenuSet::parse(menus, &[]).map_err(ConfigError::Menus)?,
            glyphs: Glyphs::load(),
            settings: RefCell::default(),
        })
    }
}
