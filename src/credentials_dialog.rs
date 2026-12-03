//! Sign-in credentials dialog with optional GPG encryption.
//! Port of src/credentials_dialog.py — composition over inheritance.

use crate::config::{base_dir, get_credentials, load_settings, save_credentials, save_settings, Credentials};
use crate::gpg;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct CredentialsDialog {
    pub dialog: gtk4::Dialog,
    _login_entry: Rc<RefCell<Option<gtk4::Entry>>>,
    _password_entry: Rc<RefCell<Option<gtk4::Entry>>>,
    _encrypt_switch: Rc<RefCell<Option<gtk4::Switch>>>,
    _gpg_dropdown: Rc<RefCell<Option<gtk4::DropDown>>>,
    _gpg_keys: Rc<RefCell<Vec<(String, String)>>>,
}

impl CredentialsDialog {
    pub fn new() -> Rc<Self> {
        let dialog = gtk4::Dialog::builder().title("Sign-in Credentials").build();
        dialog.set_default_size(580, 450);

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

        let save_btn = gtk4::Button::with_label("Save");
        save_btn.add_css_class("suggested-action");
        header_bar.pack_end(&save_btn);

        // Scrollable content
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

        // Load settings + current credentials
        let settings_dir = base_dir();
        let settings_path = settings_dir.join("settings.json");
        let creds_path = settings_dir.join("credentials.json");
        let settings = load_settings(&settings_path);
        let creds: Credentials = get_credentials(&settings, &creds_path);

        // Credentials group
        let creds_group = group_frame(&main_box, "Credentials");

        let login_entry = entry_row(&creds_group, "Username", &creds.login);
        let password_entry = password_entry_row(&creds_group, "Password", &creds.password);

        // Encryption group
        let enc_group = group_frame(&main_box, "Encryption");
        let enc_desc = gtk4::Label::builder()
            .label("When enabled, settings.json and credentials.json are GPG-encrypted on disk using the same key.")
            .halign(gtk4::Align::Start)
            .wrap(true)
            .hexpand(true)
            .build();
        enc_desc.add_css_class("caption");
        enc_group.append(&enc_desc);

        let encrypt_switch = gtk4::Switch::new();
        let encrypt_active = settings
            .get("encrypt_credentials")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        encrypt_switch.set_active(encrypt_active);
        let enc_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .valign(gtk4::Align::Center)
            .build();
        let enc_label = gtk4::Label::builder()
            .label("Encrypt files")
            .halign(gtk4::Align::Start)
            .hexpand(true)
            .build();
        enc_row.append(&enc_label);
        let enc_sub = gtk4::Label::builder()
            .label("Use a GPG key to encrypt settings and credentials")
            .halign(gtk4::Align::Start)
            .build();
        enc_sub.add_css_class("caption");
        enc_row.append(&enc_sub);
        enc_row.append(&encrypt_switch);
        enc_group.append(&enc_row);

        // GPG key selector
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
        let dropdown = gtk4::DropDown::builder().model(&string_list).hexpand(true).build();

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
        enc_group.append(&gpg_row);

        let encrypt_creds = settings
            .get("encrypt_credentials")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        gpg_row.set_visible(encrypt_creds);

        let login_entry_rc = Rc::new(RefCell::new(Some(login_entry)));
        let password_entry_rc = Rc::new(RefCell::new(Some(password_entry)));
        let encrypt_switch_rc = Rc::new(RefCell::new(Some(encrypt_switch)));
        let gpg_dropdown_rc = Rc::new(RefCell::new(Some(dropdown)));
        let gpg_keys_rc = Rc::new(RefCell::new(keys));

        // Save button handler
        let settings_dir_clone = settings_dir.clone();
        let login_entry_clone = login_entry_rc.clone();
        let password_entry_clone = password_entry_rc.clone();
        let encrypt_switch_clone = encrypt_switch_rc.clone();
        let gpg_dropdown_clone = gpg_dropdown_rc.clone();
        let gpg_keys_clone = gpg_keys_rc.clone();
        let dialog_weak_save = dialog.downgrade();
        save_btn.connect_clicked(move |_| {
            let login = login_entry_clone
                .borrow()
                .as_ref()
                .map(|r| r.text().to_string())
                .unwrap_or_default()
                .trim()
                .to_string();
            let password = password_entry_clone
                .borrow()
                .as_ref()
                .map(|r| r.text().to_string())
                .unwrap_or_default();
            let use_gpg = encrypt_switch_clone
                .borrow()
                .as_ref()
                .map(|s| s.is_active())
                .unwrap_or(false);

            let gpg_key = if use_gpg {
                let keys = gpg_keys_clone.borrow();
                if let Some(dropdown) = gpg_dropdown_clone.borrow().as_ref() {
                    let idx = dropdown.selected() as usize;
                    if idx < keys.len() {
                        keys[idx].0.clone()
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                }
            } else {
                String::new()
            };

            // Save settings (encryption config applies to settings and credentials)
            let settings_path = settings_dir_clone.join("settings.json");
            let mut settings = load_settings(&settings_path);
            if let Some(obj) = settings.as_object_mut() {
                obj.insert("encrypt_credentials".to_string(), use_gpg.into());
                obj.insert("gpg_key".to_string(), gpg_key.clone().into());
            }
            if let Err(e) = save_settings(&settings_path, &settings) {
                eprintln!("Could not save settings: {}", e);
                if let Some(d) = dialog_weak_save.upgrade() {
                    show_error(&d, &format!("Could not save settings: {}", e));
                }
                return;
            }

            // Save credentials using same encryption config
            let creds_path = settings_dir_clone.join("credentials.json");
            let creds = Credentials { login, password };
            match save_credentials(&creds_path, &settings, &creds) {
                Ok(()) => {
                    if let Some(d) = dialog_weak_save.upgrade() {
                        d.close();
                    }
                }
                Err(e) => {
                    if let Some(d) = dialog_weak_save.upgrade() {
                        show_error(&d, &format!("Could not save credentials: {}", e));
                    }
                }
            }
        });

        Rc::new(Self {
            dialog,
            _login_entry: login_entry_rc,
            _password_entry: password_entry_rc,
            _encrypt_switch: encrypt_switch_rc,
            _gpg_dropdown: gpg_dropdown_rc,
            _gpg_keys: gpg_keys_rc,
        })
    }

    pub fn present_with_parent(&self, parent: &impl IsA<gtk4::Window>) {
        self.dialog.set_transient_for(Some(parent));
        self.dialog.present();
    }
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

fn password_entry_row(parent: &gtk4::Box, title: &str, text: &str) -> gtk4::Entry {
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
        .visibility(false)
        .hexpand(true)
        .build();
    row.append(&entry);
    entry
}

fn show_error(parent: &gtk4::Dialog, message: &str) {
    let msg = gtk4::MessageDialog::builder()
        .transient_for(parent)
        .modal(true)
        .message_type(gtk4::MessageType::Error)
        .title("Could not save credentials")
        .text(message)
        .build();
    msg.add_button("OK", gtk4::ResponseType::Ok);
    msg.set_default_response(gtk4::ResponseType::Ok);
    msg.connect_response(move |d, _| {
        d.close();
    });
    msg.present();
}
