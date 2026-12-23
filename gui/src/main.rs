// SPDX-License-Identifier: GPL-3.0-only
//! rsscore: windows for scores, one [`Editor`] each.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::error::Error;
use std::path::PathBuf;
use std::rc::Rc;

use rsscore::config::{self, Config};
use rsscore::editor::Editor;
use rsscore::settings::Settings;
use wimp::crash::{self, Destination};
use wimp::frontend;

const APP: &str = "rsscore";
/// Where crash reports go: release builds get it from the CI (variables
/// CRASH_REPORTS_ENDPOINT, _BUCKET, _KEY_ID, secret _SECRET); others
/// keep reports on disk.
const CRASH_REPORTS: Option<Destination> = wimp::crash_destination!();
const WINDOW_SIZE: (u32, u32) = (900, 650);
const SETTINGS_FILE: &str = "settings";

fn main() -> Result<(), Box<dyn Error>> {
    let about = wimp::about!(APP);
    crash::init(about.name, about.version, CRASH_REPORTS);
    let config = Rc::new(load_config()?);
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "usage: {APP} [--help] [file.ly...]\n\n{}",
            Editor::help_text(&config)
        );
        return Ok(());
    }
    let editors = if args.is_empty() {
        vec![Editor::new(Rc::clone(&config))]
    } else {
        args.into_iter()
            .map(|p| {
                let path = PathBuf::from(p);
                Editor::open(path.clone(), Rc::clone(&config))
                    .map_err(|e| format!("{}: {e}", path.display()))
            })
            .collect::<Result<_, _>>()?
    };
    frontend::run_restoring(APP, WINDOW_SIZE, editors, move |bytes| {
        Editor::restore(bytes, Rc::clone(&config))
    })
}

/// Keys and menus from the configuration directory, each falling back to
/// the bundled one.
fn load_config() -> Result<Config, Box<dyn Error>> {
    let keys = frontend::read_config(APP, "keys", config::DEFAULT_KEYS)?;
    let menus = frontend::read_config(APP, "menus", config::DEFAULT_MENUS)?;
    let config = Config::from_sources(&keys, &menus)?;
    config.settings.replace(load_settings());
    Ok(config)
}

/// The settings in the config directory; lines that make no sense are
/// reported and skipped.
fn load_settings() -> Settings {
    let Some(path) = frontend::config_dir(APP).map(|d| d.join(SETTINGS_FILE)) else {
        return Settings::default();
    };
    let text = match wimp::store::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            frontend::report(&format!("{APP}: {}: {e}", path.display()));
            return Settings::default();
        }
    };
    let (settings, problems) = Settings::parse(&text);
    for problem in problems {
        frontend::report(&format!("{APP}: {}: {problem}", path.display()));
    }
    Settings {
        path: Some(path),
        ..settings
    }
}
