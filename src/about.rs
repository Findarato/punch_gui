//! About dialog.
//! Port of src/about.py — uses gtk4::AboutDialog.

use gtk4::prelude::*;

pub fn show_about(parent: &impl IsA<gtk4::Window>) {
    let dialog = gtk4::AboutDialog::builder()
        .version(env!("CARGO_PKG_VERSION"))
        .copyright("© 2026 Joseph Harry")
        .license_type(gtk4::License::Gpl20)
        .comments("A desktop punch-in/out tool that automates logging in to your organisation's timekeeping portal.")
        .website("https://github.com/josephharry/punch-tracker")
        .build();
    dialog.set_transient_for(Some(parent));
    dialog.present();
}
