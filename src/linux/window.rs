use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use async_channel::Sender;
use gtk4::prelude::*;
use gtk4::{self as gtk, Orientation, PolicyType, glib, pango};

use super::app::Command;
use super::{key_dialog, web_dialog};
use crate::store::Entry;

pub struct Status {
    pub recording: Option<Duration>,
    pub pending: usize,
}

struct Row {
    row: gtk::ListBoxRow,
    text: gtk::Label,
    copy: gtk::Button,
}

pub struct Window {
    window: gtk::ApplicationWindow,
    record: gtk::Button,
    discard: gtk::Button,
    status: gtk::Label,
    list: gtk::ListBox,
    rows: RefCell<HashMap<String, Row>>,
    key_dialog: RefCell<glib::WeakRef<gtk::Window>>,
    commands: Sender<Command>,
}

impl Window {
    pub fn new(app: &gtk::Application, commands: Sender<Command>, entries: &[Entry]) -> Window {
        gtk::Window::set_default_icon_name(super::APP_ID);
        let record = gtk::Button::with_label("Nahrávat");
        record.add_css_class("suggested-action");
        let discard = gtk::Button::with_label("Zahodit");
        discard.add_css_class("destructive-action");
        discard.set_visible(false);
        let status = gtk::Label::new(None);
        let key = icon_button("dialog-password-symbolic", "OpenAI API klíč");
        let header = gtk::HeaderBar::new();
        header.pack_start(&record);
        header.pack_start(&discard);
        header.pack_end(&key);
        header.pack_end(&status);

        let placeholder = gtk::Label::new(Some("Zatím žádné nahrávky"));
        placeholder.add_css_class("dim-label");
        placeholder.set_margin_top(48);
        placeholder.set_margin_bottom(48);
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.set_placeholder(Some(&placeholder));
        list.set_show_separators(true);
        list.add_css_class("rich-list");
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();

        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Dictator")
            .default_width(600)
            .default_height(680)
            .hide_on_close(true)
            .child(&scroller)
            .build();
        window.set_titlebar(Some(&header));

        on_click(&record, &commands, Command::Toggle);
        on_click(&discard, &commands, Command::Discard);
        on_click(&key, &commands, Command::ApiKey(None));

        let window = Window {
            window,
            record,
            discard,
            status,
            list,
            rows: RefCell::default(),
            key_dialog: RefCell::default(),
            commands,
        };
        for entry in entries {
            window.insert(entry, false);
            window.show_transcript(entry);
        }
        window
    }

    pub fn present(&self, token: Option<String>) {
        if let Some(token) = token {
            self.window.set_startup_id(&token);
        }
        self.window.present();
    }

    pub fn ask_for_key(&self) {
        if let Some(dialog) = self.key_dialog.borrow().upgrade() {
            dialog.present();
            return;
        }
        self.key_dialog.replace(key_dialog::open(&self.window).downgrade());
    }

    pub fn show_web(&self, running: &Result<(), String>) {
        web_dialog::open(&self.window, running);
    }

    pub fn is_visible(&self) -> bool {
        self.window.is_visible()
    }

    pub fn set_status(&self, status: &Status) {
        let recording = status.recording.is_some();
        let text = match status.recording {
            Some(elapsed) => {
                let seconds = elapsed.as_secs();
                format!("● {}:{:02}", seconds / 60, seconds % 60)
            }
            None if status.pending > 0 => "Přepisuji…".to_owned(),
            None => String::new(),
        };
        self.status.set_text(&text);
        if recording {
            self.status.add_css_class("error");
        } else {
            self.status.remove_css_class("error");
        }
        self.record.set_label(if recording { "Stop a přepsat" } else { "Nahrávat" });
        self.discard.set_visible(recording);
    }

    pub fn add(&self, entry: &Entry) {
        self.insert(entry, true);
    }

    pub fn remove(&self, id: &str) {
        if let Some(row) = self.rows.borrow_mut().remove(id) {
            self.list.remove(&row.row);
        }
    }

    /// Catches up with a recording that the web interface added, transcribed or deleted.
    pub fn sync(&self, entry: &Entry) {
        if !entry.audio.exists() {
            self.remove(&entry.id);
            return;
        }
        if !self.rows.borrow().contains_key(&entry.id) {
            self.insert(entry, true);
        }
        self.show_transcript(entry);
    }

    fn show_transcript(&self, entry: &Entry) {
        match &entry.transcript {
            Some(text) => self.set_text(&entry.id, text),
            None => self.show(&entry.id, "Bez přepisu", Some("dim-label"), false),
        }
    }

    pub fn set_transcribing(&self, id: &str) {
        self.show(id, "Přepisuji…", Some("dim-label"), false);
    }

    pub fn set_text(&self, id: &str, text: &str) {
        if text.is_empty() {
            self.show(id, "Nic nezaznělo", Some("dim-label"), false);
        } else {
            self.show(id, text, None, true);
        }
    }

    pub fn set_error(&self, id: &str, error: &str) {
        self.show(id, &format!("Chyba: {error}"), Some("error"), false);
    }

    fn show(&self, id: &str, text: &str, class: Option<&str>, copyable: bool) {
        if let Some(row) = self.rows.borrow().get(id) {
            row.text.set_text(text);
            row.text.set_css_classes(class.as_slice());
            row.copy.set_sensitive(copyable);
        }
    }

    fn insert(&self, entry: &Entry, first: bool) {
        let title = gtk::Label::new(Some(&entry.title()));
        title.add_css_class("heading");
        title.set_hexpand(true);
        title.set_xalign(0.0);
        let play = icon_button("media-playback-start-symbolic", "Přehrát");
        let copy = icon_button("edit-copy-symbolic", "Kopírovat text");
        let retry = icon_button("view-refresh-symbolic", "Přepsat znovu");
        let delete = icon_button("user-trash-symbolic", "Smazat");
        let header = gtk::Box::new(Orientation::Horizontal, 4);
        header.append(&title);
        for button in [&play, &copy, &retry, &delete] {
            header.append(button);
        }

        let text = gtk::Label::new(None);
        text.set_wrap(true);
        text.set_wrap_mode(pango::WrapMode::WordChar);
        text.set_xalign(0.0);
        text.set_selectable(true);

        let content = gtk::Box::new(Orientation::Vertical, 2);
        content.set_margin_top(6);
        content.set_margin_bottom(6);
        content.set_margin_start(6);
        content.set_margin_end(6);
        content.append(&header);
        content.append(&text);
        let row = gtk::ListBoxRow::builder().activatable(false).child(&content).build();

        let audio = entry.audio.clone();
        play.connect_clicked(glib::clone!(
            #[weak]
            content,
            #[weak]
            header,
            move |play| {
                let media = gtk::MediaFile::for_filename(&audio);
                let controls = gtk::MediaControls::new(Some(&media));
                controls.set_hexpand(true);
                content.insert_child_after(&controls, Some(&header));
                play.set_visible(false);
                media.play();
            }
        ));
        copy.connect_clicked(glib::clone!(
            #[weak]
            text,
            move |copy| copy.clipboard().set_text(&text.text())
        ));
        on_click(&retry, &self.commands, Command::Retranscribe(entry.id.clone()));
        on_click(&delete, &self.commands, Command::Delete(entry.id.clone()));

        if first {
            self.list.prepend(&row);
        } else {
            self.list.append(&row);
        }
        self.rows.borrow_mut().insert(entry.id.clone(), Row { row, text, copy });
    }
}

fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon);
    button.set_tooltip_text(Some(tooltip));
    button.add_css_class("flat");
    button
}

fn on_click(button: &gtk::Button, commands: &Sender<Command>, command: Command) {
    let commands = commands.clone();
    button.connect_clicked(move |_| {
        let _ = commands.try_send(command.clone());
    });
}
