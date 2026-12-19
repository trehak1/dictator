use gtk4::prelude::*;
use gtk4::{self as gtk, Orientation, gio, glib};

use crate::api_key::{self, Source};
use crate::transcribe;

pub fn open(parent: &gtk::ApplicationWindow) -> gtk::Window {
    let dialog = gtk::Window::builder()
        .title("OpenAI API klíč")
        .transient_for(parent)
        .modal(true)
        .default_width(460)
        .resizable(false)
        .build();
    let intro = label(
        "Dictator posílá nahrávky k přepisu do OpenAI. Klíč vytvoříte na \
         <a href=\"https://platform.openai.com/api-keys\">platform.openai.com/api-keys</a>.",
    );
    intro.set_use_markup(true);
    let entry = gtk::PasswordEntry::builder()
        .show_peek_icon(true)
        .placeholder_text("sk-…")
        .activates_default(true)
        .build();
    let status = label("");
    show(&status, current(), false);
    let note = label("Klíč se uloží do ~/.config/dictator/openai-api-key a číst ho můžete jen vy.");
    note.add_css_class("dim-label");

    let remove = gtk::Button::with_label("Smazat uložený");
    remove.add_css_class("destructive-action");
    remove.set_visible(api_key::is_saved());
    let cancel = gtk::Button::with_label("Zrušit");
    let save = gtk::Button::with_label("Uložit");
    save.add_css_class("suggested-action");
    let actions = gtk::Box::new(Orientation::Horizontal, 8);
    actions.append(&cancel);
    actions.append(&save);
    let buttons = gtk::CenterBox::new();
    buttons.set_margin_top(6);
    buttons.set_start_widget(Some(&remove));
    buttons.set_end_widget(Some(&actions));

    let content = gtk::Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .margin_top(18)
        .margin_bottom(18)
        .margin_start(18)
        .margin_end(18)
        .build();
    content.append(&intro);
    content.append(&entry);
    content.append(&status);
    content.append(&note);
    content.append(&buttons);
    dialog.set_child(Some(&content));
    dialog.set_default_widget(Some(&save));

    cancel.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        move |_| dialog.close()
    ));
    remove.connect_clicked(glib::clone!(
        #[weak]
        status,
        move |remove| match api_key::remove() {
            Ok(()) => {
                remove.set_visible(false);
                show(&status, current(), false);
            }
            Err(e) => show(&status, &format!("Klíč nejde smazat: {e}"), true),
        }
    ));
    save.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        entry,
        #[weak]
        status,
        move |save| {
            let key = entry.text().trim().to_owned();
            if key.is_empty() {
                show(&status, "Nejdřív klíč vložte.", true);
                return;
            }
            save.set_sensitive(false);
            entry.set_sensitive(false);
            show(&status, "Ověřuji klíč…", false);
            let save = save.clone();
            glib::spawn_future_local(async move {
                let checked = {
                    let key = key.clone();
                    gio::spawn_blocking(move || transcribe::check_key(&key))
                        .await
                        .unwrap_or_else(|_| Err("ověření spadlo".to_owned()))
                };
                let result = match checked {
                    Ok(()) => api_key::save(&key).map_err(|e| format!("Klíč nejde uložit: {e}")),
                    Err(e) => Err(format!("Klíč nefunguje: {e}")),
                };
                match result {
                    Ok(()) => dialog.close(),
                    Err(e) => {
                        show(&status, &e, true);
                        save.set_sensitive(true);
                        entry.set_sensitive(true);
                        entry.grab_focus();
                    }
                }
            });
        }
    ));

    dialog.present();
    entry.grab_focus();
    dialog
}

fn current() -> &'static str {
    match api_key::find().map(|(_, source)| source) {
        Some(Source::Saved) => "Teď se používá uložený klíč.",
        Some(Source::Environment) => "Teď se používá klíč z proměnné OPENAI_API_KEY.",
        Some(Source::Bashrc) => "Teď se používá klíč z ~/.bashrc.",
        None => "Klíč zatím chybí.",
    }
}

fn label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_wrap(true);
    label.set_xalign(0.0);
    label
}

fn show(status: &gtk::Label, text: &str, error: bool) {
    status.set_text(text);
    status.set_css_classes(if error { &["error"] } else { &["dim-label"] });
}
