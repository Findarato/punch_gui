//! Main window using libadwaita.

use crate::about;
use crate::config::base_dir;
use crate::punch::{new_cancel_flag, run_punch_in, PunchCallbacks, ReqwestPunch};
use crate::settings_dialog::SettingsDialog;
use crate::ui_status::{CheckState, Phase};
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::mpsc;

const MAX_LOG_LINES: usize = 200;

enum UiMsg {
    Log(String),
    Phase { phase: Phase, detail: String },
    VpnUrl(CheckState, String),
    VpnIface(CheckState, String),
    Sso(CheckState, String),
    Done,
    Error(String),
    Cancelled,
}

pub struct PunchTrackerWindow {
    pub window: adw::ApplicationWindow,
    self_weak: RefCell<std::rc::Weak<Self>>,
    punched_in: RefCell<bool>,
    session_start: RefCell<Option<glib::DateTime>>,
    cancel_flag: RefCell<Option<Arc<AtomicBool>>>,
    ui_rx: RefCell<Option<mpsc::Receiver<UiMsg>>>,
    punch_button: RefCell<Option<gtk4::Button>>,
    cancel_button: RefCell<Option<gtk4::Button>>,
    log_buffer: RefCell<Option<gtk4::TextBuffer>>,
    log_view: RefCell<Option<gtk4::TextView>>,
    phase_label: RefCell<Option<gtk4::Label>>,
    detail_label: RefCell<Option<gtk4::Label>>,
    status_dot: RefCell<Option<gtk4::Image>>,
    session_label: RefCell<Option<gtk4::Label>>,
    clock_label: RefCell<Option<gtk4::Label>>,
    vpn_url_label: RefCell<Option<gtk4::Label>>,
    vpn_iface_label: RefCell<Option<gtk4::Label>>,
    sso_label: RefCell<Option<gtk4::Label>>,
    last_clock_sec: RefCell<Option<i32>>,
    settings_dir: PathBuf,
}

impl PunchTrackerWindow {
    pub fn new(app: &adw::Application, auto_login: bool) -> Rc<Self> {
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Punch Tracker")
            .default_width(680)
            .default_height(560)
            .build();

        let header = adw::HeaderBar::new();
        header.set_show_end_title_buttons(true);

        let punch_button = gtk4::Button::with_label("Punch In");
        punch_button.add_css_class("suggested-action");
        punch_button.add_css_class("pill");
        punch_button.set_tooltip_text(Some("Start punch-in workflow"));

        let cancel_button = gtk4::Button::with_label("Cancel");
        cancel_button.add_css_class("destructive-action");
        cancel_button.set_visible(false);
        cancel_button.set_tooltip_text(Some("Cancel running punch-in"));

        // Primary menu (HIG: keep header uncluttered)
        let menu = gio::Menu::new();
        menu.append(Some("Preferences"), Some("win.preferences"));
        menu.append(Some("About Punch Tracker"), Some("win.about"));

        let menu_button = gtk4::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(&menu)
            .tooltip_text("Main Menu")
            .build();
        header.pack_end(&menu_button);

        // Status group
        let status_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .margin_start(18)
            .margin_end(18)
            .margin_top(18)
            .margin_bottom(12)
            .build();

        let status_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(10)
            .valign(gtk4::Align::Center)
            .build();
        let status_dot = gtk4::Image::from_icon_name("media-record-symbolic");
        status_dot.add_css_class("dim-label");
        let phase_label = gtk4::Label::builder()
            .label("Clocked out")
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();
        phase_label.add_css_class("title-2");
        status_row.append(&status_dot);
        status_row.append(&phase_label);
        status_box.append(&status_row);

        let detail_label = gtk4::Label::builder()
            .label("Ready to punch in.")
            .halign(gtk4::Align::Start)
            .wrap(true)
            .xalign(0.0)
            .build();
        detail_label.add_css_class("dim-label");
        status_box.append(&detail_label);

        let session_label = gtk4::Label::builder()
            .label("No active session")
            .halign(gtk4::Align::Start)
            .xalign(0.0)
            .build();
        session_label.add_css_class("caption");
        status_box.append(&session_label);

        // Status details
        let details_frame = gtk4::Frame::new(Some("Status"));
        details_frame.set_margin_start(18);
        details_frame.set_margin_end(18);
        details_frame.set_margin_bottom(12);
        let details_grid = gtk4::Grid::builder()
            .row_spacing(6)
            .column_spacing(12)
            .margin_start(12)
            .margin_end(12)
            .margin_top(12)
            .margin_bottom(12)
            .build();

        let vpn_url_label = add_status_row(&details_grid, 0, "VPN URL");
        let vpn_iface_label = add_status_row(&details_grid, 1, "VPN interface");
        let sso_label = add_status_row(&details_grid, 2, "SSO portal");
        details_frame.set_child(Some(&details_grid));

        // Small log
        let log_frame = gtk4::Frame::new(Some("Activity Log"));
        log_frame.set_margin_start(18);
        log_frame.set_margin_end(18);
        log_frame.set_margin_bottom(18);
        log_frame.set_vexpand(false);

        let scrolled = gtk4::ScrolledWindow::builder()
            .min_content_height(140)
            .max_content_height(180)
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .build();
        let log_view = gtk4::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .wrap_mode(gtk4::WrapMode::WordChar)
            .left_margin(8)
            .right_margin(8)
            .top_margin(8)
            .bottom_margin(8)
            .build();
        let log_buffer = log_view.buffer();
        scrolled.set_child(Some(&log_view));
        log_frame.set_child(Some(&scrolled));

        let actions_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .halign(gtk4::Align::Center)
            .margin_start(18)
            .margin_end(18)
            .margin_bottom(18)
            .build();
        actions_row.append(&punch_button);
        actions_row.append(&cancel_button);

        let content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .build();
        content.append(&status_box);
        content.append(&actions_row);
        content.append(&details_frame);
        content.append(&log_frame);

        let clamp = adw::Clamp::builder()
            .maximum_size(860)
            .child(&content)
            .build();

        let bottom_bar = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .margin_start(18)
            .margin_end(18)
            .margin_top(6)
            .margin_bottom(12)
            .build();
        let clock_label = gtk4::Label::builder()
            .label("")
            .halign(gtk4::Align::End)
            .hexpand(true)
            .build();
        clock_label.add_css_class("dim-label");
        clock_label.add_css_class("caption");
        let bottom_hint = gtk4::Label::builder()
            .label("Local time")
            .halign(gtk4::Align::Start)
            .build();
        bottom_hint.add_css_class("dim-label");
        bottom_hint.add_css_class("caption");
        bottom_bar.append(&bottom_hint);
        bottom_bar.append(&clock_label);

        let main_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .build();
        main_box.append(&header);
        main_box.append(&clamp);
        main_box.append(&bottom_bar);
        window.set_content(Some(&main_box));

        let settings_dir = base_dir();
        let this = Rc::new(Self {
            window,
            self_weak: RefCell::new(std::rc::Weak::new()),
            punched_in: RefCell::new(false),
            session_start: RefCell::new(None),
            cancel_flag: RefCell::new(None),
            ui_rx: RefCell::new(None),
            punch_button: RefCell::new(Some(punch_button.clone())),
            cancel_button: RefCell::new(Some(cancel_button.clone())),
            log_buffer: RefCell::new(Some(log_buffer)),
            log_view: RefCell::new(Some(log_view)),
            phase_label: RefCell::new(Some(phase_label)),
            detail_label: RefCell::new(Some(detail_label)),
            status_dot: RefCell::new(Some(status_dot)),
            session_label: RefCell::new(Some(session_label)),
            clock_label: RefCell::new(Some(clock_label)),
            vpn_url_label: RefCell::new(Some(vpn_url_label)),
            vpn_iface_label: RefCell::new(Some(vpn_iface_label)),
            sso_label: RefCell::new(Some(sso_label)),
            last_clock_sec: RefCell::new(None),
            settings_dir,
        });
        *this.self_weak.borrow_mut() = Rc::downgrade(&this);

        this.install_actions();
        this.connect_signals(&punch_button, &cancel_button);
        this.start_tickers();

        if auto_login {
            this.on_punch_clicked();
        }
        this
    }

    pub fn present(&self) {
        self.window.present();
    }

    fn install_actions(&self) {
        let prefs = gio::SimpleAction::new("preferences", None);
        let weak = Rc::downgrade(&Rc::new(())); // placeholder not used
        let window = self.window.clone();
        let settings_dir = self.settings_dir.clone();
        prefs.connect_activate(move |_, _| {
            let dialog = SettingsDialog::new(settings_dir.clone());
            dialog.present_with_parent(&window);
            let _ = &weak;
        });
        self.window.add_action(&prefs);

        let about_action = gio::SimpleAction::new("about", None);
        let window = self.window.clone();
        about_action.connect_activate(move |_, _| {
            about::show_about(&window);
        });
        self.window.add_action(&about_action);
    }

    fn connect_signals(&self, punch_button: &gtk4::Button, cancel_button: &gtk4::Button) {
        let this = self.clone_rc();
        punch_button.connect_clicked(move |_| this.on_punch_clicked());
        let this = self.clone_rc();
        cancel_button.connect_clicked(move |_| this.on_cancel_clicked());
    }

    fn clone_rc(&self) -> Rc<Self> {
        self.self_weak
            .borrow()
            .upgrade()
            .expect("PunchTrackerWindow should be alive")
    }

    fn start_tickers(&self) {
        let this = self.clone_rc();
        self.window.add_tick_callback(move |_, _| {
            this.update_clock();
            this.process_ui_msgs();
            glib::ControlFlow::Continue
        });
    }

    fn update_clock(&self) {
        let Ok(now) = glib::DateTime::now_local() else { return; };
        let sec = now.second();
        if *self.last_clock_sec.borrow() == Some(sec) {
            return;
        }
        *self.last_clock_sec.borrow_mut() = Some(sec);
        if let Some(label) = self.clock_label.borrow().as_ref() {
            let text = now
                .format("%H:%M:%S %Z")
                .ok()
                .map(|s| s.to_string())
                .or_else(|| now.format("%H:%M:%S").ok().map(|s| s.to_string()))
                .unwrap_or_default();
            label.set_text(&text);
        }
    }

    fn process_ui_msgs(&self) {
        let mut pending = Vec::new();
        if let Some(rx) = self.ui_rx.borrow().as_ref() {
            while let Ok(msg) = rx.try_recv() {
                pending.push(msg);
            }
        }
        for msg in pending {
            match msg {
                UiMsg::Log(msg) => self.append_log(&msg),
                UiMsg::Phase { phase, detail } => self.set_phase(phase, &detail),
                UiMsg::VpnUrl(state, detail) => set_check_label(&self.vpn_url_label, state, &detail),
                UiMsg::VpnIface(state, detail) => set_check_label(&self.vpn_iface_label, state, &detail),
                UiMsg::Sso(state, detail) => set_check_label(&self.sso_label, state, &detail),
                UiMsg::Done => self.on_punch_success(),
                UiMsg::Error(msg) => self.on_punch_error(&msg),
                UiMsg::Cancelled => self.on_punch_cancelled(),
            }
        }
    }

    fn append_log(&self, text: &str) {
        let Some(buffer) = self.log_buffer.borrow().as_ref().cloned() else { return; };
        let line = normalize_log_line(text);
        let mut end = buffer.end_iter();
        buffer.insert(&mut end, &line);
        trim_log_buffer(&buffer, MAX_LOG_LINES);
        if let Some(view) = self.log_view.borrow().as_ref() {
            let mut end = buffer.end_iter();
            view.scroll_to_iter(&mut end, 0.0, false, 0.0, 0.0);
        }
    }

    fn set_phase(&self, phase: Phase, detail: &str) {
        if let Some(label) = self.phase_label.borrow().as_ref() {
            label.set_text(phase.label());
        }
        if let Some(label) = self.detail_label.borrow().as_ref() {
            label.set_text(detail);
        }
        if let Some(dot) = self.status_dot.borrow().as_ref() {
            dot.remove_css_class("success");
            dot.remove_css_class("error");
            dot.remove_css_class("warning");
            dot.remove_css_class("dim-label");
            match phase {
                Phase::PunchedIn => dot.add_css_class("success"),
                Phase::Error => dot.add_css_class("error"),
                Phase::Connecting | Phase::VpnCheck | Phase::Sso | Phase::Login | Phase::Punching => dot.add_css_class("warning"),
                Phase::Idle | Phase::Cancelled => dot.add_css_class("dim-label"),
            }
        }
    }

    fn set_connecting_state(&self) {
        if let Some(btn) = self.punch_button.borrow().as_ref() { btn.set_sensitive(false); btn.set_label("Connecting…"); }
        if let Some(btn) = self.cancel_button.borrow().as_ref() { btn.set_visible(true); btn.set_sensitive(true); }
        self.set_phase(Phase::Connecting, "Starting punch-in workflow…");
    }

    fn on_punch_success(&self) {
        if let Ok(now) = glib::DateTime::now_local() {
            *self.punched_in.borrow_mut() = true;
            *self.session_start.borrow_mut() = Some(now);
        }
        if let Some(btn) = self.punch_button.borrow().as_ref() {
            btn.set_sensitive(true);
            btn.remove_css_class("suggested-action");
            btn.add_css_class("destructive-action");
            btn.set_label("Punch Out");
        }
        if let Some(btn) = self.cancel_button.borrow().as_ref() { btn.set_visible(false); }
        self.set_phase(Phase::PunchedIn, "Punch-in completed successfully.");
        if let Some(label) = self.session_label.borrow().as_ref() { label.set_text("Session in progress"); }
    }

    fn on_punch_error(&self, message: &str) {
        if let Some(btn) = self.punch_button.borrow().as_ref() { btn.set_sensitive(true); btn.set_label("Punch In"); }
        if let Some(btn) = self.cancel_button.borrow().as_ref() { btn.set_visible(false); }
        self.set_phase(Phase::Error, &friendly_error(message));
        self.append_log(message);
    }

    fn on_punch_cancelled(&self) {
        if let Some(btn) = self.punch_button.borrow().as_ref() { btn.set_sensitive(true); btn.set_label("Punch In"); }
        if let Some(btn) = self.cancel_button.borrow().as_ref() { btn.set_visible(false); }
        self.set_phase(Phase::Cancelled, "Punch-in cancelled.");
        self.append_log("🚫  Login cancelled");
    }

    fn on_cancel_clicked(&self) {
        if let Some(btn) = self.cancel_button.borrow().as_ref() { btn.set_sensitive(false); }
        self.append_log("⏹️   Cancelling…");
        if let Some(flag) = self.cancel_flag.borrow().as_ref() { flag.store(true, Ordering::SeqCst); }
    }

    fn on_punch_clicked(&self) {
        if *self.punched_in.borrow() {
            self.punch_out();
            return;
        }
        self.set_connecting_state();
        set_check_label(&self.vpn_url_label, CheckState::Pending, "Waiting");
        set_check_label(&self.vpn_iface_label, CheckState::Pending, "Waiting");
        set_check_label(&self.sso_label, CheckState::Unknown, "Not started");
        self.append_log("▶  Starting punch-in");

        let cancel_flag = new_cancel_flag();
        *self.cancel_flag.borrow_mut() = Some(cancel_flag.clone());
        let settings_path = self.settings_dir.join("settings.json");
        let creds_path = self.settings_dir.join("credentials.json");
        let (tx, rx) = mpsc::channel();
        *self.ui_rx.borrow_mut() = Some(rx);

        let tx_log = tx.clone();
        let tx_phase = tx.clone();
        let tx_vpn_url = tx.clone();
        let tx_vpn_iface = tx.clone();
        let tx_sso = tx.clone();
        let tx_done = tx.clone();
        let tx_error = tx.clone();
        let tx_cancelled = tx.clone();

        match ReqwestPunch::new() {
            Ok(http) => {
                std::thread::spawn(move || {
                    let cb = PunchCallbacks {
                        log: &|msg| {
                            let _ = tx_log.send(UiMsg::Log(msg.to_string()));
                            if let Some((phase, detail)) = phase_from_log(msg) {
                                let _ = tx_phase.send(UiMsg::Phase { phase, detail });
                            }
                            if let Some((state, detail)) = vpn_url_from_log(msg) {
                                let _ = tx_vpn_url.send(UiMsg::VpnUrl(state, detail));
                            }
                            if let Some((state, detail)) = vpn_iface_from_log(msg) {
                                let _ = tx_vpn_iface.send(UiMsg::VpnIface(state, detail));
                            }
                            if let Some((state, detail)) = sso_from_log(msg) {
                                let _ = tx_sso.send(UiMsg::Sso(state, detail));
                            }
                        },
                        done: &move || { let _ = tx_done.send(UiMsg::Done); },
                        error: &|msg| { let _ = tx_error.send(UiMsg::Error(msg.to_string())); },
                        cancelled: &move || { let _ = tx_cancelled.send(UiMsg::Cancelled); },
                    };
                    run_punch_in(&http, &cb, &cancel_flag, &settings_path, &creds_path);
                });
            }
            Err(e) => {
                self.on_punch_error(&format!("❌  Could not create HTTP client: {}", e));
            }
        }
    }

    fn punch_out(&self) {
        let now = glib::DateTime::now_local();
        let elapsed = match (self.session_start.borrow().as_ref(), now.as_ref().ok()) {
            (Some(start), Some(end)) => end.difference(start).as_seconds(),
            _ => 0,
        };
        let h = elapsed / 3600;
        let m = (elapsed % 3600) / 60;
        let s = elapsed % 60;
        *self.punched_in.borrow_mut() = false;
        *self.session_start.borrow_mut() = None;
        if let Some(btn) = self.punch_button.borrow().as_ref() {
            btn.remove_css_class("destructive-action");
            btn.add_css_class("suggested-action");
            btn.set_label("Punch In");
        }
        self.set_phase(Phase::Idle, "Ready to punch in.");
        if let Some(label) = self.session_label.borrow().as_ref() {
            label.set_text(&format!("Last session: {}h {:02}m {:02}s", h, m, s));
        }
        self.append_log(&format!("■  Punched out ({}h {:02}m {:02}s)", h, m, s));
    }
}

fn add_status_row(grid: &gtk4::Grid, row: i32, name: &str) -> gtk4::Label {
    let key = gtk4::Label::builder().label(name).halign(gtk4::Align::Start).xalign(0.0).build();
    key.add_css_class("dim-label");
    let value = gtk4::Label::builder()
        .label("Unknown")
        .halign(gtk4::Align::Start)
        .xalign(0.0)
        .hexpand(true)
        .wrap(true)
        .max_width_chars(48)
        .lines(2)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .build();
    grid.attach(&key, 0, row, 1, 1);
    grid.attach(&value, 1, row, 1, 1);
    value
}

fn set_check_label(label: &RefCell<Option<gtk4::Label>>, state: CheckState, detail: &str) {
    if let Some(label) = label.borrow().as_ref() {
        let short = summarize_status(detail);
        if short.is_empty() {
            label.set_text(state.label());
        } else {
            label.set_text(&format!("{} — {}", state.label(), short));
        }
    }
}

fn friendly_error(message: &str) -> String {
    let m = message.to_lowercase();
    if m.contains("could not load settings") { return "Could not load settings. Check Activity Log.".into(); }
    if m.contains("work_sso_location") { return "SSO location is not configured.".into(); }
    if m.contains("could not create http client") { return "Could not start network client.".into(); }
    if m.contains("vpn") { return "VPN check failed. See Activity Log.".into(); }
    if m.contains("login submit failed") || m.contains("authentication") { return "Login failed. See Activity Log.".into(); }
    if m.contains("sso") { return "SSO request failed. See Activity Log.".into(); }
    if m.contains("punch failed") || m.contains("punch") { return "Punch failed. See Activity Log.".into(); }
    "Something went wrong. See Activity Log.".into()
}

fn summarize_status(detail: &str) -> String {
    let d = detail.trim();
    let lower = d.to_lowercase();
    if lower.contains("url not reachable") {
        return "URL unreachable".to_string();
    }
    if lower.contains("interface") && lower.contains("unreadable") {
        return "Interface unreadable".to_string();
    }
    if lower.contains("interface") && lower.contains("state is") {
        return "Interface not up".to_string();
    }
    if lower.contains("login page detected") {
        return "Login page detected".to_string();
    }
    if lower.contains("already authenticated") {
        return "Already authenticated".to_string();
    }
    if lower.contains("opening portal") || lower.contains("navigating to") {
        return "Opening portal".to_string();
    }
    if lower.contains("reachable") {
        return "Reachable".to_string();
    }
    if lower.contains("interface up") {
        return "Up".to_string();
    }
    if lower.contains("waiting") || lower.contains("not started") {
        return d.chars().take(40).collect();
    }
    // Generic short fallback: strip common prefixes/emoji and cap length.
    let cleaned = d
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .trim();
    let max = 48;
    if cleaned.chars().count() > max {
        let mut s: String = cleaned.chars().take(max).collect();
        s.push('…');
        s
    } else {
        cleaned.to_string()
    }
}

fn normalize_log_line(text: &str) -> String {
    let one_line = text.replace(['\n', '\r'], " ").trim().to_string();
    if one_line.is_empty() { String::new() } else { format!("{}\n", one_line) }
}

fn trim_log_buffer(buffer: &gtk4::TextBuffer, max_lines: usize) {
    let mut line_count = buffer.line_count() as usize;
    while line_count > max_lines + 1 {
        let mut start = buffer.start_iter();
        let mut end = buffer.start_iter();
        end.forward_line();
        buffer.delete(&mut start, &mut end);
        line_count = buffer.line_count() as usize;
    }
}

fn phase_from_log(msg: &str) -> Option<(Phase, String)> {
    let m = msg.to_lowercase();
    if m.contains("checking vpn") { return Some((Phase::VpnCheck, msg.trim().to_string())); }
    if m.contains("navigating to") { return Some((Phase::Sso, msg.trim().to_string())); }
    if m.contains("entering credentials") { return Some((Phase::Login, "Submitting credentials…".into())); }
    if m.contains("punching in") { return Some((Phase::Punching, "Submitting punch…".into())); }
    if m.contains("punched in successfully") { return Some((Phase::PunchedIn, "Punch-in completed successfully.".into())); }
    None
}

fn vpn_url_from_log(msg: &str) -> Option<(CheckState, String)> {
    let m = msg.to_lowercase();
    if m.contains("vpn url not reachable") { return Some((CheckState::Fail, msg.trim().to_string())); }
    if m.contains("url reachable") { return Some((CheckState::Ok, "Reachable".into())); }
    None
}

fn vpn_iface_from_log(msg: &str) -> Option<(CheckState, String)> {
    let m = msg.to_lowercase();
    if m.contains("vpn interface") && m.contains("unreadable") { return Some((CheckState::Fail, msg.trim().to_string())); }
    if m.contains("vpn interface") && m.contains("state is") { return Some((CheckState::Fail, msg.trim().to_string())); }
    if m.contains("interface up") { return Some((CheckState::Ok, "Up".into())); }
    None
}

fn sso_from_log(msg: &str) -> Option<(CheckState, String)> {
    let m = msg.to_lowercase();
    if m.contains("login page detected") { return Some((CheckState::Ok, "Login page detected".into())); }
    if m.contains("already authenticated") { return Some((CheckState::Ok, "Already authenticated".into())); }
    if m.contains("navigating to") { return Some((CheckState::Pending, "Opening portal".into())); }
    None
}
