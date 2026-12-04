//! Preferences dialog using libadwaita.

use crate::config::{load_unified_settings, save_settings, set_credentials_in_settings, Credentials, DEFAULTS};
use crate::gpg;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

pub struct SettingsDialog {
    pub dialog: adw::PreferencesWindow,
}

impl SettingsDialog {
    pub fn new(settings_dir: PathBuf) -> Rc<Self> {
        let dialog = adw::PreferencesWindow::builder()
            .title("Preferences")
            .default_width(640)
            .default_height(720)
            .search_enabled(false)
            .build();

        let settings_path = settings_dir.join("settings.json");
        let creds_path = settings_dir.join("credentials.json");
        let settings = load_unified_settings(&settings_path, &creds_path);
        let creds = crate::config::get_credentials(&settings, &creds_path);

        let page = adw::PreferencesPage::new();
        dialog.add(&page);

        // Network
        let network = adw::PreferencesGroup::builder().title("Network").build();
        page.add(&network);
        let sso_row = entry_row("SSO / portal URL", get_str(&settings, "work_sso_location"));
        network.add(&sso_row.0);
        let vpn_url_row = entry_row("VPN check URL", get_str(&settings, "VPN Update Path"));
        network.add(&vpn_url_row.0);

        // VPN interface dropdown
        let iface_model = gtk4::StringList::new(&[]);
        let interfaces = list_interfaces();
        let mut iface_selected = 0u32;
        let mut iface_values: Vec<String> = Vec::new();
        iface_model.append("None / not configured");
        iface_values.push(String::new());
        let current_iface = settings.get("vpn_interface").and_then(|v| v.as_str()).unwrap_or("");
        let current_iface_name = interface_name_from_path(current_iface);
        for (i, iface) in interfaces.iter().enumerate() {
            let oper = read_operstate(iface);
            iface_model.append(&format!("{} ({})", iface, oper));
            iface_values.push(format!("/sys/class/net/{}/operstate", iface));
            if iface == &current_iface_name {
                iface_selected = (i + 1) as u32;
            }
        }
        if !current_iface.is_empty() && iface_selected == 0 {
            iface_model.append(&format!("Custom: {}", current_iface));
            iface_values.push(current_iface.to_string());
            iface_selected = (iface_values.len() - 1) as u32;
        }
        let iface_row = adw::ComboRow::builder()
            .title("VPN interface")
            .subtitle("Select a system interface; its operstate file is used")
            .model(&iface_model)
            .build();
        iface_row.set_selected(iface_selected);
        network.add(&iface_row);

        // Timing
        let timing = adw::PreferencesGroup::builder().title("Timing").build();
        page.add(&timing);
        let sleep_row = spin_row("Antifarm sleep", "Seconds before submitting login", 0.0, 120.0, get_f64(&settings, "antifarm_sleep", 8.0));
        timing.add(&sleep_row.0);
        let deviation_row = spin_row("Deviation", "Random deviation seconds", 0.0, 60.0, get_f64(&settings, "deviation", 5.0));
        timing.add(&deviation_row.0);

        // Browser
        let browser = adw::PreferencesGroup::builder().title("Browser").description("Legacy browser settings kept for compatibility.").build();
        page.add(&browser);
        let headless = switch_row("Headless mode", "Run Chrome without a visible window", get_bool(&settings, "headless", false));
        browser.add(&headless.0);
        let maximize = switch_row("Maximize window", "Start Chrome maximized", get_bool(&settings, "maximize_window", true));
        browser.add(&maximize.0);
        let incognito = switch_row("Incognito mode", "Open Chrome in a private window", get_bool(&settings, "incognito", true));
        browser.add(&incognito.0);
        let mute = switch_row("Mute audio", "Silence Chrome during automation", get_bool(&settings, "mute_audio", true));
        browser.add(&mute.0);

        // Credentials
        let cred_group = adw::PreferencesGroup::builder().title("Credentials").description("Stored in settings.json.").build();
        page.add(&cred_group);
        let login_row = entry_row("Username", &creds.login);
        cred_group.add(&login_row.0);
        let pass_row = password_entry_row("Password", &creds.password);
        cred_group.add(&pass_row.0);
        let auto_login = switch_row("Auto login", "Fill credentials automatically", get_bool(&settings, "auto_login", true));
        cred_group.add(&auto_login.0);

        // Encryption
        let enc_group = adw::PreferencesGroup::builder().title("Encryption").description("Encrypts the entire settings.json file, including credentials.").build();
        page.add(&enc_group);
        let encrypt = switch_row("Encrypt settings file", "Use a GPG key to encrypt settings.json", get_bool(&settings, "encrypt_credentials", false));
        enc_group.add(&encrypt.0);
        let gpg_model = gtk4::StringList::new(&[]);
        let keys = gpg::list_keys();
        let mut key_values: Vec<String> = Vec::new();
        let mut key_selected = 0u32;
        let current_key = settings.get("gpg_key").and_then(|v| v.as_str()).unwrap_or("");
        if keys.is_empty() {
            gpg_model.append("No GPG keys found");
        } else {
            for (i, (id, uid)) in keys.iter().enumerate() {
                let short = if uid.len() > 40 { format!("{}…", &uid[..40]) } else { uid.clone() };
                gpg_model.append(&format!("{}  {}", id, short));
                key_values.push(id.clone());
                if id == current_key { key_selected = i as u32; }
            }
        }
        let gpg_row = adw::ComboRow::builder().title("GPG key").model(&gpg_model).build();
        gpg_row.set_selected(key_selected);
        gpg_row.set_visible(encrypt.1.is_active());
        enc_group.add(&gpg_row);
        let gpg_row_clone = gpg_row.clone();
        encrypt.1.connect_active_notify(move |sw| { gpg_row_clone.set_visible(sw.is_active()); });

        // Save button in header area via action
        let save_btn = gtk4::Button::with_label("Save");
        save_btn.add_css_class("suggested-action");
        // Adw.PreferencesWindow has no header pack; use a simple floating action in a group
        let actions = adw::PreferencesGroup::new();
        page.add(&actions);
        let save_row = adw::ActionRow::builder().title("Save changes").subtitle("Writes unified encrypted settings.json").build();
        save_row.add_suffix(&save_btn);
        save_row.set_activatable_widget(Some(&save_btn));
        actions.add(&save_row);

        let dialog_weak = dialog.downgrade();
        let settings_dir_clone = settings_dir.clone();
        let key_values_rc = Rc::new(RefCell::new(key_values));
        let iface_values_rc = Rc::new(RefCell::new(iface_values));
        save_btn.connect_clicked(move |_| {
            let Some(d) = dialog_weak.upgrade() else { return; };
            let mut existing = load_unified_settings(
                settings_dir_clone.join("settings.json"),
                &settings_dir_clone.join("credentials.json"),
            );
            if !existing.is_object() { existing = serde_json::Value::Object(Default::default()); }
            let obj = existing.as_object_mut().unwrap();
            obj.insert("work_sso_location".into(), sso_row.1.text().to_string().into());
            obj.insert("VPN Update Path".into(), vpn_url_row.1.text().to_string().into());
            let iface = iface_values_rc.borrow().get(iface_row.selected() as usize).cloned().unwrap_or_default();
            obj.insert("vpn_interface".into(), iface.into());
            obj.insert("antifarm_sleep".into(), serde_json::json!(sleep_row.1.value()));
            obj.insert("deviation".into(), serde_json::json!(deviation_row.1.value()));
            obj.insert("headless".into(), headless.1.is_active().into());
            obj.insert("maximize_window".into(), maximize.1.is_active().into());
            obj.insert("incognito".into(), incognito.1.is_active().into());
            obj.insert("mute_audio".into(), mute.1.is_active().into());
            obj.insert("auto_login".into(), auto_login.1.is_active().into());
            let use_gpg = encrypt.1.is_active();
            obj.insert("encrypt_credentials".into(), use_gpg.into());
            let gpg_key = if use_gpg { key_values_rc.borrow().get(gpg_row.selected() as usize).cloned().unwrap_or_default() } else { String::new() };
            obj.insert("gpg_key".into(), gpg_key.into());

            let creds = Credentials { login: login_row.1.text().trim().to_string(), password: pass_row.1.text().to_string() };
            set_credentials_in_settings(&mut existing, &creds);

            if let Err(e) = save_settings(settings_dir_clone.join("settings.json"), &existing) {
                eprintln!("Could not save settings: {}", e);
                let err = gtk4::MessageDialog::builder()
                    .transient_for(&d)
                    .modal(true)
                    .buttons(gtk4::ButtonsType::Ok)
                    .text("Could not save settings")
                    .secondary_text(&e)
                    .build();
                err.present();
                return;
            }
            d.close();
        });

        Rc::new(Self { dialog })
    }

    pub fn present_with_parent(&self, parent: &impl IsA<gtk4::Window>) {
        self.dialog.set_transient_for(Some(parent));
        self.dialog.present();
    }
}

fn get_str<'a>(s: &'a serde_json::Value, key: &str) -> &'a str {
    s.get(key).and_then(|v| v.as_str()).unwrap_or_else(|| DEFAULTS.iter().find(|(k,_)| *k==key).map(|(_,v)| *v).unwrap_or(""))
}
fn get_bool(s: &serde_json::Value, key: &str, default: bool) -> bool { s.get(key).and_then(|v| v.as_bool()).unwrap_or(default) }
fn get_f64(s: &serde_json::Value, key: &str, default: f64) -> f64 { s.get(key).and_then(|v| v.as_f64()).unwrap_or(default) }

fn switch_row(title: &str, subtitle: &str, active: bool) -> (adw::ActionRow, gtk4::Switch) {
    let row = adw::ActionRow::builder().title(title).subtitle(subtitle).build();
    let sw = gtk4::Switch::builder().valign(gtk4::Align::Center).active(active).build();
    row.add_suffix(&sw);
    row.set_activatable_widget(Some(&sw));
    (row, sw)
}

fn spin_row(title: &str, subtitle: &str, low: f64, high: f64, value: f64) -> (adw::ActionRow, gtk4::SpinButton) {
    let row = adw::ActionRow::builder().title(title).subtitle(subtitle).build();
    let adj = gtk4::Adjustment::new(value, low, high, 1.0, 10.0, 0.0);
    let spin = gtk4::SpinButton::builder().adjustment(&adj).valign(gtk4::Align::Center).digits(0).build();
    row.add_suffix(&spin);
    (row, spin)
}

fn entry_row(title: &str, value: &str) -> (adw::ActionRow, gtk4::Entry) {
    let row = adw::ActionRow::builder().title(title).build();
    let entry = gtk4::Entry::builder()
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .width_chars(24)
        .text(value)
        .build();
    row.add_suffix(&entry);
    (row, entry)
}

fn password_entry_row(title: &str, value: &str) -> (adw::ActionRow, gtk4::PasswordEntry) {
    let row = adw::ActionRow::builder().title(title).build();
    let entry = gtk4::PasswordEntry::builder()
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .show_peek_icon(true)
        .text(value)
        .build();
    row.add_suffix(&entry);
    (row, entry)
}

fn list_interfaces() -> Vec<String> {
    let mut names = std::fs::read_dir("/sys/class/net")
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect::<Vec<_>>();
    names.sort();
    names
}

fn read_operstate(iface: &str) -> String {
    std::fs::read_to_string(format!("/sys/class/net/{}/operstate", iface))
        .unwrap_or_else(|_| "unknown".into())
        .trim()
        .to_string()
}

fn interface_name_from_path(path: &str) -> String {
    // /sys/class/net/vpn0/operstate -> vpn0
    let p = std::path::Path::new(path);
    p.parent().and_then(|p| p.file_name()).and_then(|s| s.to_str()).unwrap_or(path).to_string()
}
