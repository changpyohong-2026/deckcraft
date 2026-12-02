//! DeckCraft's egui frontend: a PowerPoint-style UI over `deckcraft-engine`.
//!
//! The UI is thin: every action goes through [`SlideApp::run`], which handles UI commands
//! (views, panes, zoom) here and sends everything else to the engine. The ribbon, menus,
//! shortcuts, the command palette and the control channel all share that entry point.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

/// A user-visible English string in the interface language ([`i18n::t`]); a macro so it never
/// clashes with the `t` (design tokens) locals used throughout the UI.
macro_rules! tl {
    ($s:expr) => {
        $crate::i18n::t($s)
    };
}

pub mod canvas;
pub mod control;
pub mod credits;
pub mod dialogs;
pub mod fillui;
pub mod i18n;
pub mod icons;
pub mod media;
pub mod menus;
pub mod panes;
pub mod ribbon;
pub mod show;
pub mod sorter;
pub mod status;
pub mod textures;
pub mod theme;
pub mod thumbs;
pub mod widgets;

use std::sync::mpsc::{Receiver, Sender};

use deckcraft_engine::{Mods, Session, UiRequest};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub use control::{ControlRequest, ControlResponse};

pub type ReadFn = Box<dyn Fn(&str) -> Result<Vec<u8>, String>>;
pub type WriteFn = Box<dyn FnMut(&str, &[u8]) -> Result<(), String>>;
pub type PickFn = Box<dyn FnMut(&str) -> Option<String>>;
pub type OpenAsyncFn = Box<dyn FnMut(&str)>;
pub type DownloadFn = Box<dyn FnMut(&str, &[u8])>;
/// Files `(name, bytes)` delivered asynchronously by the host (web file picker, dropped files).
pub type Inbox = std::sync::Arc<std::sync::Mutex<Vec<(String, Vec<u8>)>>>;

/// Platform services injected by the host (desktop or web).
#[derive(Default)]
pub struct Services {
    /// Open-file dialog for a purpose (`open`, `picture`, `audio`, `video`) → path.
    pub pick_open: Option<PickFn>,
    /// Save dialog with a suggested name → path.
    pub pick_save: Option<PickFn>,
    pub read: Option<ReadFn>,
    pub write: Option<WriteFn>,
    /// Asynchronous open dialog (web): the chosen file arrives through `inbox`.
    pub open_async: Option<OpenAsyncFn>,
    /// Hand bytes to the user as a named file (browser download).
    pub download: Option<DownloadFn>,
    pub inbox: Option<Inbox>,
    /// Image on the system clipboard (PNG bytes), when the host can read one.
    pub clipboard_image: Option<Box<dyn FnMut() -> Option<Vec<u8>>>>,
    /// Audio output for media playback (cpal on desktop); without one media plays silently.
    pub audio_out: Option<Box<dyn deckcraft_media::AudioOut>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewMode {
    #[default]
    Normal,
    Outline,
    Sorter,
    NotesPage,
    Reading,
}

/// Persisted UI state.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UiState {
    pub brightness: theme::Brightness,
    pub tab: String,
    pub ribbon_collapsed: bool,
    pub view: ViewMode,
    pub notes: bool,
    pub notes_height: f32,
    pub thumbs_width: f32,
    /// Open task pane: `format`, `animation`, `selection`, `comments`, `designer`, `background`.
    pub pane: Option<String>,
    pub pane_width: f32,
    pub ruler: bool,
    pub gridlines: bool,
    pub guides: bool,
    pub smart_guides: bool,
    /// None = fit to window.
    pub zoom: Option<f32>,
    pub sorter_zoom: f32,
    pub recent: Vec<String>,
    pub presenter_view: bool,
    pub ui_scale: f32,
    /// Format Shape pane: tab (`fill`, `effects`, `size`, `picture`, `text`).
    pub format_tab: String,
    pub grayscale: bool,
    /// Interface language: `auto` (the system locale), `en` or `ko` ([`i18n::Lang::from_pref`]).
    pub interface_language: String,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            brightness: theme::Brightness::Light,
            tab: "Home".into(),
            ribbon_collapsed: false,
            view: ViewMode::Normal,
            notes: true,
            notes_height: 52.0,
            thumbs_width: 236.0,
            pane: None,
            pane_width: 300.0,
            ruler: false,
            gridlines: false,
            guides: false,
            smart_guides: true,
            zoom: None,
            sorter_zoom: 1.0,
            recent: vec![],
            presenter_view: true,
            ui_scale: 1.0,
            format_tab: "fill".into(),
            grayscale: false,
            interface_language: "auto".into(),
        }
    }
}

/// UI-only commands (id, label, shortcut, params).
pub const UI_COMMANDS: &[(&str, &str, Option<&str>, &str)] = &[
    ("view.normal", "Normal", None, "{}"),
    ("view.outline", "Outline View", None, "{}"),
    ("view.sorter", "Slide Sorter", None, "{}"),
    ("view.notesPage", "Notes Page", None, "{}"),
    ("view.reading", "Reading View", None, "{}"),
    ("view.notes", "Notes", None, "{on?: bool}"),
    ("view.ruler", "Ruler", None, "{on?: bool}"),
    ("view.gridlines", "Gridlines", Some("Shift+F9"), "{on?: bool}"),
    ("view.guides", "Guides", Some("Alt+F9"), "{on?: bool}"),
    ("view.zoomIn", "Zoom In", Some("Cmd+="), "{}"),
    ("view.zoomOut", "Zoom Out", Some("Cmd+-"), "{}"),
    ("view.zoom", "Zoom…", None, "{percent}"),
    ("view.fit", "Fit to Window", None, "{}"),
    ("view.pane", "Task Pane", None, "{pane: format|animation|selection|comments|designer|background|null}"),
    ("view.tab", "Ribbon Tab", None, "{tab}"),
    ("view.collapseRibbon", "Collapse the Ribbon", Some("Cmd+F1"), "{}"),
    ("view.dark", "Dark Mode", None, "{on?: bool}"),
    ("view.grayscale", "Grayscale", None, "{on?: bool}"),
    ("show.start", "Slide Show", Some("F5"), "{from?: index}"),
    ("show.presenter", "Presenter View", None, "{on?: bool}"),
    ("show.end", "End Show", None, "{}"),
    ("app.about", "About DeckCraft", None, "{}"),
    ("app.palette", "Command Palette", Some("Cmd+Shift+P"), "{}"),
    ("app.preferences", "Preferences…", Some("Cmd+,"), "{}"),
    ("app.openDialog", "Open…", None, "{purpose?}"),
    ("app.insertPictureDialog", "Picture from File…", None, "{}"),
    ("app.insertAudioDialog", "Audio from File…", None, "{}"),
    ("app.insertVideoDialog", "Video from File…", None, "{}"),
    ("app.saveAsDialog", "Save As…", None, "{}"),
    ("app.exportDialog", "Export…", None, "{}"),
    ("app.dialog", "Open Dialog", None, "{id}"),
    ("app.links", "Community Links", None, "{}"),
];

pub struct Perf {
    pub frame_ms: f64,
    pub render_ms: f64,
    pub fps: f64,
}

/// The active document, selection and history just before an IME composition was first typed.
pub(crate) struct ImeBase {
    uid: u64,
    doc: std::sync::Arc<deckcraft_model::Presentation>,
    selection: deckcraft_engine::Selection,
    undo_len: usize,
    redo: Vec<deckcraft_engine::HistoryEntry>,
}

pub struct SlideApp {
    pub session: Session,
    pub services: Services,
    pub ui: UiState,
    pub textures: textures::Textures,
    pub control_rx: Option<Receiver<ControlRequest>>,
    pub dialog: Option<dialogs::Dialog>,
    pub show: Option<show::Show>,
    /// Audio/video playback (editor control bar, slide show, `media.*` commands).
    pub media: media::MediaHost,
    pub status: Option<(String, f64)>,
    pub perf: Perf,
    /// Synthetic input events (control channel `ui.click` etc.), injected one per frame.
    pub synthetic: Vec<egui::Event>,
    /// Canvas screen rect and points-per-slide-point scale (for control & tests).
    pub canvas_rect: Option<egui::Rect>,
    pub canvas_scale: f32,
    pub slide_rect: Option<egui::Rect>,
    pub palette: Option<(String, usize)>,
    /// Integrated title bar (macOS traffic lights over our chrome).
    pub integrated_titlebar: bool,
    pending_urls: Vec<String>,
    shot_token: u64,
    queued_shots: Vec<(u64, f64, u32)>,
    pending_shots: Vec<(u64, Option<String>, Sender<ControlResponse>, f64)>,
    styled: bool,
    restyle: bool,
    fonts_ready: bool,
    last_time: f64,
    /// When AutoRecover data was last written (seconds, egui time).
    pub last_recovery: f64,
    /// Quit was confirmed (changes saved or discarded): let the window close.
    pub quit_confirmed: bool,
    pub(crate) notes_buf: (u64, usize, String),
    /// IME composition in progress: the document before it began. The composition is typed into
    /// the text box right away (like a terminal) and replaced on every update and on commit.
    pub(crate) ime_base: Option<ImeBase>,
    /// Thumbnail pane drag (slide index, current drop index).
    pub(crate) thumb_drag: Option<(usize, usize)>,
}

impl SlideApp {
    pub fn new(session: Session, mut services: Services) -> Self {
        let audio_out = services.audio_out.take();
        SlideApp {
            session,
            services,
            ui: UiState::default(),
            textures: textures::Textures::default(),
            control_rx: None,
            dialog: None,
            show: None,
            media: media::MediaHost::new(audio_out),
            status: None,
            perf: Perf { frame_ms: 0.0, render_ms: 0.0, fps: 0.0 },
            synthetic: vec![],
            canvas_rect: None,
            canvas_scale: 1.0,
            slide_rect: None,
            palette: None,
            integrated_titlebar: false,
            pending_urls: vec![],
            shot_token: 0,
            queued_shots: vec![],
            pending_shots: vec![],
            styled: false,
            restyle: true,
            fonts_ready: false,
            last_time: 0.0,
            last_recovery: 0.0,
            quit_confirmed: false,
            notes_buf: (0, usize::MAX, String::new()),
            ime_base: None,
            thumb_drag: None,
        }
    }

    pub fn with_control(mut self, rx: Receiver<ControlRequest>) -> Self {
        self.control_rx = Some(rx);
        self
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), now_ms()));
    }

    /// Run a command by id (UI commands here, everything else in the engine). Errors show in the
    /// status bar and are returned.
    pub fn run(&mut self, id: &str, params: Value) -> Result<Value, String> {
        let r = if UI_COMMANDS.iter().any(|c| c.0 == id) {
            self.run_ui(id, &params)
        } else {
            self.session.execute(id, &params).map_err(|e| e.to_string())
        };
        if let Err(e) = &r {
            self.set_status(e.clone());
        }
        self.drain_requests();
        r
    }

    fn flag(&mut self, params: &Value, cur: bool) -> bool {
        params.get("on").and_then(Value::as_bool).unwrap_or(!cur)
    }

    fn run_ui(&mut self, id: &str, p: &Value) -> Result<Value, String> {
        match id {
            "view.normal" => self.ui.view = ViewMode::Normal,
            "view.outline" => self.ui.view = ViewMode::Outline,
            "view.sorter" => self.ui.view = ViewMode::Sorter,
            "view.notesPage" => self.ui.view = ViewMode::NotesPage,
            "view.reading" => self.start_show(self.session.active().map(|d| d.selection.slide).unwrap_or(0), true),
            "view.notes" => self.ui.notes = self.flag(p, self.ui.notes),
            "view.ruler" => self.ui.ruler = self.flag(p, self.ui.ruler),
            "view.gridlines" => self.ui.gridlines = self.flag(p, self.ui.gridlines),
            "view.guides" => self.ui.guides = self.flag(p, self.ui.guides),
            "view.zoomIn" | "view.zoomOut" => {
                let cur = self.ui.zoom.unwrap_or(self.canvas_scale);
                let steps = [0.1, 0.25, 0.33, 0.5, 0.66, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];
                let next = if id == "view.zoomIn" {
                    steps.iter().copied().find(|s| *s > cur + 0.01).unwrap_or(4.0)
                } else {
                    steps.iter().rev().copied().find(|s| *s < cur - 0.01).unwrap_or(0.1)
                };
                self.ui.zoom = Some(next);
            }
            "view.zoom" => {
                let pct = p.get("percent").and_then(Value::as_f64).ok_or("missing `percent`")?;
                self.ui.zoom = Some((pct as f32 / 100.0).clamp(0.1, 4.0));
            }
            "view.fit" => self.ui.zoom = None,
            "view.pane" => {
                let pane = p.get("pane").and_then(Value::as_str).map(String::from);
                self.ui.pane =
                    if pane.is_some() && pane == self.ui.pane && p.get("toggle").and_then(Value::as_bool).unwrap_or(false) { None } else { pane };
                if let Some(tab) = p.get("tab").and_then(Value::as_str) {
                    self.ui.format_tab = tab.to_string();
                }
            }
            "view.tab" => {
                let tab = p.get("tab").and_then(Value::as_str).ok_or("missing `tab`")?;
                self.ui.tab = tab.to_string();
                self.ui.ribbon_collapsed = false;
            }
            "view.collapseRibbon" => self.ui.ribbon_collapsed = !self.ui.ribbon_collapsed,
            "view.dark" => {
                let on = self.flag(p, self.ui.brightness == theme::Brightness::Dark);
                self.ui.brightness = if on { theme::Brightness::Dark } else { theme::Brightness::Light };
                self.restyle = true;
            }
            "view.grayscale" => self.ui.grayscale = self.flag(p, self.ui.grayscale),
            "show.start" => {
                let from = p.get("from").and_then(Value::as_u64).map(|v| v as usize).unwrap_or(0);
                self.start_show(from, false);
            }
            "show.presenter" => self.ui.presenter_view = self.flag(p, self.ui.presenter_view),
            "show.end" => {
                self.show = None;
                self.media.stop_owned(media::Owner::Show);
            }
            "app.about" => self.dialog = Some(dialogs::Dialog::new("about")),
            "app.palette" => self.palette = Some((String::new(), 0)),
            "app.preferences" => self.dialog = Some(dialogs::Dialog::new("preferences")),
            "app.openDialog" => self.pick_and_open(),
            "app.insertPictureDialog" => self.pick_and_insert("picture", "insert.picture"),
            "app.insertAudioDialog" => self.pick_and_insert("audio", "insert.audio"),
            "app.insertVideoDialog" => self.pick_and_insert("video", "insert.video"),
            "app.saveAsDialog" => self.save_as_dialog(deckcraft_engine::cmd::file::DEFAULT_SAVE_EXT),
            "app.exportDialog" => self.dialog = Some(dialogs::Dialog::new("export")),
            "app.dialog" => {
                let d = p.get("id").and_then(Value::as_str).ok_or("missing `id`")?;
                self.dialog = Some(dialogs::Dialog::new(d));
            }
            "app.links" => {
                use deckcraft_engine::links::*;
                return Ok(json!({"discord": DISCORD, "website": WEBSITE, "apps": APPS, "appPage": APP_PAGE, "github": GITHUB}));
            }
            _ => return Err(format!("unknown UI command `{id}`")),
        }
        Ok(Value::Null)
    }

    pub fn start_show(&mut self, from: usize, reading: bool) {
        self.media.stop_owned(media::Owner::Editor);
        if let Some(d) = self.session.active() {
            self.show = Some(show::Show::new(&d.doc, from, reading, self.ui.presenter_view && !reading));
        }
    }

    fn pick_and_open(&mut self) {
        if let Some(pick) = self.services.pick_open.as_mut() {
            if let Some(path) = pick("open") {
                let _ = self.open_path(&path);
            }
        } else if let Some(f) = self.services.open_async.as_mut() {
            f("open");
        }
    }

    pub fn open_path(&mut self, path: &str) -> Result<(), String> {
        self.session.execute("file.open", &json!({"path": path})).map_err(|e| e.to_string())?;
        self.ui.recent.retain(|p| p != path);
        self.ui.recent.insert(0, path.to_string());
        self.ui.recent.truncate(12);
        self.ui.view = ViewMode::Normal;
        Ok(())
    }

    fn pick_and_insert(&mut self, purpose: &str, cmd: &str) {
        if let Some(pick) = self.services.pick_open.as_mut() {
            if let Some(path) = pick(purpose) {
                let r = match self.services.read.as_ref().map(|r| r(&path)) {
                    Some(Ok(bytes)) => {
                        let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        self.session.execute(cmd, &json!({"name": name, "data": deckcraft_engine::cmd::base64_encode(&bytes)}))
                    }
                    _ => self.session.execute(cmd, &json!({"path": path})),
                };
                if let Err(e) = r {
                    self.set_status(e.to_string());
                }
            }
        } else if let Some(f) = self.services.open_async.as_mut() {
            f(purpose);
        }
    }

    pub fn save_as_dialog(&mut self, format: &str) {
        let name = self.session.active().map(|d| d.title()).unwrap_or_else(|| "Presentation".into());
        let ext = if format == "pptx" { "pptx" } else { "deckcraft" };
        let suggested = format!("{name}.{ext}");
        if let Some(pick) = self.services.pick_save.as_mut() {
            if let Some(path) = pick(&suggested) {
                match self.session.execute("file.saveAs", &json!({"path": path})) {
                    Ok(saved) => {
                        // The engine may have completed the name (a typed name gets `.pptx`).
                        let path = saved["path"].as_str().map(String::from).unwrap_or(path);
                        self.set_status(format!("Saved {path}"));
                        self.ui.recent.retain(|p| *p != path);
                        self.ui.recent.insert(0, path);
                    }
                    Err(e) => self.set_status(e.to_string()),
                }
            }
        } else if let Some(dl) = self.services.download.as_mut()
            && let Some(d) = self.session.active()
        {
            match deckcraft_engine::cmd::file::save_bytes(&d.doc, ext) {
                Ok(bytes) => dl(&suggested, &bytes),
                Err(e) => self.set_status(e.to_string()),
            }
        }
    }

    /// Save every presentation with unsaved changes (asking for a location where needed).
    /// Returns false if one wasn't saved (cancelled or failed).
    pub fn save_all(&mut self) -> bool {
        let dirty: Vec<usize> = self.session.documents().iter().enumerate().filter(|(_, d)| d.is_dirty()).map(|(i, _)| i).collect();
        for i in dirty {
            self.session.set_active(i);
            self.save();
            if self.session.documents().get(i).is_some_and(|d| d.is_dirty()) {
                return false;
            }
        }
        true
    }

    pub fn save(&mut self) {
        if self.session.active().and_then(|d| d.path.clone()).is_some() {
            match self.session.execute("file.save", &json!({})) {
                Ok(_) => self.set_status("Saved"),
                Err(e) => self.set_status(e.to_string()),
            }
        } else {
            self.save_as_dialog(deckcraft_engine::cmd::file::DEFAULT_SAVE_EXT);
        }
    }

    /// Act on requests commands left for the UI.
    fn drain_requests(&mut self) {
        for r in std::mem::take(&mut self.session.ui_requests) {
            match r {
                UiRequest::Dialog { id, params } => {
                    let mut d = dialogs::Dialog::new(&id);
                    d.params = params;
                    self.dialog = Some(d);
                }
                UiRequest::Pane { id } => self.ui.pane = Some(id),
                UiRequest::StartShow { from } => self.start_show(from, false),
                UiRequest::Message { text } => self.set_status(text),
                UiRequest::PickFile { purpose } => {
                    if purpose == "saveAs" {
                        self.save_as_dialog(deckcraft_engine::cmd::file::DEFAULT_SAVE_EXT);
                    }
                }
                UiRequest::Media { action, shape, ms } => {
                    let owner = if self.show.is_some() { media::Owner::Show } else { media::Owner::Editor };
                    if let Some(doc) = self.session.active().map(|d| d.doc.clone()) {
                        self.media.request(&doc, &action, shape, ms, owner);
                    }
                }
            }
        }
    }

    fn drain_inbox(&mut self) {
        let Some(inbox) = self.services.inbox.clone() else { return };
        let files: Vec<(String, Vec<u8>)> = inbox.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default();
        for (name, bytes) in files {
            self.open_or_insert_bytes(&name, &bytes);
        }
    }

    /// A dropped or picked file: presentations open, media is inserted.
    pub fn open_or_insert_bytes(&mut self, name: &str, bytes: &[u8]) {
        let lower = name.to_ascii_lowercase();
        let data = deckcraft_engine::cmd::base64_encode(bytes);
        let ct = deckcraft_engine::cmd::insert::content_type(name, bytes);
        let cmd = if lower.ends_with(".deckcraft")
            || lower.ends_with(".slidecraft")
            || lower.ends_with(".pptx")
            || lower.ends_with(".potx")
            || lower.ends_with(".ppsx")
        {
            "file.openBytes"
        } else if ct.starts_with("image/") {
            "insert.picture"
        } else if ct.starts_with("audio/") {
            "insert.audio"
        } else if ct.starts_with("video/") {
            "insert.video"
        } else if lower.ends_with(".txt") || lower.ends_with(".md") {
            "slide.fromOutline"
        } else {
            self.set_status(format!("{name}: DeckCraft can't open this kind of file"));
            return;
        };
        let p = if cmd == "slide.fromOutline" { json!({"text": String::from_utf8_lossy(bytes)}) } else { json!({"name": name, "data": data}) };
        if self.session.active().is_none() && cmd != "file.openBytes" {
            let _ = self.session.execute("file.new", &json!({}));
        }
        if let Err(e) = self.session.execute(cmd, &p) {
            self.set_status(e.to_string());
        }
    }

    /// Per-frame logic before layout: styles, control requests, screenshots, shortcuts.
    pub fn logic(&mut self, ctx: &egui::Context) {
        // Ctrl+= / Ctrl+- / Ctrl+0 zoom the slide (menus.rs), not the whole interface.
        if ctx.options(|o| o.zoom_with_keyboard) {
            ctx.options_mut(|o| o.zoom_with_keyboard = false);
        }
        let scale = self.ui.ui_scale.clamp(0.5, 3.0);
        if (ctx.zoom_factor() - scale).abs() > 1e-3 {
            ctx.set_zoom_factor(scale);
        }
        if !self.styled {
            theme::install_fonts(ctx);
            self.styled = true;
            self.restyle = true;
        } else {
            self.fonts_ready = true;
        }
        if self.restyle {
            theme::apply(ctx, &theme::Tokens::for_brightness(self.ui.brightness));
            self.restyle = false;
        }
        let now = ctx.input(|i| i.time);
        let dt = now - self.last_time;
        if dt > 0.0 {
            self.perf.fps = self.perf.fps * 0.9 + (1.0 / dt).min(240.0) * 0.1;
        }
        self.last_time = now;
        self.drain_control(ctx);
        if self.fonts_ready {
            self.drain_inbox();
        }
        if !self.synthetic.is_empty() {
            ctx.request_repaint();
        }
        self.collect_screenshots(ctx);
        self.issue_screenshots(ctx);
        // Closing the window with unsaved changes asks first.
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit_confirmed && self.session.documents().iter().any(|d| d.is_dirty()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.show = None;
            if self.dialog.as_ref().is_none_or(|d| d.id != "quit") {
                self.dialog = Some(dialogs::Dialog::new("quit"));
            }
        }
        // AutoRecover: unsaved presentations are written to the recovery folder periodically.
        if self.session.recovery_dir.is_some() && now - self.last_recovery > (self.session.prefs.recovery_minutes * 60.0).max(10.0) {
            self.last_recovery = now;
            if self.session.documents().iter().any(|d| d.is_dirty())
                && let Err(e) = self.session.execute("file.recovery.save", &json!({}))
            {
                self.set_status(format!("Couldn't save AutoRecover information: {e}"));
            }
        }
        // On the web, dropped files can only be read asynchronously: the host reads them and
        // delivers them through `Services::inbox`.
        #[cfg(not(target_arch = "wasm32"))]
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            self.open_dropped(f.path(), || f.bytes());
        }
    }

    /// A file dropped on the window. Presentations open from their path, like File > Open, so the
    /// document remembers where it came from and Save writes it back in the same format; other
    /// files (pictures, media, outlines) are read and inserted.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_dropped(&mut self, path: &std::path::Path, read: impl FnOnce() -> Result<Vec<u8>, String>) {
        let path_str = path.to_string_lossy().to_string();
        let is_presentation =
            ["deckcraft", "slidecraft", "pptx", "potx", "ppsx"].iter().any(|e| path.extension().is_some_and(|x| x.eq_ignore_ascii_case(e)));
        if is_presentation {
            if let Err(e) = self.open_path(&path_str) {
                self.set_status(e);
            }
            return;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "dropped file".into());
        match read() {
            Ok(bytes) => self.open_or_insert_bytes(&name, &bytes),
            Err(e) => self.set_status(e),
        }
    }

    /// Inject synthetic events (one pointer event per frame).
    pub fn raw_input_hook(&mut self, raw: &mut egui::RawInput) {
        if self.synthetic.is_empty() {
            return;
        }
        let n = match self.synthetic.first() {
            Some(egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. }) => 1,
            _ => self.synthetic.iter().position(|e| matches!(e, egui::Event::Key { pressed: false, .. })).map_or(self.synthetic.len(), |i| i + 1),
        };
        if let Some(egui::Event::PointerMoved(p) | egui::Event::PointerButton { pos: p, .. }) = self.synthetic.first() {
            raw.events.push(egui::Event::PointerMoved(*p));
        }
        let n = n.min(self.synthetic.len());
        raw.events.extend(self.synthetic.drain(..n));
    }

    /// Put the active document back as it was before the IME composition (if one is in progress).
    fn ime_restore(&mut self) {
        let Some(b) = &self.ime_base else { return };
        if let Some(st) = self.session.active_mut()
            && st.uid == b.uid
        {
            st.doc = b.doc.clone();
            st.selection = b.selection.clone();
            st.history.undo.truncate(b.undo_len);
            st.history.redo = b.redo.clone();
            st.revision += 1;
        } else {
            self.ime_base = None;
        }
    }

    /// Type IME text where slide text can be typed; `composing` remembers the document first.
    fn ime_type(&mut self, text: &str, composing: bool) {
        let Some(st) = self.session.active() else { return };
        if st.selection.text.is_none() && st.selection.shapes.len() != 1 {
            self.ime_base = None;
            return;
        }
        if composing && self.ime_base.is_none() {
            self.ime_base = Some(ImeBase {
                uid: st.uid,
                doc: st.doc.clone(),
                selection: st.selection.clone(),
                undo_len: st.history.undo.len(),
                redo: st.history.redo.clone(),
            });
        }
        if let Err(e) = self.session.type_text(text) {
            self.set_status(e.to_string());
        }
    }

    /// Run a command bound to a key; a failure shows in the status bar.
    fn run_key_command(&mut self, id: &str) {
        if let Err(e) = self.session.execute(id, &json!({})) {
            self.set_status(e.to_string());
        }
    }

    /// Keyboard and clipboard for the slide (when no text field has focus).
    fn keyboard(&mut self, ctx: &egui::Context) {
        if ctx.memory(|m| m.focused().is_some()) || self.dialog.as_ref().is_some_and(|d| d.modal()) || self.palette.is_some() {
            return;
        }
        // A composition can only be in progress where text is typed; never let a stale one
        // block the shortcuts below.
        if self.ime_base.is_some() && self.session.active().is_none_or(|d| d.selection.text.is_none() && d.selection.shapes.len() != 1) {
            self.ime_base = None;
        }
        let (events, shift) = ctx.input(|i| (i.events.clone(), i.modifiers.shift));
        let ime_log = std::env::var_os("DECKCRAFT_IME_LOG").is_some();
        for e in events {
            if ime_log && matches!(e, egui::Event::Ime(_) | egui::Event::Text(_)) {
                eprintln!("ime-log {e:?}");
            }
            match e {
                egui::Event::Text(t) => {
                    if self.session.active().is_some_and(|d| d.selection.text.is_some() || d.selection.shapes.len() == 1)
                        && let Err(e) = self.session.type_text(&t)
                    {
                        self.set_status(e.to_string());
                    }
                }
                // Input methods (Hangul, Kana, Pinyin…): the composition is typed into the text box at
                // once; each update and the commit first put the document back as it was before it.
                egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => {
                    self.ime_restore();
                    if text.is_empty() {
                        self.ime_base = None;
                    } else {
                        self.ime_type(&text, true);
                    }
                }
                egui::Event::Ime(egui::ImeEvent::Commit(t)) => {
                    self.ime_restore();
                    self.ime_base = None;
                    if !t.is_empty() {
                        self.ime_type(&t, false);
                    }
                }
                // egui turns Ctrl+Shift+C/V/X into Copy/Paste/Cut: with Shift they are Copy
                // Formatting (Format Painter), Paste Formatting and Strikethrough.
                // Nor do clipboard shortcuts while an input method is composing.
                egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) if self.ime_base.is_some() => {}
                egui::Event::Copy if shift => self.run_key_command("format.painter"),
                egui::Event::Cut if shift => self.run_key_command("format.strikethrough"),
                egui::Event::Paste(_) if shift && self.session.painter.is_some() => self.run_key_command("format.painterApply"),
                egui::Event::Paste(text) if shift => {
                    if let Err(e) = self.session.execute("edit.pasteText", &json!({"text": text})) {
                        self.set_status(e.to_string());
                    }
                }
                egui::Event::Copy => {
                    if let Ok(v) = self.session.execute("edit.copy", &json!({}))
                        && let Some(t) = v.get("text").and_then(Value::as_str)
                    {
                        ctx.copy_text(t.to_string());
                    }
                }
                egui::Event::Cut => {
                    if let Ok(v) = self.session.execute("edit.cut", &json!({}))
                        && let Some(t) = v.get("text").and_then(Value::as_str)
                    {
                        ctx.copy_text(t.to_string());
                    }
                }
                egui::Event::Paste(text) => {
                    // An image on the clipboard (screenshots, copied pictures) becomes a picture.
                    let img = if text.is_empty() { self.services.clipboard_image.as_mut().and_then(|f| f()) } else { None };
                    let r = match img {
                        Some(png) => self
                            .session
                            .execute("insert.picture", &json!({"name": "Pasted image.png", "data": deckcraft_engine::cmd::base64_encode(&png)})),
                        None => self.session.execute("edit.paste", &json!({"text": text})),
                    };
                    if let Err(e) = r {
                        self.set_status(e.to_string());
                    }
                }
                // No shortcut fires while an input method is composing (Hangul syllable not yet
                // committed); the IME owns those keys.
                egui::Event::Key { pressed: true, .. } if self.ime_base.is_some() => {}
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    let mods = Mods { shift: modifiers.shift, alt: modifiers.alt, cmd: modifiers.command || modifiers.ctrl };
                    if !self.session.tool.drawing_freeform() && menus::ui_shortcut(self, key, mods) {
                        continue;
                    }
                    // Shift+= arrives as Plus (Ctrl+Shift+= = superscript).
                    let name = if mods.shift && key == egui::Key::Plus { "=" } else { key_name(key) };
                    match self.session.key(name, mods) {
                        Ok(_) => {}
                        Err(e) => self.set_status(e.to_string()),
                    }
                }
                _ => {}
            }
        }
        self.drain_requests();
    }

    /// Lay out the whole window.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        i18n::set_current(i18n::Lang::from_pref(&self.ui.interface_language));
        let ctx = ui.ctx().clone();
        if !self.fonts_ready {
            ctx.request_repaint();
            return;
        }
        let t0 = now_ms();
        let t = theme::Tokens::get(&ctx);
        self.tick_media(&ctx);
        if self.show.is_some() {
            show::ui(self, ui);
            self.perf.frame_ms = now_ms() - t0;
            return;
        }
        self.keyboard(&ctx);
        ribbon::title_bar(self, ui);
        if self.session.active().is_some() {
            ribbon::show(self, ui);
            status::status_bar(self, ui);
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
            if self.session.active().is_none() {
                dialogs::start_screen(self, ui);
                return;
            }
            match self.ui.view {
                ViewMode::Sorter => sorter::show(self, ui),
                ViewMode::NotesPage => sorter::notes_page(self, ui),
                ViewMode::Outline | ViewMode::Normal | ViewMode::Reading => {
                    if self.ui.pane.is_some() {
                        panes::show(self, ui);
                    }
                    if self.ui.view == ViewMode::Outline {
                        sorter::outline_pane(self, ui);
                    } else {
                        thumbs::show(self, ui);
                    }
                    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.canvas)).show(ui, |ui| {
                        if self.ui.notes {
                            status::notes_pane(self, ui);
                        }
                        canvas::show(self, ui);
                    });
                }
            }
        });
        dialogs::show(self, &ctx);
        menus::palette(self, &ctx);
        for url in std::mem::take(&mut self.pending_urls) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        self.drain_requests();
        self.perf.frame_ms = now_ms() - t0;
    }

    /// Media clocks and video textures; the editor's media stops when its slide is left.
    fn tick_media(&mut self, ctx: &egui::Context) {
        if !self.media.any_active() {
            self.session.media_status.clear();
            return;
        }
        if self.show.is_none()
            && let Some(d) = self.session.active()
        {
            let here: Vec<deckcraft_model::ShapeId> = if d.selection.target == deckcraft_engine::Target::Slides {
                media::slide_media(&d.doc, d.selection.slide).into_iter().map(|m| m.0).collect()
            } else {
                vec![]
            };
            let gone: Vec<_> =
                self.media.ids().into_iter().filter(|id| !here.contains(id) && self.media.owner(*id) == Some(media::Owner::Editor)).collect();
            for id in gone {
                self.media.stop(id);
            }
        }
        self.media.tick(ctx, &mut self.session);
    }

    pub fn open_url(&mut self, url: &str) {
        self.pending_urls.push(url.to_string());
    }

    fn drain_control(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.control_rx.take() else { return };
        while let Ok(req) = rx.try_recv() {
            let reply = req.reply.clone();
            match control::handle(self, ctx, &req) {
                control::Outcome::Done(v) => {
                    let _ = reply.send(v);
                }
                control::Outcome::Screenshot { path } => {
                    self.shot_token += 1;
                    let token = self.shot_token;
                    self.queued_shots.push((token, now_ms() + 120.0, 0));
                    self.pending_shots.push((token, path, reply, now_ms() + 8000.0));
                }
            }
        }
        self.control_rx = Some(rx);
    }

    fn issue_screenshots(&mut self, ctx: &egui::Context) {
        let now = now_ms();
        self.queued_shots.retain_mut(|(token, at, frames)| {
            *frames += 1;
            if now >= *at && *frames >= 3 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(*token)));
                false
            } else {
                true
            }
        });
        if !self.queued_shots.is_empty() || !self.pending_shots.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    fn collect_screenshots(&mut self, ctx: &egui::Context) {
        if self.pending_shots.is_empty() {
            return;
        }
        let events: Vec<_> = ctx.input(|i| {
            i.raw
                .events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Screenshot { user_data, image, .. } => {
                        let token = user_data.data.as_ref().and_then(|d| d.downcast_ref::<u64>()).copied()?;
                        Some((token, image.clone()))
                    }
                    _ => None,
                })
                .collect()
        });
        for (token, image) in events {
            if let Some(i) = self.pending_shots.iter().position(|(t, ..)| *t == token) {
                let (_, path, reply, _) = self.pending_shots.remove(i);
                let _ = reply.send(control::save_screenshot(self, &image, path.as_deref()));
            }
        }
        let now = now_ms();
        self.pending_shots.retain(|(_, _, reply, deadline)| {
            if now < *deadline {
                return true;
            }
            let _ = reply.send(json!({"ok": false, "error": "no frame was presented (screen locked or window hidden); use ui.render"}));
            false
        });
    }
}

/// Engine key name for an egui key.
pub fn key_name(key: egui::Key) -> &'static str {
    use egui::Key::*;
    match key {
        Enter => "Enter",
        Escape => "Escape",
        Backspace => "Backspace",
        Delete => "Delete",
        Tab => "Tab",
        ArrowLeft => "Left",
        ArrowRight => "Right",
        ArrowUp => "Up",
        ArrowDown => "Down",
        Home => "Home",
        End => "End",
        PageUp => "PageUp",
        PageDown => "PageDown",
        Space => "Space",
        F2 => "F2",
        F5 => "F5",
        F7 => "F7",
        // Punctuation by its character, as the shortcuts are written (`Cmd+Shift+]`, `Cmd+Shift+.`);
        // with Shift the bracket keys arrive as braces.
        Period => ".",
        Comma => ",",
        Minus => "-",
        Equals => "=",
        Plus => "+",
        OpenBracket | OpenCurlyBracket => "[",
        CloseBracket | CloseCurlyBracket => "]",
        Backtick => "`",
        Semicolon | Colon => ";",
        Slash | Questionmark => "/",
        Backslash | Pipe => "\\",
        Quote => "'",
        other => other.name(),
    }
}

pub fn now_ms() -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
    }
    #[cfg(target_arch = "wasm32")]
    {
        js_now()
    }
}

#[cfg(target_arch = "wasm32")]
fn js_now() -> f64 {
    js_sys::Date::now()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use deckcraft_engine::Session;
    use serde_json::json;

    use super::*;

    /// An app whose save dialog records the suggested names and answers with `answer`.
    fn app_answering(answer: Option<String>) -> (SlideApp, Rc<RefCell<Vec<String>>>) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let seen = asked.clone();
        let services = Services {
            pick_save: Some(Box::new(move |name: &str| {
                seen.borrow_mut().push(name.to_string());
                answer.clone()
            })),
            ..Default::default()
        };
        (SlideApp::new(Session::with_new(), services), asked)
    }

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("deckcraft-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn has(bytes: &[u8], needle: &str) -> bool {
        bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
    }

    /// A `.pptx` (or `.potx`/`.ppsx`) written by DeckCraft itself, to open from a path.
    fn pptx_file(dir: &std::path::Path, name: &str, app: &SlideApp) -> String {
        let path = dir.join(name);
        let bytes = deckcraft_engine::cmd::file::save_bytes(&app.session.active().unwrap().doc, "pptx").unwrap();
        std::fs::write(&path, bytes).unwrap();
        path.to_string_lossy().to_string()
    }

    /// One frame of the whole window with `events`; returns what the frame asked of the platform.
    fn ime_frame(app: &mut SlideApp, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
        let raw = egui::RawInput {
            events,
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))),
            ..Default::default()
        };
        ctx.run_ui(raw, |ui| app.ui(ui))
    }

    #[test]
    fn ime_is_requested_only_while_slide_text_can_be_typed_and_commits_are_typed() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let _ = ctx.run_ui(egui::RawInput::default(), |_| {});
        let mut app = SlideApp::new(Session::with_new(), Services::default());
        app.fonts_ready = true;
        let ime = |o: &egui::FullOutput| o.platform_output.ime;
        assert!(ime(&ime_frame(&mut app, &ctx, vec![])).is_none(), "nothing selected: no IME");

        let title = app.session.doc().unwrap().current_slide().unwrap().shapes[0].id.0;
        app.session.execute("edit.select", &json!({"ids": [title]})).unwrap();
        let out = ime_frame(&mut app, &ctx, vec![]);
        let req = ime(&out).expect("one shape selected: IME requested");
        assert!(req.cursor_rect.height() >= 8.0 && req.rect.width() > 0.0, "{req:?}");

        let text = |app: &mut SlideApp| app.session.execute("text.get", &json!({"id": title})).unwrap()["text"].as_str().unwrap().to_string();
        let pre = |t: &str| egui::Event::Ime(egui::ImeEvent::Preedit { text: t.into(), active_range_chars: None });
        let commit = |t: &str| egui::Event::Ime(egui::ImeEvent::Commit(t.into()));

        // The composition is in the text box at once and replaced on every update.
        ime_frame(&mut app, &ctx, vec![pre("ㅎ")]);
        assert_eq!(text(&mut app), "ㅎ");
        ime_frame(&mut app, &ctx, vec![pre("하")]);
        assert_eq!(text(&mut app), "하");
        ime_frame(&mut app, &ctx, vec![pre("한")]);
        assert_eq!(text(&mut app), "한");
        // Hangul: the next syllable starts with a commit of the previous one and a new composition.
        ime_frame(&mut app, &ctx, vec![commit("한"), pre("ㄱ")]);
        assert_eq!(text(&mut app), "한ㄱ");
        ime_frame(&mut app, &ctx, vec![pre("글")]);
        assert_eq!(text(&mut app), "한글");
        let out = ime_frame(&mut app, &ctx, vec![commit("글"), egui::Event::Text(" ok".into())]);
        assert_eq!(text(&mut app), "한글 ok");
        assert!(app.ime_base.is_none());
        assert!(ime(&out).is_some(), "editing: IME stays requested");

        // Undo history holds only what was committed: the same as typing the syllables directly.
        let mut plain = Session::with_new();
        plain.execute("edit.select", &json!({"ids": [title]})).unwrap();
        for t in ["한", "글", " ok"] {
            plain.type_text(t).unwrap();
        }
        let labels = |s: &Session| s.active().unwrap().history.undo.iter().map(|e| e.label.clone()).collect::<Vec<_>>();
        assert_eq!(labels(&app.session), labels(&plain));

        // A composition that is cancelled (empty preedit) leaves the text and history as they were.
        let before = labels(&app.session);
        ime_frame(&mut app, &ctx, vec![pre("ㅋ")]);
        assert_eq!(text(&mut app), "한글 okㅋ");
        ime_frame(&mut app, &ctx, vec![pre("")]);
        assert_eq!(text(&mut app), "한글 ok");
        assert_eq!(labels(&app.session), before);
        assert!(app.session.active().unwrap().history.redo.is_empty());

        // Leaving text editing and the selection releases the IME.
        app.session.execute("edit.select", &json!({"ids": []})).unwrap();
        assert!(ime(&ime_frame(&mut app, &ctx, vec![])).is_none());
        // An empty commit (IME dismissed) types nothing.
        ime_frame(&mut app, &ctx, vec![egui::Event::Ime(egui::ImeEvent::Commit(String::new()))]);
        assert_eq!(text(&mut app), "한글 ok");
    }

    /// An app with a three-slide deck, ready for show frames.
    fn show_app(presenter: bool) -> (SlideApp, egui::Context) {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let _ = ctx.run_ui(egui::RawInput::default(), |_| {});
        let mut app = SlideApp::new(Session::with_new(), Services::default());
        app.fonts_ready = true;
        app.ui.presenter_view = presenter;
        app.run("slide.new", json!({})).unwrap();
        app.run("slide.new", json!({})).unwrap();
        assert_eq!(app.session.doc().unwrap().doc.slides.len(), 3);
        (app, ctx)
    }

    fn key(k: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    thread_local! {
        static PRESENTER_EVENTS: RefCell<Vec<egui::Event>> = const { RefCell::new(Vec::new()) };
        static PRESENTER_FRAMES: RefCell<usize> = const { RefCell::new(0) };
    }

    /// Presenter View as a real second window: its frame runs with its own input, as eframe does.
    fn install_presenter_renderer(ctx: &egui::Context) {
        ctx.set_embed_viewports(false);
        egui::Context::set_immediate_viewport_renderer(|ctx, vp| {
            let events = PRESENTER_EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut()));
            PRESENTER_FRAMES.with(|n| *n.borrow_mut() += 1);
            let raw = egui::RawInput {
                viewport_id: vp.ids.this,
                viewports: std::iter::once((vp.ids.this, egui::ViewportInfo::default())).collect(),
                events,
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0))),
                ..Default::default()
            };
            let mut cb = vp.viewport_ui_cb;
            let _ = ctx.run_ui(raw, |ui| cb(ui));
        });
    }

    #[test]
    fn esc_in_the_presenter_view_window_ends_the_show() {
        let (mut app, ctx) = show_app(true);
        install_presenter_renderer(&ctx);
        app.start_show(0, false);
        ime_frame(&mut app, &ctx, vec![]);
        assert!(PRESENTER_FRAMES.with(|n| *n.borrow()) >= 1, "Presenter View ran as its own viewport");
        // → in the presenter window advances exactly one slide (not also through the slide window).
        PRESENTER_EVENTS.with(|e| e.borrow_mut().push(key(egui::Key::ArrowRight, egui::Modifiers::NONE)));
        ime_frame(&mut app, &ctx, vec![]);
        assert_eq!(app.show.as_ref().unwrap().state.slide, 1);
        // Esc typed while the Presenter View window has focus: the slide window sees nothing.
        PRESENTER_EVENTS.with(|e| e.borrow_mut().push(key(egui::Key::Escape, egui::Modifiers::NONE)));
        ime_frame(&mut app, &ctx, vec![]);
        assert!(app.show.is_none(), "Esc in Presenter View ends the show");
    }

    #[test]
    fn esc_in_the_slide_window_ends_the_show() {
        let (mut app, ctx) = show_app(false);
        app.start_show(0, false);
        ime_frame(&mut app, &ctx, vec![]);
        assert!(app.show.is_some());
        ime_frame(&mut app, &ctx, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(app.show.is_none());
    }

    #[test]
    fn right_click_in_the_show_opens_the_menu_instead_of_going_back() {
        let (mut app, ctx) = show_app(false);
        app.start_show(1, false);
        ime_frame(&mut app, &ctx, vec![]);
        let at = egui::pos2(700.0, 400.0);
        let button =
            |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE };
        ime_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at), button(true)]);
        ime_frame(&mut app, &ctx, vec![button(false)]);
        let show = app.show.as_ref().unwrap();
        assert_eq!(show.state.slide, 1, "right click no longer goes to the previous slide");
        assert_eq!(show.menu_at, Some(at), "the show menu opened at the pointer");
        ime_frame(&mut app, &ctx, vec![]);
        assert!(app.show.as_ref().unwrap().menu_at.is_some(), "the menu stays open");
        // A left click away from the menu closes it and does not advance.
        let away = egui::pos2(100.0, 100.0);
        let left =
            |pressed| egui::Event::PointerButton { pos: away, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        ime_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(away), left(true)]);
        ime_frame(&mut app, &ctx, vec![left(false)]);
        ime_frame(&mut app, &ctx, vec![]);
        let show = app.show.as_ref().unwrap();
        assert_eq!(show.state.slide, 1, "the click that closed the menu did not advance");
        assert!(show.menu_at.is_none(), "click away closed the menu");
        // Reopen it for the Esc checks below.
        ime_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at), button(true)]);
        ime_frame(&mut app, &ctx, vec![button(false)]);
        assert!(app.show.as_ref().unwrap().menu_at.is_some());
        // Esc closes the menu first; the show goes on. A second Esc ends it.
        ime_frame(&mut app, &ctx, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        let show = app.show.as_ref().expect("Esc with the menu open does not end the show");
        assert!(show.menu_at.is_none());
        ime_frame(&mut app, &ctx, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(app.show.is_none());
    }

    #[test]
    fn show_pointer_keys_pick_pen_eraser_laser_and_arrow() {
        let (mut app, ctx) = show_app(false);
        app.start_show(0, false);
        ime_frame(&mut app, &ctx, vec![]);
        let ctrl = egui::Modifiers::COMMAND;
        let pointer = |app: &SlideApp| app.show.as_ref().unwrap().pointer;
        ime_frame(&mut app, &ctx, vec![key(egui::Key::P, ctrl)]);
        assert_eq!(pointer(&app), show::Pointer::Pen);
        ime_frame(&mut app, &ctx, vec![key(egui::Key::E, ctrl)]);
        assert_eq!(pointer(&app), show::Pointer::Eraser, "Ctrl+E picks the eraser");
        ime_frame(&mut app, &ctx, vec![key(egui::Key::L, ctrl)]);
        assert_eq!(pointer(&app), show::Pointer::Laser);
        ime_frame(&mut app, &ctx, vec![key(egui::Key::A, ctrl)]);
        assert_eq!(pointer(&app), show::Pointer::Arrow);
        ime_frame(&mut app, &ctx, vec![key(egui::Key::H, ctrl)]);
        assert_eq!(app.show.as_ref().unwrap().arrow, show::ArrowVis::Hidden);
        // Shift+F10 opens the menu too.
        ime_frame(&mut app, &ctx, vec![key(egui::Key::F10, egui::Modifiers::SHIFT)]);
        assert!(app.show.as_ref().unwrap().menu_at.is_some());
        assert_eq!(app.show.as_ref().unwrap().state.slide, 0);
    }

    /// One whole frame as the desktop app runs it (`logic` then `ui`), with `modifiers` held.
    fn app_frame(app: &mut SlideApp, ctx: &egui::Context, events: Vec<egui::Event>, modifiers: egui::Modifiers) {
        let raw = egui::RawInput {
            events: std::iter::once(egui::Event::ModifiersChanged(modifiers)).chain(events).collect(),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))),
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |ui| {
            app.logic(ui.ctx());
            app.ui(ui);
        });
    }

    fn editor_app() -> (SlideApp, egui::Context, u32) {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let _ = ctx.run_ui(egui::RawInput::default(), |_| {});
        let mut app = SlideApp::new(Session::with_new(), Services::default());
        app.fonts_ready = true;
        let title = app.session.doc().unwrap().current_slide().unwrap().shapes[0].id.0;
        (app, ctx, title)
    }

    fn last_undo(app: &SlideApp) -> String {
        app.session.active().unwrap().history.undo.last().map(|e| e.label.clone()).unwrap_or_default()
    }

    #[test]
    fn punctuation_shortcuts_reach_their_commands_from_real_key_events() {
        let (mut app, ctx, title) = editor_app();
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        app.session.execute("edit.select", &json!({"ids": [title]})).unwrap();
        app.session.type_text("Hello").unwrap();
        app.session.execute("text.selectAll", &json!({})).unwrap();
        let size = |app: &mut SlideApp| app.session.execute("format.state", &json!({})).unwrap()["size"].as_f64().unwrap_or(0.0);
        let before = size(&mut app);
        // Ctrl+Shift+> : no egui key for '>', so it arrives as Period with Shift.
        app_frame(&mut app, &ctx, vec![key(egui::Key::Period, cs)], cs);
        assert_eq!(last_undo(&app), "Increase Font Size");
        let grown = size(&mut app);
        assert!(grown > before, "Ctrl+Shift+> grows the selected text ({before} → {grown})");
        app_frame(&mut app, &ctx, vec![key(egui::Key::Comma, cs)], cs);
        assert_eq!(last_undo(&app), "Decrease Font Size");
        assert!(size(&mut app) < grown, "Ctrl+Shift+< shrinks it");
        app.session.execute("text.exit", &json!({})).unwrap();
        // Ctrl+Shift+] arrives as '}' (CloseCurlyBracket).
        app.run("shape.insert", json!({"preset": "rect", "rect": [10, 10, 50, 50]})).unwrap();
        app_frame(&mut app, &ctx, vec![key(egui::Key::OpenCurlyBracket, cs)], cs);
        assert_eq!(last_undo(&app), "Send Backward");
        app_frame(&mut app, &ctx, vec![key(egui::Key::CloseCurlyBracket, cs)], cs);
        assert_eq!(last_undo(&app), "Bring Forward");
    }

    #[test]
    fn ctrl_equals_zooms_the_slide_not_the_interface() {
        let (mut app, ctx, _) = editor_app();
        app_frame(&mut app, &ctx, vec![], egui::Modifiers::NONE);
        app.canvas_rect.get_or_insert(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 700.0)));
        let ui_zoom = ctx.zoom_factor();
        app_frame(&mut app, &ctx, vec![key(egui::Key::Equals, egui::Modifiers::COMMAND)], egui::Modifiers::COMMAND);
        assert!(app.ui.zoom.is_some(), "the slide zoomed");
        assert_eq!(ctx.zoom_factor(), ui_zoom, "the interface did not");
        assert!(!ctx.options(|o| o.zoom_with_keyboard));
    }

    #[test]
    fn ctrl_shift_c_and_v_copy_and_paste_formatting() {
        let (mut app, ctx, title) = editor_app();
        app.session.execute("edit.select", &json!({"ids": [title]})).unwrap();
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        // egui-winit delivers Ctrl+Shift+C / V as Copy / Paste.
        app_frame(&mut app, &ctx, vec![egui::Event::Copy], cs);
        assert!(app.session.painter.is_some(), "Ctrl+Shift+C picked up the formatting");
        app_frame(&mut app, &ctx, vec![egui::Event::Paste(String::new())], cs);
        assert_eq!(last_undo(&app), "Paste Formatting");
        // Plain Ctrl+C still copies.
        app_frame(&mut app, &ctx, vec![egui::Event::Copy], egui::Modifiers::COMMAND);
        assert!(!app.session.clipboard.plain.is_empty() || app.session.clipboard.text.is_some() || app.session.clipboard.shapes.len() == 1);
    }

    #[test]
    fn no_shortcut_fires_while_hangul_is_composing() {
        let (mut app, ctx, title) = editor_app();
        app.session.execute("edit.select", &json!({"ids": [title]})).unwrap();
        let pre = |t: &str| egui::Event::Ime(egui::ImeEvent::Preedit { text: t.into(), active_range_chars: None });
        let bold = |app: &mut SlideApp| app.session.execute("format.state", &json!({})).unwrap()["bold"].as_bool().unwrap_or(false);
        app_frame(&mut app, &ctx, vec![pre("한")], egui::Modifiers::NONE);
        assert!(app.ime_base.is_some());
        app_frame(&mut app, &ctx, vec![key(egui::Key::B, egui::Modifiers::COMMAND)], egui::Modifiers::COMMAND);
        assert!(!bold(&mut app), "Ctrl+B ignored during composition");
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        app_frame(&mut app, &ctx, vec![egui::Event::Copy], cs);
        assert!(app.session.painter.is_none(), "Ctrl+Shift+C ignored during composition");
        app_frame(&mut app, &ctx, vec![key(egui::Key::M, egui::Modifiers::COMMAND)], egui::Modifiers::COMMAND);
        assert_eq!(app.session.doc().unwrap().doc.slides.len(), 1, "Ctrl+M ignored during composition");
        app_frame(&mut app, &ctx, vec![egui::Event::Ime(egui::ImeEvent::Commit("한".into()))], egui::Modifiers::NONE);
        let text = app.session.execute("text.get", &json!({"id": title})).unwrap()["text"].as_str().unwrap().to_string();
        assert_eq!(text, "한");
        app_frame(&mut app, &ctx, vec![key(egui::Key::M, egui::Modifiers::COMMAND)], egui::Modifiers::COMMAND);
        assert_eq!(app.session.doc().unwrap().doc.slides.len(), 2, "after the commit Ctrl+M adds a slide");
    }

    #[test]
    fn right_click_on_an_object_selects_it_and_opens_the_menu() {
        let (mut app, ctx, _) = editor_app();
        let id = app.run("shape.insert", json!({"preset": "rect", "rect": [100, 100, 200, 150]})).unwrap()["id"].as_u64().unwrap();
        app.session.execute("edit.select", &json!({"ids": []})).unwrap();
        app_frame(&mut app, &ctx, vec![], egui::Modifiers::NONE);
        let avail = app.canvas_rect.expect("canvas laid out");
        let (r, scale) = canvas::layout(&app, avail);
        let at = egui::pos2(r.min.x + 200.0 * scale, r.min.y + 175.0 * scale);
        let button =
            |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE };
        app_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at)], egui::Modifiers::NONE);
        app_frame(&mut app, &ctx, vec![button(true)], egui::Modifiers::NONE);
        app_frame(&mut app, &ctx, vec![button(false)], egui::Modifiers::NONE);
        let sel: Vec<u64> = app.session.active().unwrap().selection.shapes.iter().map(|s| u64::from(s.0)).collect();
        assert_eq!(sel, vec![id], "right click selected the object under the pointer");
        assert!(egui::Popup::is_any_open(&ctx), "the context menu is open");
    }

    #[test]
    fn save_of_a_new_deck_suggests_pptx() {
        let (mut app, asked) = app_answering(None);
        app.save();
        let asked = asked.borrow();
        assert_eq!(asked.len(), 1);
        assert!(asked[0].ends_with(".pptx") && !asked[0].contains(".deckcraft"), "suggested {:?}", asked[0]);
    }

    #[test]
    fn save_as_command_suggests_pptx_even_for_a_deck_opened_from_deckcraft() {
        let d = dir("saveas-suggest");
        let (mut app, asked) = app_answering(None);
        let native = d.join("in.deckcraft");
        std::fs::write(&native, deckcraft_engine::cmd::file::save_bytes(&app.session.active().unwrap().doc, "deckcraft").unwrap()).unwrap();
        app.open_path(&native.to_string_lossy()).unwrap();
        app.run("app.saveAsDialog", json!({})).unwrap();
        let asked = asked.borrow();
        assert_eq!(asked.as_slice(), ["in.pptx"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn pick_file_request_for_save_as_suggests_pptx() {
        let (mut app, asked) = app_answering(None);
        // `file.save` on a deck without a path leaves a PickFile request for the UI.
        app.session.execute("file.save", &json!({})).unwrap();
        app.drain_requests();
        let asked = asked.borrow();
        assert_eq!(asked.len(), 1);
        assert!(asked[0].ends_with(".pptx"), "suggested {:?}", asked[0]);
    }

    #[test]
    fn typed_name_without_extension_is_saved_as_pptx() {
        let d = dir("typed-noext");
        let typed = d.join("my talk");
        let (mut app, _) = app_answering(Some(typed.to_string_lossy().to_string()));
        app.save();
        let want = d.join("my talk.pptx");
        let bytes = std::fs::read(&want).unwrap();
        assert!(has(&bytes, "[Content_Types].xml") && !has(&bytes, "presentation.json"));
        assert!(!typed.exists());
        assert_eq!(app.ui.recent.first().map(String::as_str), want.to_str(), "recent files lists the completed name");
        assert_eq!(app.status.as_ref().map(|s| s.0.clone()), Some(format!("Saved {}", want.display())));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn typed_deckcraft_extension_is_still_native() {
        let d = dir("typed-native");
        let typed = d.join("talk.deckcraft");
        let (mut app, _) = app_answering(Some(typed.to_string_lossy().to_string()));
        app.save();
        let bytes = std::fs::read(&typed).unwrap();
        assert!(has(&bytes, "presentation.json") && !has(&bytes, "[Content_Types].xml"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn deck_opened_from_pptx_saves_back_to_pptx_without_a_dialog() {
        let d = dir("opened-pptx");
        let (mut app, asked) = app_answering(None);
        for name in ["in.pptx", "in.potx", "in.ppsx"] {
            let path = pptx_file(&d, name, &app);
            app.open_path(&path).unwrap();
            assert_eq!(app.session.active().unwrap().path.as_deref(), Some(path.as_str()));
            app.run("shape.insert", json!({"preset": "rect", "rect": [10, 10, 50, 50], "text": "EDITED"})).unwrap();
            app.save(); // Ctrl+S
            let bytes = std::fs::read(&path).unwrap();
            assert!(has(&bytes, "[Content_Types].xml") && !has(&bytes, "presentation.json"), "{name} is still a PowerPoint package");
        }
        assert!(asked.borrow().is_empty(), "Ctrl+S on a deck with a path does not ask for one");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dropped_presentation_keeps_its_path_so_save_writes_pptx() {
        let d = dir("dropped-pptx");
        let (mut app, asked) = app_answering(None);
        let path = pptx_file(&d, "dropped.pptx", &app);
        let before = app.session.documents().len();
        // The bytes are never read: presentations open from their path.
        app.open_dropped(std::path::Path::new(&path), || Err("must not be read".into()));
        assert_eq!(app.session.documents().len(), before + 1);
        assert_eq!(app.session.active().unwrap().path.as_deref(), Some(path.as_str()));
        app.run("shape.insert", json!({"preset": "rect", "rect": [10, 10, 50, 50], "text": "EDITED"})).unwrap();
        app.save();
        let bytes = std::fs::read(&path).unwrap();
        assert!(has(&bytes, "[Content_Types].xml") && !has(&bytes, "presentation.json"));
        assert!(asked.borrow().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
