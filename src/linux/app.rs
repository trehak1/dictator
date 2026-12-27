use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use gtk4::{gio, glib};

use super::paste::Paster;
use super::recorder::Recorder;
use super::shortcut;
use super::tray::{Tray, TrayState};
use super::window::{Status, Window};
use crate::api_key;
use crate::store::{Entry, Store};
use crate::{transcribe, web};

#[derive(Clone, Debug)]
pub enum Command {
    Toggle,
    Record,
    Stop,
    Discard,
    Dictate,
    ShowWindow(Option<String>),
    ApiKey(Option<String>),
    Web,
    /// The web interface added, transcribed or deleted the recording.
    Changed(String),
    Retranscribe(String),
    Delete(String),
    Quit,
}

struct Active {
    recorder: Recorder,
    entry: Entry,
    paste: bool,
    started: Instant,
}

pub struct Controller {
    app: gtk4::Application,
    _hold: gio::ApplicationHoldGuard,
    store: Store,
    window: Window,
    tray: Option<ksni::blocking::Handle<Tray>>,
    tray_state: Cell<TrayState>,
    paster: RefCell<Result<Paster, String>>,
    active: RefCell<Option<Active>>,
    pending: Cell<usize>,
    web: Result<(), String>,
}

impl Controller {
    pub fn new(app: &gtk4::Application) -> Rc<Controller> {
        shortcut::ensure();
        let (commands, receiver) = async_channel::unbounded();
        let store = Store::open().expect("cannot create the data directory");
        let tray = Tray::spawn(commands.clone())
            .inspect_err(|e| eprintln!("dictator: tray: {e}"))
            .ok();
        let paster = Paster::new().inspect_err(|e| eprintln!("dictator: {e}"));
        let changes = commands.clone();
        let web = web::start(move |id| {
            let _ = changes.try_send(Command::Changed(id));
        })
        .map(drop)
        .inspect_err(|e| eprintln!("dictator: web: {e}"));
        let window = Window::new(app, commands, &store.entries());
        let controller = Rc::new(Controller {
            app: app.clone(),
            _hold: app.hold(),
            store,
            window,
            tray,
            tray_state: Cell::new(TrayState::Idle),
            paster: RefCell::new(paster),
            active: RefCell::new(None),
            pending: Cell::new(0),
            web,
        });
        let weak = Rc::downgrade(&controller);
        glib::spawn_future_local(async move {
            while let Ok(command) = receiver.recv().await {
                let Some(controller) = weak.upgrade() else { break };
                controller.handle(command);
            }
        });
        if api_key::find().is_none() {
            controller.ask_for_key(None);
        }
        controller
    }

    pub fn handle(self: &Rc<Self>, command: Command) {
        let recording = self.active.borrow().is_some();
        match command {
            Command::Toggle if recording => self.stop(false),
            Command::Toggle | Command::Record if !recording => self.record(false),
            Command::Dictate if recording => self.stop(true),
            Command::Dictate => self.record(true),
            Command::Stop => self.stop(false),
            Command::Discard => self.discard(),
            Command::ShowWindow(token) => self.window.present(token),
            Command::ApiKey(token) => self.ask_for_key(token),
            Command::Web => {
                self.window.present(None);
                self.window.show_web(&self.web);
            }
            Command::Changed(id) => self.window.sync(&self.store.entry(&id)),
            Command::Retranscribe(id) => {
                let entry = self.store.entry(&id);
                glib::spawn_future_local(self.clone().transcribe(entry, false));
            }
            Command::Delete(id) => {
                self.store.delete(&id);
                self.window.remove(&id);
            }
            Command::Quit => {
                self.discard();
                self.app.quit();
            }
            Command::Toggle | Command::Record => {}
        }
        self.refresh();
    }

    fn record(self: &Rc<Self>, paste: bool) {
        let entry = self.store.create();
        match Recorder::start(&entry.audio) {
            Ok(recorder) => {
                let started = Instant::now();
                *self.active.borrow_mut() = Some(Active {
                    recorder,
                    entry,
                    paste,
                    started,
                });
                let weak = Rc::downgrade(self);
                glib::timeout_add_local(Duration::from_millis(250), move || tick(&weak, started));
            }
            Err(e) => self.notify(&format!("Nahrávání nejde spustit: {e}")),
        }
    }

    fn stop(self: &Rc<Self>, paste: bool) {
        let Some(active) = self.active.borrow_mut().take() else { return };
        let paste = paste || active.paste;
        let entry = active.entry;
        let recorder = active.recorder;
        self.window.add(&entry);
        let controller = self.clone();
        glib::spawn_future_local(async move {
            match gio::spawn_blocking(move || recorder.stop()).await {
                Ok(Ok(())) => controller.transcribe(entry, paste).await,
                Ok(Err(e)) => controller.fail(&entry, &e.to_string(), paste),
                Err(_) => controller.fail(&entry, "pw-record nejde zastavit", paste),
            }
        });
    }

    fn discard(&self) {
        if let Some(active) = self.active.borrow_mut().take() {
            active.recorder.discard();
        }
    }

    async fn transcribe(self: Rc<Self>, entry: Entry, paste: bool) {
        if api_key::find().is_none() {
            self.fail(&entry, "chybí OpenAI API klíč", paste);
            self.ask_for_key(None);
            return;
        }
        self.window.set_transcribing(&entry.id);
        self.pending.set(self.pending.get() + 1);
        self.refresh();
        let audio = entry.audio.clone();
        let result = gio::spawn_blocking(move || transcribe::transcribe(&audio))
            .await
            .unwrap_or_else(|_| Err("přepis spadl".to_owned()));
        self.pending.set(self.pending.get() - 1);
        self.refresh();
        match result {
            Ok(text) => {
                if let Err(e) = self.store.save_transcript(&entry.id, &text) {
                    self.notify(&format!("Přepis nejde uložit: {e}"));
                }
                self.window.set_text(&entry.id, &text);
                if paste && !text.is_empty() {
                    self.paste(&text).await;
                }
            }
            Err(e) => self.fail(&entry, &e, paste),
        }
    }

    async fn paste(&self, text: &str) {
        if let Err(e) = self.paster.borrow_mut().as_mut().map_err(|e| e.clone()).and_then(|p| p.copy(text)) {
            self.notify(&format!("Text nejde vložit: {e}"));
            return;
        }
        glib::timeout_future(Duration::from_millis(150)).await;
        if let Err(e) = self.paster.borrow_mut().as_mut().map_err(|e| e.clone()).and_then(Paster::paste) {
            self.notify(&format!("Text je ve schránce, ale nejde vložit: {e}"));
        }
    }

    fn ask_for_key(&self, token: Option<String>) {
        self.window.present(token);
        self.window.ask_for_key();
    }

    fn fail(&self, entry: &Entry, error: &str, paste: bool) {
        self.window.set_error(&entry.id, error);
        if paste || !self.window.is_visible() {
            self.notify(&format!("Přepis selhal: {error}"));
        }
    }

    fn notify(&self, message: &str) {
        eprintln!("dictator: {message}");
        let notification = gio::Notification::new("Dictator");
        notification.set_body(Some(message));
        self.app.send_notification(None, &notification);
    }

    fn refresh(&self) {
        let recording = self.active.borrow().as_ref().map(|active| active.started.elapsed());
        let pending = self.pending.get();
        self.window.set_status(&Status { recording, pending });
        let state = match (recording, pending) {
            (Some(_), _) => TrayState::Recording,
            (None, 0) => TrayState::Idle,
            (None, _) => TrayState::Transcribing,
        };
        if self.tray_state.replace(state) != state
            && let Some(tray) = &self.tray
        {
            tray.update(|tray| tray.state = state);
        }
    }
}

fn tick(controller: &Weak<Controller>, started: Instant) -> glib::ControlFlow {
    match controller.upgrade() {
        Some(controller) if controller.active.borrow().as_ref().is_some_and(|active| active.started == started) => {
            controller.refresh();
            glib::ControlFlow::Continue
        }
        _ => glib::ControlFlow::Break,
    }
}
