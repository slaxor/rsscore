// SPDX-License-Identifier: GPL-3.0-only
//! A window onto a score: furniture, the engraved music with a caret,
//! and a status line. Turns [`Input`] into edits and [`Action`]s for the
//! front end, and draws itself into a [`Canvas`].

mod closing;
mod commands;
mod entry;
mod files;
mod help;
#[cfg_attr(target_arch = "wasm32", path = "editor/lilypond_web.rs")]
mod lilypond;
mod prompt;

use std::cell::{Ref, RefCell};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use tiny_skia::{Color, Pixmap};
use wimp::about::InfoBox;
use wimp::canvas::{Canvas, Rect};
use wimp::filepicker::FilePicker;
use wimp::furniture::{self, Extent, Furniture, Layout as Furn, Part};
use wimp::input::{Button, Input};
use wimp::keymap::{Key, Stroke};
use wimp::palette::{BLACK, DARK_BLUE, GREY1, GREY4};
use wimp::popups::{MenuContext, MenuEvent, Popups};
use wimp::snapshot;

use crate::config::Config;
use crate::document::Document;
use crate::engrave::{self, Align, Layout, Mark};
use crate::lily;
use crate::music::Duration;
use crate::render::{self, View};
use closing::Closing;
pub use commands::COMMANDS;
use prompt::Prompt;
use wimp::dialog::Dialog;

const WINDOW_MENU: &str = "Stich.Window";
/// Pixels per staff space unless zoomed.
const DEFAULT_ZOOM: f64 = 8.0;
const ARROW_PX: i32 = 32;
const WHEEL_PX: i32 = 48;

/// What the windows have to do after an input was handled.
pub type Action = wimp::app::Action<Editor>;

/// Where typing goes: before event `event` of staff `staff`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caret {
    pub staff: usize,
    pub event: usize,
}

/// The layout for one version of the score at one width.
struct Engraved {
    version: u64,
    width: i32,
    zoom: f64,
    layout: Layout,
}

/// One window onto a score.
pub struct Editor {
    doc: Document,
    config: Rc<Config>,
    furniture: Furn,
    caret: Caret,
    /// The value new notes get.
    duration: Duration,
    /// Pixels per staff space.
    zoom: f64,
    /// Staff spaces scrolled down from the top.
    scroll: f64,
    /// A drag of the scroll bar's slider and where it was grabbed.
    slider: Option<i32>,
    engraved: RefCell<Option<Engraved>>,
    popups: Popups,
    prompt: Option<Prompt>,
    closing: Option<Dialog<Closing>>,
    info: InfoBox,
    picker: Option<(FilePicker, files::Purpose)>,
    message: Option<String>,
    focused: bool,
}

impl Editor {
    /// A window on a new score.
    pub fn new(config: Rc<Config>) -> Editor {
        Editor::with_document(Document::default(), config)
    }

    /// A window on the LilyPond file at `path`.
    pub fn open(path: PathBuf, config: Rc<Config>) -> io::Result<Editor> {
        Ok(Editor::with_document(Document::open(path)?, config))
    }

    /// The window as [`wimp::app::View::snapshot`] kept it.
    pub fn restore(bytes: &[u8], config: Rc<Config>) -> Option<Editor> {
        let kept = snapshot::Document::parse(bytes)?;
        let score = lily::read(std::str::from_utf8(&kept.bytes).ok()?).ok()?;
        let doc = Document::kept(score, kept.path, kept.modified);
        Some(Editor::with_document(doc, config))
    }

    /// Still as it opened: a file opened from here takes its place.
    fn untouched(&self) -> bool {
        self.doc.path.is_none() && !self.doc.modified()
    }

    /// The score at `path` in another window, or in this one while it is
    /// untouched; else this one saying why it cannot be opened.
    fn open_window(&mut self, path: PathBuf) -> Action {
        match Editor::open(path.clone(), Rc::clone(&self.config)) {
            Ok(editor) if self.untouched() => Action::Replace(Box::new(editor)),
            Ok(editor) => Action::Open(Box::new(editor)),
            Err(e) => {
                self.report(format!("{}: {e}", path.display()));
                Action::Redraw
            }
        }
    }

    fn with_document(doc: Document, config: Rc<Config>) -> Editor {
        let end = doc.score.staves.first().map_or(0, |s| s.events.len());
        Editor {
            doc,
            config,
            furniture: Furn { w: 640, h: 480 },
            caret: Caret {
                staff: 0,
                event: end,
            },
            duration: Duration::QUARTER,
            zoom: DEFAULT_ZOOM,
            scroll: 0.0,
            slider: None,
            engraved: RefCell::new(None),
            popups: Popups::default(),
            prompt: None,
            closing: None,
            info: InfoBox::default(),
            picker: None,
            message: None,
            focused: true,
        }
    }

    /// The window title: file name, `*` when modified.
    pub fn title(&self) -> String {
        let name = self
            .doc
            .path
            .as_ref()
            .map_or_else(|| "<Untitled>".into(), |p| p.display().to_string());
        if self.doc.modified() {
            format!("{name} *")
        } else {
            name
        }
    }

    /// Help text: keys, typing and commands.
    pub fn help_text(config: &Config) -> String {
        help::text(config)
    }

    /// Shows `msg` in the status line, e.g. a failure of the front end.
    pub fn report(&mut self, msg: impl Into<String>) {
        self.message = Some(msg.into());
    }

    /// Handles one input event.
    pub fn handle(&mut self, input: Input) -> Action {
        let bounds = Rect::new(0, 0, self.furniture.w, self.furniture.h);
        if let Some(action) = self.info.handle(input, bounds, &self.config.font) {
            return action;
        }
        if !matches!(input, Input::Resize { .. } | Input::Focus(_))
            && let Some(action) = self
                .closing_input(input)
                .or_else(|| self.picker_input(input))
        {
            return action;
        }
        match input {
            Input::Resize { w, h } => {
                self.furniture = Furn { w, h };
                self.clamp_scroll();
                Action::Redraw
            }
            Input::Focus(f) => {
                self.focused = f;
                Action::Redraw
            }
            Input::CloseRequest => self.request_close(),
            Input::Press { x, y, button } => {
                self.message = None;
                self.press(x, y, button)
            }
            Input::Repeat { .. } => Action::None,
            Input::Release { .. } => {
                self.slider = None;
                Action::None
            }
            Input::Motion { x, y } => self.motion(x, y),
            Input::Wheel(lines) => self.scroll_px(-lines * WHEEL_PX),
            Input::Key(stroke) => {
                self.message = None;
                self.key(stroke)
            }
            Input::Char(c) => {
                self.message = None;
                self.char(c)
            }
        }
    }

    fn press(&mut self, x: i32, y: i32, button: Button) -> Action {
        if self.popups.is_open() {
            return self.with_menus(|popups, ctx| popups.press(x, y, button, ctx));
        }
        if let Some(field) = self.prompt_field()
            && button != Button::Menu
        {
            if field.contains(x, y) {
                return self.prompt_click(x, field);
            }
            self.prompt = None;
        }
        if button == Button::Menu {
            return self.with_menus(|popups, ctx| popups.open(WINDOW_MENU, x, y, ctx));
        }
        if self.score_rect().contains(x, y) {
            return self.click(x, y);
        }
        let reverse = if button == Button::Adjust { -1 } else { 1 };
        match self.furniture.hit(x, y) {
            Some(Part::Back) => Action::Back,
            Some(Part::Close) => self.request_close(),
            Some(Part::Toggle) => Action::ToggleSize,
            Some(Part::Title) => Action::Move,
            Some(Part::Resize) => Action::ResizeDrag,
            Some(Part::Up) => self.scroll_px(-reverse * ARROW_PX),
            Some(Part::Down) => self.scroll_px(reverse * ARROW_PX),
            Some(Part::VWell) => self.well_press(y, reverse),
            _ => Action::None,
        }
    }

    /// Puts the caret at the slot nearest to the click.
    fn click(&mut self, x: i32, y: i32) -> Action {
        let r = self.score_rect();
        let (sx, sy) = self.view().at(f64::from(x - r.x), f64::from(y - r.y));
        let slot = self.layout().nearest(sx, sy);
        if let Some(slot) = slot {
            self.caret = Caret {
                staff: slot.staff,
                event: slot.event,
            };
        }
        Action::Redraw
    }

    fn motion(&mut self, x: i32, y: i32) -> Action {
        if self.popups.is_open() {
            return self.with_menus(|popups, ctx| popups.motion(x, y, ctx));
        }
        let Some(grab) = self.slider else {
            return Action::None;
        };
        let well = self.furniture.rect(Part::VWell);
        let extent = self.extent();
        let offset = furniture::offset_at(well, extent, true, y - grab);
        self.scroll_px(offset - extent.offset)
    }

    fn key(&mut self, stroke: Stroke) -> Action {
        if self.popups.is_open() && stroke == Stroke::plain(Key::Escape) {
            self.popups.close();
            return Action::Redraw;
        }
        if self.prompt.is_some() {
            return self.prompt_key(stroke);
        }
        let config = Rc::clone(&self.config);
        match config.keys.get(&stroke) {
            Some(calls) => self.run(calls),
            None => Action::None,
        }
    }

    fn char(&mut self, c: char) -> Action {
        if self.prompt.is_some() {
            return self.prompt_char(c);
        }
        let action = self.typed(c);
        self.show_caret();
        action
    }

    /// Runs the popups with a menu context, then acts on what they report.
    fn with_menus(&mut self, act: impl FnOnce(&mut Popups, &MenuContext) -> MenuEvent) -> Action {
        let mut popups = std::mem::take(&mut self.popups);
        let config = Rc::clone(&self.config);
        let event = act(&mut popups, &self.menu_context(&config));
        let action = match event {
            MenuEvent::None => Action::None,
            MenuEvent::Redraw => Action::Redraw,
            MenuEvent::Run { calls, keep_open } => {
                let action = Action::Redraw.and(self.run(&calls));
                if keep_open {
                    popups.refresh(&self.menu_context(&config));
                }
                action
            }
        };
        self.popups = popups;
        action
    }

    fn menu_context<'a>(&'a self, config: &'a Config) -> MenuContext<'a> {
        MenuContext {
            menus: &config.menus,
            host: self,
            font: &config.font,
            bounds: Rect::new(0, 0, self.furniture.w, self.furniture.h),
        }
    }

    fn say(&mut self, msg: impl Into<String>) -> Action {
        self.message = Some(msg.into());
        Action::Redraw
    }

    // Geometry.

    fn status_rect(&self) -> Rect {
        let i = self.furniture.work_inner();
        let h = self.config.font.height + 4;
        Rect::new(i.x, i.bottom() - h, i.w, h)
    }

    fn score_rect(&self) -> Rect {
        let i = self.furniture.work_inner();
        Rect::new(i.x, i.y, i.w, i.h - self.status_rect().h)
    }

    fn view(&self) -> View {
        View {
            k: self.zoom,
            left: 0.0,
            top: self.scroll,
        }
    }

    /// The score laid out for the window as it is now.
    fn layout(&self) -> Ref<'_, Layout> {
        let width = self.score_rect().w;
        let current = self.engraved.borrow().as_ref().is_some_and(|e| {
            e.version == self.doc.version() && e.width == width && e.zoom == self.zoom
        });
        if !current {
            let layout = engrave::layout(&self.doc.score, f64::from(width) / self.zoom);
            *self.engraved.borrow_mut() = Some(Engraved {
                version: self.doc.version(),
                width,
                zoom: self.zoom,
                layout,
            });
        }
        Ref::map(self.engraved.borrow(), |e| {
            &e.as_ref().expect("just laid out").layout
        })
    }

    // Scrolling.

    fn extent(&self) -> Extent {
        let total = (self.layout().height * self.zoom).ceil() as i32;
        Extent {
            total,
            visible: self.score_rect().h,
            offset: (self.scroll * self.zoom).round() as i32,
        }
    }

    fn scroll_px(&mut self, dy: i32) -> Action {
        let before = self.scroll;
        self.scroll += f64::from(dy) / self.zoom;
        self.clamp_scroll();
        if self.scroll == before {
            Action::None
        } else {
            Action::Redraw
        }
    }

    fn clamp_scroll(&mut self) {
        let e = self.extent();
        let most = f64::from((e.total - e.visible).max(0)) / self.zoom;
        self.scroll = self.scroll.clamp(0.0, most);
    }

    fn well_press(&mut self, y: i32, reverse: i32) -> Action {
        let well = self.furniture.rect(Part::VWell);
        let s = furniture::slider(well, self.extent(), true);
        if s.contains(s.x, y) {
            self.slider = Some(y - s.y);
            return Action::None;
        }
        let dir = if y < s.y { -1 } else { 1 } * reverse;
        self.scroll_px(dir * self.score_rect().h)
    }

    /// Scrolls so that the caret's staff is in view.
    fn show_caret(&mut self) {
        let Some(slot) = self.layout().slot(self.caret.staff, self.caret.event) else {
            return;
        };
        let height = f64::from(self.score_rect().h) / self.zoom;
        if slot.top - 3.0 < self.scroll {
            self.scroll = (slot.top - 3.0).max(0.0);
        } else if slot.top + 7.0 > self.scroll + height {
            self.scroll = slot.top + 7.0 - height;
        }
        self.clamp_scroll();
    }

    // Drawing.

    /// Draws the whole window.
    pub fn draw(&self, canvas: &mut Canvas) {
        let config = Rc::clone(&self.config);
        self.draw_score(canvas);
        self.draw_status(canvas);
        let title = self.title();
        furniture::draw(
            canvas,
            &self.furniture,
            &config.font,
            &Furniture {
                title: &title,
                focused: self.focused,
                vertical: self.extent(),
                horizontal: Extent {
                    total: 1,
                    visible: 1,
                    offset: 0,
                },
            },
        );
        self.popups.draw(canvas, &config.font);
        self.draw_picker(canvas);
        self.draw_closing(canvas);
        let bounds = Rect::new(0, 0, self.furniture.w, self.furniture.h);
        self.info.draw(canvas, bounds, &self.config.font);
    }

    fn draw_score(&self, canvas: &mut Canvas) {
        let r = self.score_rect();
        let s = canvas.scale();
        let (w, h) = ((r.w.max(1) * s) as u32, (r.h.max(1) * s) as u32);
        let Some(mut pixmap) = Pixmap::new(w, h) else {
            return;
        };
        pixmap.fill(Color::WHITE);
        let layout = self.layout();
        let device = View {
            k: self.zoom * f64::from(s),
            ..self.view()
        };
        render::render(&layout, &self.config.glyphs, &mut pixmap.as_mut(), device);
        let mut rgb = vec![0; (w * h) as usize];
        for (px, out) in pixmap.data().chunks(4).zip(&mut rgb) {
            *out = u32::from(px[0]) << 16 | u32::from(px[1]) << 8 | u32::from(px[2]);
        }
        canvas.blit_device(r.x * s, r.y * s, w as i32, &rgb);
        self.draw_texts(canvas, &layout, r);
        if let Some(slot) = layout.slot(self.caret.staff, self.caret.event) {
            let view = self.view();
            let (x, y) = view.px(slot.x, slot.top - 1.0);
            let caret = Rect::new(
                r.x + x.round() as i32 - 1,
                r.y + y.round() as i32,
                2,
                (6.0 * self.zoom) as i32,
            );
            canvas.fill(caret.intersect(&r), DARK_BLUE);
        }
    }

    fn draw_texts(&self, canvas: &mut Canvas, layout: &Layout, r: Rect) {
        let font = &self.config.font;
        let view = self.view();
        for mark in &layout.marks {
            let Mark::Text { x, y, text, align } = mark else {
                continue;
            };
            let (px, py) = view.px(*x, *y);
            let width = font.str_width(text);
            let left = match align {
                Align::Left => px as i32,
                Align::Centre => px as i32 - width / 2,
                Align::Right => px as i32 - width,
            };
            let (tx, ty) = (r.x + left, r.y + py as i32);
            if ty >= r.y && ty + font.height <= r.bottom() {
                font.draw_str(canvas, tx, ty, text, BLACK);
            }
        }
    }

    fn draw_status(&self, canvas: &mut Canvas) {
        let r = self.status_rect();
        canvas.fill(r, GREY1);
        canvas.fill(Rect::new(r.x, r.y, r.w, 1), GREY4);
        let config = Rc::clone(&self.config);
        let font = &config.font;
        let (x, y) = (r.x + 4, r.y + 3);
        if let (Some(p), Some(field)) = (&self.prompt, self.prompt_field()) {
            font.draw_str(canvas, x, y, &p.label(), BLACK);
            p.text.draw(canvas, field, font, true);
            return;
        }
        let text = self
            .popups
            .hover_help(&self.menu_context(&config))
            .or_else(|| self.message.clone())
            .unwrap_or_else(|| self.hint());
        font.draw_str(canvas, x, y, &text, BLACK);
    }

    /// The value being entered and where the caret is.
    fn hint(&self) -> String {
        let names = ["whole", "half", "quarter", "8th", "16th", "32nd"];
        let value = names[usize::from(self.duration.log.min(5))];
        let dotted = if self.duration.dots > 0 {
            "dotted "
        } else {
            ""
        };
        format!(
            "Staff {}, {dotted}{value}: a-g note, 0 rest, 1-6 value, 7 8 9 natural sharp flat, . dot",
            self.caret.staff + 1
        )
    }
}

/// White, for tests of what is drawn.
#[cfg(test)]
const PAPER: u32 = wimp::palette::WHITE;

#[cfg(test)]
fn test_editor() -> Editor {
    let mut ed = Editor::new(Rc::new(Config::builtin()));
    ed.handle(Input::Resize { w: 640, h: 480 });
    ed
}

#[cfg(test)]
fn run_str(ed: &mut Editor, src: &str) -> Action {
    ed.run(&wimp::command::parse(src).expect("valid command"))
}

#[cfg(test)]
fn typed(ed: &mut Editor, s: &str) {
    s.chars().for_each(|c| {
        ed.handle(Input::Char(c));
    });
}

/// The editor as one of the windows [`wimp::frontend::run`] shows.
impl wimp::app::View for Editor {
    fn handle(&mut self, input: Input) -> Action {
        Editor::handle(self, input)
    }

    fn draw(&self, canvas: &mut Canvas) {
        Editor::draw(self, canvas);
    }

    fn title(&self) -> String {
        Editor::title(self)
    }

    fn report(&mut self, message: String) {
        Editor::report(self, message);
    }

    fn new_window(&mut self) -> Option<Editor> {
        Some(Editor::new(Rc::clone(&self.config)))
    }

    /// A score another application hands over, a file manager's double
    /// click: in this window while it is untouched, else in a new one.
    fn open_file(&mut self, path: &Path) -> Action {
        self.open_window(path.to_owned())
    }

    /// The score changed elsewhere; the window keeps its file, zoom and
    /// the caret, moved back if its staff or note is gone.
    fn absorb(&mut self, snapshot: &[u8]) -> bool {
        let Some(score) = snapshot::Document::parse(snapshot)
            .and_then(|kept| lily::read(std::str::from_utf8(&kept.bytes).ok()?).ok())
        else {
            return false;
        };
        if lily::write(&score) == lily::write(&self.doc.score) {
            return true;
        }
        self.doc.edit(|s| *s = score);
        let staves = &self.doc.score.staves;
        self.caret.staff = self.caret.staff.min(staves.len().saturating_sub(1));
        let events = staves.get(self.caret.staff).map_or(0, |s| s.events.len());
        self.caret.event = self.caret.event.min(events);
        true
    }

    /// The open file picker lists `dir` once a shared session's host
    /// lent its files.
    fn files_arrived(&mut self, dir: &Path) -> Action {
        if let Some((picker, _)) = &mut self.picker {
            picker.files_arrived(dir);
        }
        Action::None
    }

    /// The score as LilyPond, unsaved changes included.
    fn snapshot(&self) -> Option<Vec<u8>> {
        let kept = snapshot::Document {
            path: self.doc.path.clone(),
            modified: self.doc.modified(),
            bytes: lily::write(&self.doc.score).into_bytes(),
        };
        Some(kept.to_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshots_bring_windows_back() {
        let cases = [
            (None, ""),
            (Some("/home/a.ly"), ""),
            (None, "ceg"),
            (Some("/home/b.ly"), "gab"),
        ];
        for (path, notes) in cases {
            let mut ed = test_editor();
            ed.doc.path = path.map(PathBuf::from);
            typed(&mut ed, notes);
            let kept = wimp::app::View::snapshot(&ed).expect("a snapshot");
            let back = Editor::restore(&kept, Rc::clone(&ed.config)).expect("restored");
            let label = format!("{path:?} {notes:?}");
            assert_eq!(back.title(), ed.title(), "{label}");
            assert_eq!(wimp::app::View::snapshot(&back), Some(kept), "{label}");
        }
    }

    #[test]
    fn absorbing_takes_the_score_and_keeps_the_file() {
        let theirs = |notes: &str| {
            let mut ed = test_editor();
            typed(&mut ed, notes);
            wimp::app::View::snapshot(&ed).expect("a snapshot")
        };
        let cases = [
            ("same", theirs("cde"), true, false, true),
            ("longer", theirs("cdefg"), true, true, true),
            ("shorter", theirs("c"), true, true, false),
            ("garbage", b"-\n\\nonsense {".to_vec(), false, false, true),
        ];
        let mine = std::env::temp_dir().join(format!("stich-absorb-{}.ly", std::process::id()));
        for (label, snapshot, absorbs, modifies, keeps_caret) in cases {
            let mut ed = test_editor();
            ed.doc.path = Some(mine.clone());
            typed(&mut ed, "cde");
            ed.doc.save().expect("saved");
            let before = ed.caret.event;
            assert_eq!(
                wimp::app::View::absorb(&mut ed, &snapshot),
                absorbs,
                "{label}"
            );
            assert_eq!(ed.doc.modified(), modifies, "{label}");
            let end = ed.doc.score.staves[0].events.len();
            let caret = if keeps_caret { before } else { end };
            assert_eq!(ed.caret.event, caret, "{label}");
            assert_eq!(ed.doc.path.as_ref(), Some(&mine), "{label}");
        }
        std::fs::remove_file(&mine).expect("cleanup");
    }

    #[test]
    fn scores_handed_over_take_untouched_windows() {
        let path = std::env::temp_dir().join(format!("stich-handed-{}.ly", std::process::id()));
        std::fs::write(&path, "{ c'4 }").expect("temp file");
        for touched in [false, true] {
            let mut ed = test_editor();
            if touched {
                typed(&mut ed, "c");
            }
            let window = match (touched, wimp::app::View::open_file(&mut ed, &path)) {
                (false, Action::Replace(window)) | (true, Action::Open(window)) => window,
                (_, other) => panic!("touched {touched}: {other:?}"),
            };
            assert_eq!(window.title(), path.display().to_string());
        }
        std::fs::remove_file(&path).expect("cleanup");
    }

    #[test]
    fn a_new_score_draws_staff_lines_and_a_caret() {
        let ed = test_editor();
        let mut px = vec![0u32; 640 * 480];
        let mut canvas = Canvas::new(&mut px, 640, 480);
        ed.draw(&mut canvas);
        assert!(px.contains(&PAPER));
        assert!(px.contains(&DARK_BLUE), "the caret");
        assert!(px.contains(&BLACK), "staff lines");
    }

    #[test]
    fn clicks_put_the_caret_on_the_nearest_staff() {
        let mut ed = test_editor();
        run_str(&mut ed, "STAFFADD \"bass\"");
        typed(&mut ed, "cde");
        let r = ed.score_rect();
        let layout = ed.layout().clone();
        let slot = layout.slot(0, 2).expect("a slot");
        let (x, y) = ed.view().px(slot.x, slot.top + 2.0);
        ed.handle(Input::Press {
            x: r.x + x as i32,
            y: r.y + y as i32,
            button: Button::Select,
        });
        assert_eq!(ed.caret, Caret { staff: 0, event: 2 });
    }
}
