use gtk4::prelude::*;
use gtk4::{self as gtk, Orientation};

use super::key_dialog::label;
use crate::web::{self, Login};

/// Shows where the web interface runs and how to log in, or why it does not run.
pub fn open(parent: &gtk::ApplicationWindow, running: &Result<(), String>) {
    let content = gtk::Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .margin_top(18)
        .margin_bottom(18)
        .margin_start(18)
        .margin_end(18)
        .build();
    match running.clone().and_then(|()| Login::load()) {
        Ok(login) => {
            let url = web::url();
            let link = label("");
            link.set_markup(&format!("<a href=\"{url}\">{url}</a>"));
            content.append(&label("Diktovat můžete i z prohlížeče na jiném počítači nebo telefonu."));
            for (name, value) in [("Adresa", link), ("Jméno", label(&login.name)), ("Heslo", label(&login.password))] {
                let name = label(name);
                name.add_css_class("dim-label");
                name.set_width_chars(7);
                value.set_selectable(true);
                let row = gtk::Box::new(Orientation::Horizontal, 6);
                row.append(&name);
                row.append(&value);
                content.append(&row);
            }
            let note = label(
                "Prohlížeč poprvé varuje před neznámým certifikátem, Dictator si ho vyrobil sám. \
                 Jméno a heslo změníte ve webovém rozhraní v nastavení.",
            );
            note.add_css_class("dim-label");
            content.append(&note);
        }
        Err(e) => {
            let error = label(&format!("Webové rozhraní neběží: {e}"));
            error.add_css_class("error");
            content.append(&error);
        }
    }
    gtk::Window::builder()
        .title("Webové rozhraní")
        .transient_for(parent)
        .modal(true)
        .default_width(460)
        .resizable(false)
        .child(&content)
        .build()
        .present();
}
