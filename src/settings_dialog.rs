//! Settings dialog.
//! Port of punch_gui.py SettingsDialog — composition over inheritance.

use crate::config::{base_dir, load_settings, save_settings, DEFAULTS};
use crate::gpg;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct SettingsDialog {
    pub dialog: gtk4::Dialog,
    _chromedriver_label: Rc<RefCell<Option<gtk4::Label>>>,
    _vpn_iface_entry: Rc<RefCell<Option<gtk4::Entry>>>,
    _sso_entry: Rc<RefCell<Option<gtk4::Entry>>>,
    _vpn_url_entry: Rc<RefCell<Option<gtk4::Entry>>>,
    _sleep_spin: Rc<RefCell<Option<gtk4::SpinButton>>>,
    _deviation_spin: Rc<RefCell<Option<gtk4::SpinButton>>>,
    _headless_sw: Rc<RefCell<Option<gtk4::Switch>>>,
    _maximize_sw: Rc<RefCell<Option<gtk4::Switch>>>,
    _incognito_sw: Rc<RefCell<Option<gtk4::Switch>>>,
    _mute_sw: Rc<RefCell<Option<gtk4::Switch>>>,
    _auto_login_sw: Rc<RefCell<Option<gtk4::Switch>>>,
    _encrypt_sw: Rc<RefCell<Option<gtk4::Switch>>>,
    _gpg_dropdown: Rc<RefCell<Option<gtk4::DropDown>>>,
    _gpg_keys: Rc<RefCell<Vec<(String, String)>>>,
}

impl SettingsDialog {
    pub fn new() -> Rc<Self> {
        let dialog = gtk4::Dialog::builder().title("Settings").build();
        dialog.set_default_size(540, 600);

        // Header bar
        let header_bar = gtk4::HeaderBar::new();
        header_bar.set_show_title_buttons(true);
        dialog.set_titlebar(Some(&header_bar));

        let cancel_btn = gtk4::Button::with_label("Cancel");
        let dialog_weak = dialog.downgrade();
        cancel_btn.connect_clicked(move |_| {
            if let Some(d) = dialog_weak.upgrade() {
                d.close();
            }
        });
        header_bar.pack_start(&cancel_btn);

        // Load existing settings
        let settings_dir = base_dir();
        let settings_path = settings_dir.join("settings.json");
        let settings = load_settings(&settings_path);

        let chromedriver_label = Rc::new(RefCell::new(None::<gtk4::Label>));
        let vpn_iface_entry = Rc::new(RefCell::new(None::<gtk4::Entry>));
        let sso_entry = Rc::new(RefCell::new(None::<gtk4::Entry>));
        let vpn_url_entry = Rc::new(RefCell::new(None::<gtk4::Entry>));
        let sleep_spin = Rc::new(RefCell::new(None::<gtk4::SpinButton>));
        let deviation_spin = Rc::new(RefCell::new(None::<gtk4::SpinButton>));
        let headless_sw = Rc::new(RefCell::new(None::<gtk4::Switch>));
        let maximize_sw = Rc::new(RefCell::new(None::<gtk4::Switch>));
        let incognito_sw = Rc::new(RefCell::new(None::<gtk4::Switch>));
        let mute_sw = Rc::new(RefCell::new(None::<gtk4::Switch>));
        let auto_login_sw = Rc::new(RefCell::new(None::<gtk4::Switch>));
        let encrypt_sw = Rc::new(RefCell::new(None::<gtk4::Switch>));
        let gpg_dropdown = Rc::new(RefCell::new(None::<gtk4::DropDown>));
        let gpg_keys_rc = Rc::new(RefCell::new(Vec::<(String, String)>::new()));

        // Clone field RCs for the save closure
        let cd_label_clone = chromedriver_label.clone();
        let vpn_iface_clone = vpn_iface_entry.clone();
        let sso_clone = sso_entry.clone();
        let vpn_url_clone = vpn_url_entry.clone();
        let sleep_clone = sleep_spin.clone();
        let deviation_clone = deviation_spin.clone();
        let headless_clone = headless_sw.clone();
        let maximize_clone = maximize_sw.clone();
        let incognito_clone = incognito_sw.clone();
        let mute_clone = mute_sw.clone();
        let auto_login_clone = auto_login_sw.clone();
        let encrypt_clone = encrypt_sw.clone();
        let gpg_dropdown_clone = gpg_dropdown.clone();
        let gpg_keys_clone = gpg_keys_rc.clone();

        let save_btn = gtk4::Button::with_label("Save");
        save_btn.add_css_class("suggested-action");
        let dialog_weak2 = dialog.downgrade();
        save_btn.connect_clicked(move |_| {
            if let Some(d) = dialog_weak2.upgrade() {
                // Collect all values from UI widgets, preserving unknown keys.
                let existing = load_settings(settings_dir.join("settings.json"));
                let mut settings = existing.as_object().cloned().unwrap_or_default();

                if let Some(lbl) = cd_label_clone.borrow().as_ref() {
                    settings.insert(
                        "chromedriver_path".to_string(),
                        serde_json::Value::String(lbl.text().to_string()),
                    );
                }
                if let Some(entry) = vpn_iface_clone.borrow().as_ref() {
                    settings.insert(
                        "vpn_interface".to_string(),
                        serde_json::Value::String(entry.text().to_string()),
                    );
                }
                if let Some(entry) = sso_clone.borrow().as_ref() {
                    settings.insert(
                        "work_sso_location".to_string(),
                        serde_json::Value::String(entry.text().to_string()),
                    );
                }
                if let Some(entry) = vpn_url_clone.borrow().as_ref() {
                    settings.insert(
                        "VPN Update Path".to_string(),
                        serde_json::Value::String(entry.text().to_string()),
                    );
                }
                if let Some(spin) = sleep_clone.borrow().as_ref() {
                    settings.insert(
                        "antifarm_sleep".to_string(),
                        serde_json::Value::Number(
                            serde_json::Number::from_f64(spin.value() as f64)
                                .unwrap_or(serde_json::Number::from(8)),
                        ),
                    );
                }
                if let Some(spin) = deviation_clone.borrow().as_ref() {
                    settings.insert(
                        "deviation".to_string(),
                        serde_json::Value::Number(
                            serde_json::Number::from_f64(spin.value() as f64)
                                .unwrap_or(serde_json::Number::from(5)),
                        ),
                    );
                }
                if let Some(sw) = headless_clone.borrow().as_ref() {
                    settings.insert(
                        "headless".to_string(),
                        serde_json::Value::Bool(sw.is_active()),
                    );
                }
                if let Some(sw) = maximize_clone.borrow().as_ref() {
                    settings.insert(
                        "maximize_window".to_string(),
                        serde_json::Value::Bool(sw.is_active()),
                    );
                }
                if let Some(sw) = incognito_clone.borrow().as_ref() {
                    settings.insert(
                        "incognito".to_string(),
                        serde_json::Value::Bool(sw.is_active()),
                    );
                }
                if let Some(sw) = mute_clone.borrow().as_ref() {
                    settings.insert(
                        "mute_audio".to_string(),
                        serde_json::Value::Bool(sw.is_active()),
                    );
                }
                if let Some(sw) = auto_login_clone.borrow().as_ref() {
                    settings.insert(
                        "auto_login".to_string(),
                        serde_json::Value::Bool(sw.is_active()),
                    );
                }
                let use_gpg = encrypt_clone
                    .borrow()
                    .as_ref()
                    .map(|s| s.is_active())
                    .unwrap_or(false);
                settings.insert(
                    "encrypt_credentials".to_string(),
                    serde_json::Value::Bool(use_gpg),
                );
                let gpg_key = if use_gpg {
                    let keys = gpg_keys_clone.borrow();
                    gpg_dropdown_clone
                        .borrow()
                        .as_ref()
                        .and_then(|dd| keys.get(dd.selected() as usize))
                        .map(|(k, _)| k.clone())
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                settings.insert("gpg_key".to_string(), serde_json::Value::String(gpg_key));

                let settings_value = serde_json::Value::Object(settings);
                let settings_path = settings_dir.join("settings.json");
                if let Err(e) = save_settings(&settings_path, &settings_value) {
                    eprintln!("Could not save settings: {}", e);
                }
                d.close();
            }
        });
        header_bar.pack_end(&save_btn);

        // Scrolled content
        let scrolled = gtk4::ScrolledWindow::new();
        scrolled.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        scrolled.set_vexpand(true);
        dialog.content_area().append(&scrolled);

        let main_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .margin_start(12)
            .margin_end(12)
            .margin_top(12)
            .margin_bottom(12)
            .spacing(12)
            .build();
        scrolled.set_child(Some(&main_box));

        // Paths group
        let paths_group = group_frame(&main_box, "Paths");
        let cd_row = action_row(&paths_group, "ChromeDriver", "Path to chromedriver binary");
        let cd_default = get_default("chromedriver_path");
        let cd_value = settings
            .get("chromedriver_path")
            .and_then(|v| v.as_str())
            .unwrap_or(cd_default.as_str());
        let lbl = gtk4::Label::builder()
            .label(cd_value)
            .max_width_chars(28)
            .hexpand(true)
            .halign(gtk4::Align::Start)
            .build();
        lbl.set_valign(gtk4::Align::Center);
        let pick_btn = gtk4::Button::from_icon_name("document-open-symbolic");
        pick_btn.set_valign(gtk4::Align::Center);
        pick_btn.add_css_class("flat");
        cd_row.append(&lbl);
        cd_row.append(&pick_btn);
        *chromedriver_label.borrow_mut() = Some(lbl);

        let vpn_iface_default = get_default("vpn_interface");
        let vpn_iface_value = settings
            .get("vpn_interface")
            .and_then(|v| v.as_str())
            .unwrap_or(vpn_iface_default.as_str());
        let vpn_iface =
            entry_row(&paths_group, "VPN interface state file", vpn_iface_value);
        *vpn_iface_entry.borrow_mut() = Some(vpn_iface);

        // Network group
        let net_group = group_frame(&main_box, "Network");
        let sso_default = get_default("work_sso_location");
        let sso_value = settings
            .get("work_sso_location")
            .and_then(|v| v.as_str())
            .unwrap_or(sso_default.as_str());
        let sso = entry_row(&net_group, "SSO / portal URL", sso_value);
        *sso_entry.borrow_mut() = Some(sso);
        let vpn_url_default = get_default("VPN Update Path");
        let vpn_url_value = settings
            .get("VPN Update Path")
            .and_then(|v| v.as_str())
            .unwrap_or(vpn_url_default.as_str());
        let vpn_url = entry_row(&net_group, "VPN check URL", vpn_url_value);
        *vpn_url_entry.borrow_mut() = Some(vpn_url);

        // Timing group
        let timing_group = group_frame(&main_box, "Timing");
        let sleep_value = settings
            .get("antifarm_sleep")
            .and_then(|v| v.as_f64())
            .unwrap_or(get_default("antifarm_sleep").parse::<f64>().unwrap_or(8.0));
        let (sleep_spin_btn, _) =
            spin_row(&timing_group, "Antifarm sleep", "seconds", 0.0, 120.0, sleep_value);
        *sleep_spin.borrow_mut() = Some(sleep_spin_btn);
        let deviation_value = settings
            .get("deviation")
            .and_then(|v| v.as_f64())
            .unwrap_or(get_default("deviation").parse::<f64>().unwrap_or(5.0));
        let (deviation_spin_btn, _) = spin_row(
            &timing_group,
            "Deviation",
            "seconds",
            0.0,
            60.0,
            deviation_value,
        );
        *deviation_spin.borrow_mut() = Some(deviation_spin_btn);

        // Browser group
        let browser_group = group_frame(&main_box, "Browser");
        let headless_value = settings
            .get("headless")
            .and_then(|v| v.as_bool())
            .unwrap_or(get_default("headless") == "true");
        let headless = switch_row(
            &browser_group,
            "Headless mode",
            "Run Chrome without a visible window",
            headless_value,
        );
        *headless_sw.borrow_mut() = Some(headless);
        let maximize_value = settings
            .get("maximize_window")
            .and_then(|v| v.as_bool())
            .unwrap_or(get_default("maximize_window") == "true");
        let maximize = switch_row(
            &browser_group,
            "Maximize window",
            "Start Chrome maximized",
            maximize_value,
        );
        *maximize_sw.borrow_mut() = Some(maximize);
        let incognito_value = settings
            .get("incognito")
            .and_then(|v| v.as_bool())
            .unwrap_or(get_default("incognito") == "true");
        let incognito = switch_row(
            &browser_group,
            "Incognito mode",
            "Open Chrome in a private window",
            incognito_value,
        );
        *incognito_sw.borrow_mut() = Some(incognito);
        let mute_value = settings
            .get("mute_audio")
            .and_then(|v| v.as_bool())
            .unwrap_or(get_default("mute_audio") == "true");
        let mute = switch_row(
            &browser_group,
            "Mute audio",
            "Silence Chrome during automation",
            mute_value,
        );
        *mute_sw.borrow_mut() = Some(mute);

        // Login group
        let login_group = group_frame(&main_box, "Login");
        let auto_login_value = settings
            .get("auto_login")
            .and_then(|v| v.as_bool())
            .unwrap_or(get_default("auto_login") == "true");
        let auto_login = switch_row(
            &login_group,
            "Auto login",
            "Fill credentials automatically",
            auto_login_value,
        );
        *auto_login_sw.borrow_mut() = Some(auto_login);

        // Encryption group — same config encrypts both settings.json and credentials.json
        let enc_group = group_frame(&main_box, "Encryption");
        let enc_desc = gtk4::Label::builder()
            .label("When enabled, settings.json and credentials.json are GPG-encrypted on disk.")
            .halign(gtk4::Align::Start)
            .wrap(true)
            .hexpand(true)
            .build();
        enc_desc.add_css_class("caption");
        enc_group.append(&enc_desc);

        let encrypt_active = settings
            .get("encrypt_credentials")
            .and_then(|v| v.as_bool())
            .unwrap_or(get_default("encrypt_credentials") == "true");
        let encrypt_switch = switch_row(
            &enc_group,
            "Encrypt files",
            "Use a GPG key to encrypt settings and credentials",
            encrypt_active,
        );
        *encrypt_sw.borrow_mut() = Some(encrypt_switch.clone());

        let gpg_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .margin_start(12)
            .margin_top(8)
            .build();
        let gpg_label = gtk4::Label::builder()
            .label("GPG Key")
            .halign(gtk4::Align::Start)
            .build();
        gpg_label.add_css_class("caption");
        gpg_row.append(&gpg_label);

        let string_list = gtk4::StringList::new(&[]);
        let dropdown = gtk4::DropDown::builder()
            .model(&string_list)
            .hexpand(true)
            .build();
        let keys = gpg::list_keys();
        let current = settings
            .get("gpg_key")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut active_idx = 0u32;
        if !keys.is_empty() {
            for (i, (key_id, uid)) in keys.iter().enumerate() {
                let short_uid = if uid.len() > 30 {
                    format!("{}…", &uid[..30])
                } else {
                    uid.clone()
                };
                string_list.append(&format!("{}  {}", key_id, short_uid));
                if key_id == &current {
                    active_idx = i as u32;
                }
            }
            dropdown.set_selected(active_idx);
        } else {
            string_list.append("No GPG keys found");
            dropdown.set_selected(0);
        }
        gpg_row.append(&dropdown);
        gpg_row.set_visible(encrypt_active);
        enc_group.append(&gpg_row);
        *gpg_dropdown.borrow_mut() = Some(dropdown);
        *gpg_keys_rc.borrow_mut() = keys;

        let gpg_row_clone = gpg_row.clone();
        encrypt_switch.connect_state_set(move |_, state| {
            gpg_row_clone.set_visible(state);
            glib::Propagation::Proceed
        });

        Rc::new(Self {
            dialog,
            _chromedriver_label: chromedriver_label,
            _vpn_iface_entry: vpn_iface_entry,
            _sso_entry: sso_entry,
            _vpn_url_entry: vpn_url_entry,
            _sleep_spin: sleep_spin,
            _deviation_spin: deviation_spin,
            _headless_sw: headless_sw,
            _maximize_sw: maximize_sw,
            _incognito_sw: incognito_sw,
            _mute_sw: mute_sw,
            _auto_login_sw: auto_login_sw,
            _encrypt_sw: encrypt_sw,
            _gpg_dropdown: gpg_dropdown,
            _gpg_keys: gpg_keys_rc,
        })
    }

    pub fn present_with_parent(&self, parent: &impl IsA<gtk4::Window>) {
        self.dialog.set_transient_for(Some(parent));
        self.dialog.present();
    }
}

fn get_default(key: &str) -> String {
    DEFAULTS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.to_string())
        .unwrap_or_default()
}

fn group_frame(parent: &gtk4::Box, title: &str) -> gtk4::Box {
    let frame = gtk4::Frame::new(Some(title));
    frame.set_label_align(0.0);
    parent.append(&frame);

    let box_ = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .margin_start(12)
        .margin_end(12)
        .margin_top(8)
        .margin_bottom(8)
        .spacing(6)
        .build();
    frame.set_child(Some(&box_));
    box_
}

fn action_row(parent: &gtk4::Box, title: &str, subtitle: &str) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(12)
        .valign(gtk4::Align::Center)
        .build();
    parent.append(&row);

    let label = gtk4::Label::builder()
        .label(title)
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .build();
    label.set_width_chars(24);
    row.append(&label);

    let sub = gtk4::Label::builder()
        .label(subtitle)
        .halign(gtk4::Align::Start)
        .build();
    sub.add_css_class("caption");
    sub.set_hexpand(true);
    row.append(&sub);

    row
}

fn entry_row(parent: &gtk4::Box, title: &str, text: &str) -> gtk4::Entry {
    let row = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(12)
        .valign(gtk4::Align::Center)
        .build();
    parent.append(&row);

    let label = gtk4::Label::builder()
        .label(title)
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .build();
    label.set_width_chars(24);
    row.append(&label);

    let entry = gtk4::Entry::builder()
        .text(text)
        .hexpand(true)
        .build();
    row.append(&entry);
    entry
}

fn spin_row(
    parent: &gtk4::Box,
    title: &str,
    subtitle: &str,
    lo: f64,
    hi: f64,
    val: f64,
) -> (gtk4::SpinButton, gtk4::Box) {
    let row = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(12)
        .valign(gtk4::Align::Center)
        .build();
    parent.append(&row);

    let label = gtk4::Label::builder()
        .label(title)
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .build();
    label.set_width_chars(24);
    row.append(&label);

    let sub = gtk4::Label::builder()
        .label(subtitle)
        .halign(gtk4::Align::Start)
        .build();
    sub.add_css_class("caption");
    row.append(&sub);

    let adj = gtk4::Adjustment::new(val, lo, hi, 1.0, 10.0, 0.0);
    let spin = gtk4::SpinButton::new(Some(&adj), 1.0, 0);
    spin.set_valign(gtk4::Align::Center);
    row.append(&spin);

    (spin, row)
}

fn switch_row(parent: &gtk4::Box, title: &str, subtitle: &str, active: bool) -> gtk4::Switch {
    let row = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(12)
        .valign(gtk4::Align::Center)
        .build();
    parent.append(&row);

    let label = gtk4::Label::builder()
        .label(title)
        .halign(gtk4::Align::Start)
        .hexpand(true)
        .build();
    label.set_width_chars(24);
    row.append(&label);

    let sub = gtk4::Label::builder()
        .label(subtitle)
        .halign(gtk4::Align::Start)
        .build();
    sub.add_css_class("caption");
    sub.set_hexpand(true);
    row.append(&sub);

    let sw = gtk4::Switch::new();
    sw.set_active(active);
    sw.set_valign(gtk4::Align::Center);
    row.append(&sw);
    sw
}
