mod backend;

use backend::{Form, Format, Installed, Mode};
use eframe::egui::{self, Color32, RichText};
use std::{ffi::OsString, path::PathBuf, process::Command, sync::mpsc::{self, Receiver, Sender}, thread};

const BG: Color32 = Color32::from_rgb(15, 19, 27);
const PANEL: Color32 = Color32::from_rgb(25, 31, 43);
const BORDER: Color32 = Color32::from_rgb(47, 57, 74);
const TEXT: Color32 = Color32::from_rgb(235, 240, 249);
const MUTED: Color32 = Color32::from_rgb(155, 170, 192);
const BLUE: Color32 = Color32::from_rgb(53, 108, 240);
const GREEN: Color32 = Color32::from_rgb(101, 208, 155);
const RED: Color32 = Color32::from_rgb(245, 128, 118);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page { Install, Library, Activity }
enum Event {
    Version(Result<String, String>),
    Registry(Result<String, String>),
    Inspect(String, Result<String, String>),
    History(String, Result<String, String>),
    Pick(Result<Option<PathBuf>, String>),
    Terminal(Result<(), String>),
    Launch(Result<(), String>),
}

struct App {
    page: Page,
    form: Form,
    apps: Vec<Installed>,
    filter: String,
    selected: Option<String>,
    revision: String,
    rpm: String,
    preview: Option<(String, String)>,
    history: Option<(String, String)>,
    busy_inspect: bool,
    busy_list: bool,
    busy_picker: bool,
    busy_terminal: bool,
    version: String,
    available: bool,
    message: String,
    error: bool,
    activity: Vec<String>,
    tx: Sender<Event>,
    rx: Receiver<Event>,
}

fn color_text(text: impl Into<String>, color: Color32) -> RichText { RichText::new(text).color(color) }
fn card(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::default().fill(PANEL).stroke(egui::Stroke::new(1.0_f32, BORDER))
        .inner_margin(egui::Margin::same(16)).show(ui, body);
    ui.add_space(12.0);
}
fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(color_text(label, MUTED));
    ui.add_sized([ui.available_width(), 32.0], egui::TextEdit::singleline(value).hint_text(hint));
    ui.add_space(7.0);
}
fn shorten(s: String) -> String {
    const LIMIT: usize = 32_000;
    if s.len() <= LIMIT { return s; }
    let mut end = LIMIT;
    while !s.is_char_boundary(end) { end -= 1; }
    format!("{}\n[Output truncated]", &s[..end])
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = PANEL;
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(38, 47, 63);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 62, 84);
        style.visuals.widgets.active.bg_fill = BLUE;
        style.visuals.selection.bg_fill = BLUE;
        style.spacing.item_spacing = egui::vec2(9.0, 9.0);
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
        ctx.set_style(style);
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            page: Page::Install, form: Form::default(), apps: Vec::new(), filter: String::new(),
            selected: None, revision: String::new(), rpm: String::new(), preview: None, history: None,
            busy_inspect: false, busy_list: false, busy_picker: false, busy_terminal: false,
            version: "Checking CLI".into(), available: false, message: "Checking installed tarinstall…".into(),
            error: false, activity: Vec::new(), tx, rx,
        };
        app.version_check(ctx);
        app.refresh(ctx);
        app
    }

    fn spawn(&self, ctx: &egui::Context, task: impl FnOnce() -> Event + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || { let _ = tx.send(task()); ctx.request_repaint(); });
    }
    fn report(&mut self, message: impl Into<String>, error: bool) {
        let message = message.into();
        self.message = message.clone();
        self.error = error;
        self.activity.insert(0, shorten(message));
        self.activity.truncate(30);
    }
    fn version_check(&self, ctx: &egui::Context) {
        self.spawn(ctx, || Event::Version(backend::read(&[OsString::from("--version")])));
    }
    fn refresh(&mut self, ctx: &egui::Context) {
        if self.busy_list { return; }
        self.busy_list = true;
        self.spawn(ctx, || Event::Registry(backend::read(&[OsString::from("list")])));
    }
    fn pick(&mut self, ctx: &egui::Context) {
        if self.busy_picker { return; }
        self.busy_picker = true;
        self.spawn(ctx, || {
            let result = Command::new(backend::KDIALOG).arg("--getopenfilename")
                .arg(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
                .output()
                .map_err(|e| format!("File picker unavailable: {e}. Paste the full file path instead."))
                .and_then(|o| {
                    if o.status.success() {
                        let path = String::from_utf8(o.stdout).map_err(|_| "Unsupported non-UTF-8 path.".to_owned())?;
                        Ok(Some(PathBuf::from(path.trim_end_matches(|c| c == '\r' || c == '\n'))))
                    } else if o.status.code() == Some(1) { Ok(None) }
                    else { Err(format!("File picker exited with {}", o.status)) }
                });
            Event::Pick(result)
        });
    }
    fn select_path(&mut self, path: PathBuf) {
        match path.into_os_string().into_string() {
            Ok(path) => { self.form.path = path; self.preview = None; self.page = Page::Install; }
            Err(_) => self.report("This GUI requires UTF-8 file paths.", true),
        }
    }
    fn inspect(&mut self, ctx: &egui::Context) {
        match self.form.archive() {
            Ok((path, _)) => {
                self.busy_inspect = true;
                let key = self.form.path.clone();
                self.spawn(ctx, move || Event::Inspect(key, backend::read(&["inspect".into(), path.into_os_string()])));
            }
            Err(e) => self.report(e, true),
        }
    }
    fn get_history(&mut self, ctx: &egui::Context, id: String) {
        self.history = None;
        self.spawn(ctx, move || {
            let result = backend::read(&["history".into(), id.clone().into()]);
            Event::History(id, result)
        });
    }
    fn terminal(&mut self, ctx: &egui::Context, args: Vec<OsString>) {
        if self.busy_terminal { return; }
        self.busy_terminal = true;
        self.report("Opening Konsole. Review the CLI preview, approve or cancel, then close the terminal to refresh.", false);
        self.spawn(ctx, move || Event::Terminal(backend::terminal(&args)));
    }
    fn launch(&mut self, ctx: &egui::Context, id: String) {
        if !backend::valid_id(&id) { self.report("Invalid application ID.", true); return; }
        self.spawn(ctx, move || Event::Launch(Command::new(PathBuf::from("/usr/local/bin").join(id))
            .spawn().map(|mut child| { thread::spawn(move || { let _ = child.wait(); }); })
            .map_err(|e| format!("Could not launch app: {e}"))));
    }
    fn drain(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Version(Ok(v)) => { self.version = format!("CLI v{}", v.trim()); self.available = true; self.message = "Ready".into(); self.error = false; }
                Event::Version(Err(e)) => { self.version = "CLI not available".into(); self.available = false; self.report(e, true); }
                Event::Registry(result) => {
                    self.busy_list = false;
                    match result {
                        Ok(output) => {
                            self.apps = backend::parse_registry(&output);
                            if self.selected.as_ref().is_some_and(|id| !self.apps.iter().any(|a| &a.id == id)) {
                                self.selected = None; self.history = None;
                            }
                        }
                        Err(e) => self.report(e, true),
                    }
                }
                Event::Inspect(key, result) => {
                    self.busy_inspect = false;
                    match result {
                        Ok(output) => {
                            if key == self.form.path { self.preview = Some((key, shorten(output))); self.report("Archive inspection finished.", false); }
                        }
                        Err(e) => self.report(e, true),
                    }
                }
                Event::History(id, result) => match result {
                    Ok(output) => { if self.selected.as_deref() == Some(id.as_str()) { self.history = Some((id, shorten(output))); } }
                    Err(e) => self.report(e, true),
                },
                Event::Pick(result) => {
                    self.busy_picker = false;
                    match result { Ok(Some(p)) => self.select_path(p), Ok(None) => {}, Err(e) => self.report(e, true) }
                }
                Event::Terminal(result) => {
                    self.busy_terminal = false;
                    match result {
                        Ok(()) => self.report("Terminal closed. Registry refreshed; verify the operation in Installed apps.", false),
                        Err(e) => self.report(e, true),
                    }
                    self.refresh(ctx);
                    if let Some(id) = self.selected.clone() { self.get_history(ctx, id); }
                }
                Event::Launch(result) => match result { Ok(()) => self.report("Application launch requested.", false), Err(e) => self.report(e, true) },
            }
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("navigation").resizable(false).exact_width(220.0)
            .frame(egui::Frame::default().fill(PANEL).inner_margin(egui::Margin::same(17)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(">_").monospace().color(BLUE).size(24.0).strong());
                    ui.label(RichText::new("tarinstall").size(24.0).strong());
                });
                ui.label(color_text("Package manager", MUTED).small());
                ui.add_space(23.0);
                for (page, title) in [(Page::Install, "Install package"), (Page::Library, "Installed apps"), (Page::Activity, "Activity")] {
                    if ui.selectable_label(self.page == page, title).clicked() {
                        self.page = page;
                        if page == Page::Library { self.refresh(ctx); }
                    }
                }
                ui.add_space(16.0);
                ui.separator();
                ui.label(color_text(format!("{} portable apps", self.apps.len()), MUTED));
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(color_text("GUI 0.1.0 • Fedora KDE", MUTED).small());
                    ui.label(color_text(&self.version, if self.available { GREEN } else { RED }));
                    if ui.small_button("Reconnect CLI").clicked() { self.version_check(ctx); self.refresh(ctx); }
                });
            });
    }

    fn install_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading(RichText::new("Install a package").size(29.0));
        ui.label(color_text("Choose a trusted Linux application file, inspect it, then install.", MUTED));
        ui.add_space(9.0);
        card(ui, |ui| {
            ui.label(RichText::new("Package file").strong());
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 110.0).max(100.0);
                let r = ui.add_sized([w, 36.0], egui::TextEdit::singleline(&mut self.form.path).hint_text("Drop a file here or enter its full path"));
                if r.changed() { self.preview = None; }
                if ui.add_enabled(!self.busy_picker, egui::Button::new("Browse…")).clicked() { self.pick(ctx); }
            });
            match backend::format(&self.form.path) {
                Some(kind) => { ui.label(color_text(kind.label(), GREEN)); }
                None => { ui.label(color_text("TAR • ZIP • AppImage • RPM", MUTED)); }
            }
            ui.horizontal(|ui| {
                ui.label("Action");
                ui.selectable_value(&mut self.form.mode, Mode::Install, "Install");
                ui.selectable_value(&mut self.form.mode, Mode::Update, "Update");
                ui.selectable_value(&mut self.form.mode, Mode::Reinstall, "Reinstall");
            });
            let rpm = backend::format(&self.form.path) == Some(Format::Rpm);
            if !rpm || self.form.mode != Mode::Install {
                field(ui, if rpm { "RPM package name" } else { "Application ID" },
                    &mut self.form.id, if self.form.mode == Mode::Install { "Optional, e.g. helium" } else { "Required, e.g. helium" });
            }
            if !rpm {
                egui::CollapsingHeader::new("Application details").default_open(false).show(ui, |ui| {
                    field(ui, "Display name", &mut self.form.name, "Optional");
                    field(ui, "Executable path inside archive", &mut self.form.executable, "Automatic detection");
                    field(ui, "Icon path inside archive", &mut self.form.icon, "Automatic detection or none");
                });

            } else {
                ui.label(color_text("DNF handles RPM dependencies and package scripts. Install only trusted RPMs.", MUTED));
            }
            if self.form.mode != Mode::Install {
                ui.checkbox(&mut self.form.override_preferences, "Change existing shortcut preferences");
            }
            let allow_preferences = self.form.mode == Mode::Install || self.form.override_preferences;
            ui.add_enabled_ui(allow_preferences, |ui| {
                if !rpm { ui.checkbox(&mut self.form.menu, "Show in KDE application menu"); }
                ui.checkbox(&mut self.form.shortcut, "Create desktop shortcut");
            });
            ui.separator();
            ui.horizontal(|ui| {
                let can_read = self.available && !self.busy_inspect && !self.form.path.trim().is_empty();
                if ui.add_enabled(can_read, egui::Button::new(if self.busy_inspect { "Inspecting…" } else { "Inspect file" })).clicked() { self.inspect(ctx); }
                let can_install = self.available && !self.busy_terminal && !self.form.path.trim().is_empty();
                let title = if self.busy_terminal { "Terminal open" } else { "Continue in Konsole" };
                if ui.add_enabled(can_install, egui::Button::new(title).fill(BLUE)).clicked() {
                    match self.form.arguments() { Ok(args) => self.terminal(ctx, args), Err(e) => self.report(e, true) }
                }
            });
            ui.label(color_text("System changes always require terminal confirmation.", MUTED).small());
        });
        card(ui, |ui| {
            ui.label(RichText::new("Inspection results").size(17.0).strong());
            if let Some((key, result)) = &self.preview {
                if key == &self.form.path {
                    egui::ScrollArea::vertical().id_salt("inspect_output").max_height(260.0)
                        .show(ui, |ui| { ui.label(RichText::new(result).monospace().size(13.0)); });
                }
            } else { ui.label(color_text("Inspect a file to view detected executable paths, icons or RPM metadata.", MUTED)); }
        });
    }

    fn library_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Installed apps").size(29.0));
            if ui.add_enabled(!self.busy_list, egui::Button::new("Refresh")).clicked() { self.refresh(ctx); }
        });
        ui.label(color_text("Portable releases tracked by tarinstall. RPM packages remain under DNF.", MUTED));
        ui.add_sized([ui.available_width(), 34.0], egui::TextEdit::singleline(&mut self.filter).hint_text("Search application name or ID"));
        ui.add_space(8.0);
        let filtered: Vec<_> = self.apps.iter().filter(|app| {
            let q = self.filter.to_lowercase();
            app.name.to_lowercase().contains(&q) || app.id.contains(&q)
        }).cloned().collect();
        if filtered.is_empty() {
            card(ui, |ui| { ui.label(color_text(if self.busy_list { "Loading…" } else { "No matching portable applications." }, MUTED)); });
        }
        for app in filtered {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&app.name).size(18.0).strong());
                        ui.label(color_text(format!("{}  •  {}", app.id, app.revision), MUTED).small());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("View details").clicked() {
                            self.selected = Some(app.id.clone()); self.revision.clear(); self.get_history(ctx, app.id.clone());
                        }
                        if ui.button("Launch").clicked() { self.launch(ctx, app.id.clone()); }
                    });
                });
            });
        }
        if let Some(id) = self.selected.clone() {
            card(ui, |ui| {
                ui.heading(format!("Manage {id}"));
                ui.horizontal_wrapped(|ui| {
                    for (mode, label) in [(Mode::Update, "Update"), (Mode::Reinstall, "Reinstall")] {
                        if ui.button(label).clicked() {
                            self.form = Form { mode, id: id.clone(), ..Form::default() };
                            self.preview = None; self.page = Page::Install;
                        }
                    }
                    if ui.add_enabled(!self.busy_terminal, egui::Button::new("Create shortcut")).clicked() {
                        self.terminal(ctx, vec!["shortcut".into(), id.clone().into()]);
                    }
                    if ui.add_enabled(!self.busy_terminal, egui::Button::new("Remove shortcut")).clicked() {
                        self.terminal(ctx, vec!["shortcut".into(), id.clone().into(), "--remove".into()]);
                    }
                    if ui.add_enabled(!self.busy_terminal, egui::Button::new(color_text("Uninstall", RED))).clicked() {
                        self.terminal(ctx, vec!["uninstall".into(), id.clone().into()]);
                    }
                });
                ui.separator();
                ui.label(RichText::new("Revision history").strong());
                if let Some((key, history)) = &self.history {
                    if key == &id { ui.label(RichText::new(history).monospace().size(13.0)); }
                } else { ui.label(color_text("Loading revision history…", MUTED)); }
                field(ui, "Rollback revision", &mut self.revision, "Leave empty for the previous revision");
                if ui.add_enabled(!self.busy_terminal, egui::Button::new("Rollback in Konsole")).clicked() {
                    let mut args: Vec<OsString> = vec!["rollback".into(), id.into()];
                    if !self.revision.trim().is_empty() {
                        let r = self.revision.trim();
                        if r.starts_with('-') || r.chars().any(char::is_whitespace) { self.report("Enter a valid revision ID.", true); return; }
                        args.push(r.into());
                    }
                    self.terminal(ctx, args);
                }
            });
        }
        card(ui, |ui| {
            ui.label(RichText::new("Native RPM removal").strong());
            field(ui, "RPM package name", &mut self.rpm, "Exact DNF package name");
            if ui.add_enabled(!self.busy_terminal && backend::valid_rpm(self.rpm.trim()), egui::Button::new("Remove RPM in Konsole")).clicked() {
                self.terminal(ctx, vec!["rpm-remove".into(), self.rpm.trim().into()]);
            }
        });
    }

    fn activity_view(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Activity").size(29.0));
        ui.label(color_text("Session messages. Full installation output and confirmation appear in Konsole.", MUTED));
        if ui.button("Clear messages").clicked() { self.activity.clear(); }
        for entry in &self.activity {
            card(ui, |ui| { ui.label(entry); });
        }
        if self.activity.is_empty() { ui.label(color_text("No activity yet.", MUTED)); }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain(ctx);
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone())) {
            self.select_path(path);
        }
        self.sidebar(ctx);
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::default().fill(PANEL).inner_margin(egui::Margin::same(10))).show(ctx, |ui| {
            ui.label(color_text(&self.message, if self.error { RED } else { MUTED }).small());
        });
        egui::CentralPanel::default().frame(egui::Frame::default().fill(BG).inner_margin(egui::Margin::same(24))).show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt("content").show(ui, |ui| {
                match self.page {
                    Page::Install => self.install_view(ui, ctx),
                    Page::Library => self.library_view(ui, ctx),
                    Page::Activity => self.activity_view(ui),
                }
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("tarinstall — Package Manager")
            .with_inner_size([1160.0, 780.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("tarinstall", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
