//! Main window.
//! Port of punch_gui.py PunchTrackerWindow with real punch worker.

use crate::about;
use crate::config::base_dir;
use crate::credentials_dialog::CredentialsDialog;
use crate::fireworks_dialog::SuperCoolDialog;
use crate::punch::{new_cancel_flag, run_punch_in, PunchCallbacks, ReqwestPunch};
use crate::settings_dialog::SettingsDialog;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::mpsc;

/// Messages sent from the worker thread to the GTK main thread.
enum UiMsg {
    Log(String),
    Done,
    Error(String),
    Cancelled,
}

pub struct PunchTrackerWindow {
    pub window: gtk4::ApplicationWindow,
    self_rc: RefCell<Option<Rc<Self>>>,
    punched_in: RefCell<bool>,
    session_start: RefCell<Option<glib::DateTime>>,
    cancel_flag: RefCell<Option<Arc<AtomicBool>>>,
    ui_rx: RefCell<Option<mpsc::Receiver<UiMsg>>>,
    subtitle_label: RefCell<Option<gtk4::Label>>,
    punch_button: RefCell<Option<gtk4::Button>>,
    cancel_button: RefCell<Option<gtk4::Button>>,
    console_buffer: RefCell<Option<gtk4::TextBuffer>>,
    status_dot: RefCell<Option<gtk4::DrawingArea>>,
    status_label: RefCell<Option<gtk4::Label>>,
    session_label: RefCell<Option<gtk4::Label>>,
    clock_label: RefCell<Option<gtk4::Label>>,
    settings_dir: PathBuf,
}

impl PunchTrackerWindow {
    pub fn new(app: &gtk4::Application, auto_login: bool) -> Rc<Self> {
        let window = gtk4::ApplicationWindow::builder()
            .application(app)
            .title("Punch Tracker")
            .build();
        window.set_default_size(640, 560);

        // CSS for log view
        let css = gtk4::CssProvider::new();
        let _ = css.load_from_data(".log-view { font-family: monospace; font-size: 13px; }");

        // Header bar
        let header_bar = gtk4::HeaderBar::new();
        header_bar.set_show_title_buttons(true);
        window.set_titlebar(Some(&header_bar));

        let title_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(2)
            .build();
        let title_label = gtk4::Label::builder()
            .label("Punch Tracker")
            .halign(gtk4::Align::Start)
            .build();
        title_label.add_css_class("title");
        let subtitle_label = gtk4::Label::builder()
            .label("Clocked out")
            .halign(gtk4::Align::Start)
            .build();
        subtitle_label.add_css_class("subtitle");
        title_box.append(&title_label);
        title_box.append(&subtitle_label);
        header_bar.set_title_widget(Some(&title_box));

        let punch_button = gtk4::Button::with_label("Punch In");
        punch_button.add_css_class("suggested-action");

        let cancel_button = gtk4::Button::with_label("Cancel");
        cancel_button.add_css_class("destructive-action");
        cancel_button.set_visible(false);

        // Menu buttons
        let super_cool_btn = gtk4::Button::with_label("Super Cool…");
        let settings_btn = gtk4::Button::with_label("Settings");
        let creds_btn = gtk4::Button::with_label("Sign-in Credentials");
        let about_btn = gtk4::Button::with_label("About Punch Tracker");

        header_bar.pack_start(&super_cool_btn);
        header_bar.pack_start(&settings_btn);
        header_bar.pack_start(&creds_btn);
        header_bar.pack_start(&about_btn);
        header_bar.pack_end(&cancel_button);
        header_bar.pack_end(&punch_button);

        // Log view
        let scrolled = gtk4::ScrolledWindow::new();
        scrolled.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Always);
        scrolled.add_css_class("frame");
        scrolled.set_vexpand(true);

        let text_view = gtk4::TextView::new();
        text_view.add_css_class("log-view");
        text_view.style_context().add_provider(
            &css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        text_view.set_wrap_mode(gtk4::WrapMode::WordChar);
        text_view.set_editable(false);
        text_view.set_cursor_visible(false);
        text_view.set_left_margin(8);
        text_view.set_right_margin(8);
        text_view.set_top_margin(8);
        text_view.set_bottom_margin(8);
        let buffer = text_view.buffer();
        scrolled.set_child(Some(&text_view));

        let clamp_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .margin_start(12)
            .margin_end(12)
            .margin_top(12)
            .margin_bottom(12)
            .build();
        clamp_box.set_hexpand(true);
        clamp_box.set_vexpand(true);
        clamp_box.append(&scrolled);

        // Action bar
        let action_bar = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .margin_start(12)
            .margin_end(12)
            .margin_top(6)
            .margin_bottom(6)
            .build();

        let status_dot = gtk4::DrawingArea::new();
        status_dot.set_content_width(10);
        status_dot.set_content_height(10);

        let status_label = gtk4::Label::builder()
            .label("Clocked out")
            .halign(gtk4::Align::Start)
            .build();
        status_label.add_css_class("caption");

        let session_label = gtk4::Label::builder()
            .label("")
            .halign(gtk4::Align::End)
            .build();
        session_label.add_css_class("caption");
        session_label.add_css_class("dim-label");

        let clock_label = gtk4::Label::builder()
            .label("")
            .halign(gtk4::Align::Center)
            .build();
        clock_label.add_css_class("caption");
        clock_label.add_css_class("dim-label");

        action_bar.append(&status_dot);
        action_bar.append(&status_label);
        action_bar.append(&session_label);

        let center_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .hexpand(true)
            .build();
        center_box.append(&clock_label);
        action_bar.append(&center_box);

        let main_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .build();
        main_box.append(&clamp_box);
        main_box.append(&action_bar);
        window.set_child(Some(&main_box));

        let settings_dir = base_dir();

        let this = Rc::new(Self {
            window,
            self_rc: RefCell::new(None),
            punched_in: RefCell::new(false),
            session_start: RefCell::new(None),
            cancel_flag: RefCell::new(None),
            ui_rx: RefCell::new(None),
            subtitle_label: RefCell::new(Some(subtitle_label)),
            punch_button: RefCell::new(Some(punch_button)),
            cancel_button: RefCell::new(Some(cancel_button)),
            console_buffer: RefCell::new(Some(buffer)),
            status_dot: RefCell::new(Some(status_dot)),
            status_label: RefCell::new(Some(status_label)),
            session_label: RefCell::new(Some(session_label)),
            clock_label: RefCell::new(Some(clock_label)),
            settings_dir,
        });

        // Store self Rc for use in closures
        *this.self_rc.borrow_mut() = Some(this.clone());

        // Connect signals
        let weak = Rc::downgrade(&this);
        let punch_btn = this.punch_button.borrow().clone().unwrap();
        punch_btn.connect_clicked(move |_| {
            if let Some(win) = weak.upgrade() {
                win.on_punch_clicked();
            }
        });

        let weak2 = Rc::downgrade(&this);
        let cancel_btn = this.cancel_button.borrow().clone().unwrap();
        cancel_btn.connect_clicked(move |_| {
            if let Some(win) = weak2.upgrade() {
                win.on_cancel_clicked();
            }
        });

        // Menu buttons
        let weak3 = Rc::downgrade(&this);
        super_cool_btn.connect_clicked(move |_| {
            if let Some(win) = weak3.upgrade() {
                win.on_super_cool();
            }
        });

        let weak4 = Rc::downgrade(&this);
        settings_btn.connect_clicked(move |_| {
            if let Some(win) = weak4.upgrade() {
                win.on_settings();
            }
        });

        let weak5 = Rc::downgrade(&this);
        creds_btn.connect_clicked(move |_| {
            if let Some(win) = weak5.upgrade() {
                win.on_credentials();
            }
        });

        let weak6 = Rc::downgrade(&this);
        about_btn.connect_clicked(move |_| {
            if let Some(win) = weak6.upgrade() {
                win.on_about();
            }
        });

        // Start clock using add_tick_callback (no Send requirement)
        let tick_clone = this.clone();
        this.window.add_tick_callback(move |_, _| {
            tick_clone.update_clock();
            std::ops::ControlFlow::Continue(()).into()
        });

        // Poll for UI messages from worker thread
        let ui_clone = this.clone();
        this.window.add_tick_callback(move |_, _| {
            ui_clone.process_ui_msgs();
            std::ops::ControlFlow::Continue(()).into()
        });

        // Auto-punch if launched with --login
        if auto_login {
            this.on_punch_clicked();
        }

        this
    }

    pub fn present(&self) {
        self.window.present();
    }

    /// Process UI messages sent from the worker thread via mpsc channel.
    fn process_ui_msgs(&self) {
        if let Some(rx) = self.ui_rx.borrow().as_ref() {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    UiMsg::Log(msg) => self.append_to_console(&msg),
                    UiMsg::Done => self.on_punch_success(),
                    UiMsg::Error(msg) => self.on_punch_error(&msg),
                    UiMsg::Cancelled => self.on_punch_cancelled(),
                }
            }
        }
    }

    fn update_clock(&self) -> glib::ControlFlow {
        if let Some(label) = self.clock_label.borrow().as_ref() {
            if let Ok(now) = glib::DateTime::now_local() {
                if let Ok(formatted) = now.format("%H:%M:%S") {
                    label.set_text(&formatted);
                }
            }
        }
        glib::ControlFlow::Continue
    }

    fn append_to_console(&self, text: &str) {
        if let Some(buffer) = self.console_buffer.borrow().as_ref() {
            let mut end = buffer.end_iter();
            buffer.insert(&mut end, text);
        }
    }

    fn set_connecting_state(&self) {
        if let Some(btn) = self.punch_button.borrow().as_ref() {
            btn.set_sensitive(false);
            btn.set_label("Connecting…");
        }
        if let Some(btn) = self.cancel_button.borrow().as_ref() {
            btn.set_visible(true);
        }
        if let Some(label) = self.subtitle_label.borrow().as_ref() {
            label.set_label("Connecting…");
        }
        if let Some(label) = self.status_label.borrow().as_ref() {
            label.set_label("Connecting…");
        }
    }

    /// Reset UI to a failed state when the HTTP client can't be created.
    fn set_connecting_state_failed(&self) {
        if let Some(btn) = self.punch_button.borrow().as_ref() {
            btn.set_sensitive(true);
            btn.set_label("Punch In");
        }
        if let Some(btn) = self.cancel_button.borrow().as_ref() {
            btn.set_visible(false);
        }
        if let Some(label) = self.subtitle_label.borrow().as_ref() {
            label.set_label("Error");
        }
        if let Some(label) = self.status_label.borrow().as_ref() {
            label.set_label("Error");
        }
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
        if let Some(btn) = self.cancel_button.borrow().as_ref() {
            btn.set_visible(false);
        }
        if let Some(label) = self.subtitle_label.borrow().as_ref() {
            label.set_label("Punched in");
        }
        if let Some(label) = self.status_label.borrow().as_ref() {
            label.set_label("Punched in");
        }
        if let Some(dot) = self.status_dot.borrow().as_ref() {
            dot.queue_draw();
        }
        if let Some(label) = self.session_label.borrow().as_ref() {
            label.set_label("Session in progress");
        }

        let dialog = SuperCoolDialog::new();
        dialog.present_with_parent(&self.window);
    }

    fn on_punch_error(&self, message: &str) {
        if let Some(btn) = self.punch_button.borrow().as_ref() {
            btn.set_sensitive(true);
            btn.set_label("Punch In");
        }
        if let Some(btn) = self.cancel_button.borrow().as_ref() {
            btn.set_visible(false);
        }
        if let Some(label) = self.subtitle_label.borrow().as_ref() {
            label.set_label("Error");
        }
        if let Some(label) = self.status_label.borrow().as_ref() {
            label.set_label("Error");
        }
        self.append_to_console(message);
    }

    fn on_punch_cancelled(&self) {
        if let Some(btn) = self.punch_button.borrow().as_ref() {
            btn.set_sensitive(true);
            btn.set_label("Punch In");
        }
        if let Some(btn) = self.cancel_button.borrow().as_ref() {
            btn.set_visible(false);
        }
        if let Some(label) = self.subtitle_label.borrow().as_ref() {
            label.set_label("Clocked out");
        }
        if let Some(label) = self.status_label.borrow().as_ref() {
            label.set_label("Clocked out");
        }
        self.append_to_console("🚫  Login cancelled\n");
    }

    fn on_cancel_clicked(&self) {
        if let Some(btn) = self.cancel_button.borrow().as_ref() {
            btn.set_sensitive(false);
        }
        self.append_to_console("⏹️   Cancelling…\n");
        // Signal the worker thread to cancel.
        if let Some(flag) = self.cancel_flag.borrow().as_ref() {
            flag.store(true, Ordering::SeqCst);
        }
    }

    fn on_punch_clicked(&self) {
        if !*self.punched_in.borrow() {
            self.set_connecting_state();
            if let Ok(now) = glib::DateTime::now_local() {
                if let Ok(formatted) = now.format("%H:%M:%S") {
                    self.append_to_console(&format!(
                        "▶  Starting punch-in at {}\n",
                        formatted
                    ));
                }
            }

            // Real punch worker — runs on a background thread.
            let cancel_flag = new_cancel_flag();
            *self.cancel_flag.borrow_mut() = Some(cancel_flag.clone());

            let settings_path = self.settings_dir.join("settings.json");
            let creds_path = self.settings_dir.join("credentials.json");

            // Channel for worker thread -> GTK main thread communication.
            let (tx, rx) = mpsc::channel();
            *self.ui_rx.borrow_mut() = Some(rx);

            let tx_log = tx.clone();
            let tx_done = tx.clone();
            let tx_error = tx.clone();
            let tx_cancelled = tx.clone();

            match ReqwestPunch::new() {
                Ok(http) => {
                    std::thread::spawn(move || {
                        let cb = PunchCallbacks {
                            log: &|msg| {
                                let _ = tx_log.send(UiMsg::Log(msg.to_string()));
                            },
                            done: &move || {
                                let _ = tx_done.send(UiMsg::Done);
                            },
                            error: &|msg| {
                                let _ = tx_error.send(UiMsg::Error(msg.to_string()));
                            },
                            cancelled: &move || {
                                let _ = tx_cancelled.send(UiMsg::Cancelled);
                            },
                        };
                        run_punch_in(&http, &cb, &cancel_flag, &settings_path, &creds_path);
                    });
                }
                Err(e) => {
                    self.append_to_console(&format!(
                        "❌  Could not create HTTP client: {}\n",
                        e
                    ));
                    self.set_connecting_state_failed();
                }
            }
        } else {
            self.punch_out();
        }
    }

    fn punch_out(&self) {
        let now = glib::DateTime::now_local();
        let elapsed = match (
            self.session_start.borrow().as_ref(),
            now.as_ref().ok(),
        ) {
            (Some(start), Some(end)) => end.difference(start).as_microseconds() / 1_000_000,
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
        if let Some(label) = self.subtitle_label.borrow().as_ref() {
            label.set_label("Clocked out");
        }
        if let Some(label) = self.status_label.borrow().as_ref() {
            label.set_label("Clocked out");
        }
        if let Some(label) = self.session_label.borrow().as_ref() {
            label.set_label(&format!("Last: {}h {:02}m {:02}s", h, m, s));
        }
        if let Ok(now) = now {
            if let Ok(formatted) = now.format("%Y-%m-%d") {
                self.append_to_console(&format!(
                    "■  Punched out {}  ({}h {:02}m {:02}s)\n\n",
                    formatted,
                    h, m, s
                ));
            }
        }
        if let Some(dot) = self.status_dot.borrow().as_ref() {
            dot.queue_draw();
        }
    }

    fn on_super_cool(&self) {
        let dialog = SuperCoolDialog::new();
        dialog.present_with_parent(&self.window);
    }

    fn on_settings(&self) {
        let dialog = SettingsDialog::new();
        dialog.present_with_parent(&self.window);
    }

    fn on_credentials(&self) {
        let dialog = CredentialsDialog::new();
        dialog.present_with_parent(&self.window);
    }

    fn on_about(&self) {
        about::show_about(&self.window);
    }
}
