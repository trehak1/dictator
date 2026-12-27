use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::thread;
use std::time::Instant;

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSWorkspace};
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer, NSURL};

use super::Actions;
use super::hotkey::Hotkey;
use super::key_dialog::KeyDialog;
use super::recorder::{self, Permission, Recorder};
use super::tray::{Tray, TrayState};
use super::window::{Status, Window};
use super::{hotkey, login, notification, paste, web_dialog};
use crate::api_key;
use crate::store::{Entry, Store};
use crate::{transcribe, web};

const KEYS_PAGE: &str = "https://platform.openai.com/api-keys";
const MICROPHONE_DENIED: &str =
    "Dictator nemá přístup k mikrofonu, povolte ho v Nastavení systému → Soukromí a zabezpečení → Mikrofon";

#[derive(Clone, Debug)]
pub enum Command {
    Toggle,
    Record,
    Stop,
    Discard,
    Dictate,
    ShowWindow,
    ApiKey,
    Web,
    /// The web interface added, transcribed or deleted the recording.
    Changed(String),
    Play(String),
    PlaybackFinished,
    Copy(String),
    Retranscribe(String),
    Delete(String),
    SaveKey,
    RemoveKey,
    CloseKeyDialog,
    OpenKeysPage,
    Quit,
}

struct Active {
    recorder: Recorder,
    entry: Entry,
    paste: bool,
    started: Instant,
    timer: Retained<NSTimer>,
}

pub struct Controller {
    mtm: MainThreadMarker,
    store: Store,
    window: Window,
    key_dialog: KeyDialog,
    tray: Tray,
    _hotkey: Option<Hotkey>,
    active: RefCell<Option<Active>>,
    pending: Cell<usize>,
    web: Result<(), String>,
}

thread_local! {
    static CONTROLLER: OnceCell<Rc<Controller>> = const { OnceCell::new() };
}

pub fn start(mtm: MainThreadMarker, actions: &Actions, show_window: bool) {
    login::ensure();
    let store = Store::open().expect("cannot create the data directory");
    let hotkey = hotkey::register().inspect_err(|e| eprintln!("dictator: ⌃⌥R: {e}")).ok();
    let web = web::start(|id| send(Command::Changed(id)))
        .map(drop)
        .inspect_err(|e| eprintln!("dictator: web: {e}"));
    let controller = Rc::new(Controller {
        mtm,
        window: Window::new(mtm, actions, &store.entries()),
        key_dialog: KeyDialog::new(mtm, actions),
        tray: Tray::new(mtm, actions),
        store,
        _hotkey: hotkey,
        active: RefCell::new(None),
        pending: Cell::new(0),
        web,
    });
    CONTROLLER.with(|cell| cell.set(controller.clone())).ok();
    if api_key::find().is_none() {
        controller.ask_for_key();
    } else if show_window {
        controller.window.present();
    }
}

/// Handles the command on the main thread once the current event is done.
pub fn send(command: Command) {
    on_main(move |controller| controller.handle(command));
}

/// Throws away a recording in progress, for when Dictator is quitting.
pub fn discard_now() {
    if let Some(controller) = current() {
        controller.discard();
    }
}

fn on_main(work: impl FnOnce(&Rc<Controller>) + Send + 'static) {
    DispatchQueue::main().exec_async(move || {
        if let Some(controller) = current() {
            work(&controller);
        }
    });
}

fn current() -> Option<Rc<Controller>> {
    CONTROLLER.with(|cell| cell.get().cloned())
}

impl Controller {
    fn handle(&self, command: Command) {
        let recording = self.active.borrow().is_some();
        match command {
            Command::Toggle if recording => self.stop(false),
            Command::Toggle | Command::Record if !recording => self.record(false),
            Command::Dictate if recording => self.stop(true),
            Command::Dictate => self.record(true),
            Command::Stop => self.stop(false),
            Command::Discard => self.discard(),
            Command::ShowWindow => self.window.present(),
            Command::ApiKey => self.ask_for_key(),
            Command::Web => {
                self.window.present();
                web_dialog::open(self.mtm, self.window.ns_window(), &self.web);
            }
            Command::Changed(id) => self.window.sync(&self.store.entry(&id)),
            Command::Play(id) => self.window.play(&id),
            Command::PlaybackFinished => self.window.playback_finished(),
            Command::Copy(id) => {
                if let Some(text) = self.window.text(&id) {
                    paste::copy(&text);
                }
            }
            Command::Retranscribe(id) => {
                let entry = self.store.entry(&id);
                self.transcribe(entry, false);
            }
            Command::Delete(id) => {
                self.store.delete(&id);
                self.window.remove(&id);
            }
            Command::SaveKey => self.save_key(),
            Command::RemoveKey => match api_key::remove() {
                Ok(()) => self.key_dialog.refresh(),
                Err(e) => self.key_dialog.show(&format!("Klíč nejde smazat: {e}"), true),
            },
            Command::CloseKeyDialog => self.key_dialog.close(),
            Command::OpenKeysPage => {
                if let Some(url) = NSURL::URLWithString(&NSString::from_str(KEYS_PAGE)) {
                    NSWorkspace::sharedWorkspace().openURL(&url);
                }
            }
            Command::Quit => NSApplication::sharedApplication(self.mtm).terminate(None),
            Command::Toggle | Command::Record => {}
        }
        self.refresh();
    }

    fn record(&self, paste: bool) {
        match recorder::permission() {
            Permission::Granted => {}
            Permission::Undetermined => {
                recorder::request_permission(move |granted| {
                    if granted {
                        send(if paste { Command::Dictate } else { Command::Record });
                    } else {
                        notification::send(MICROPHONE_DENIED);
                    }
                });
                return;
            }
            Permission::Denied => {
                self.notify(MICROPHONE_DENIED);
                return;
            }
        }
        let entry = self.store.create();
        match Recorder::start(&entry.audio) {
            Ok(recorder) => {
                let block = RcBlock::new(|_timer| {
                    if let Some(controller) = current() {
                        controller.refresh();
                    }
                });
                let timer = unsafe { NSTimer::timerWithTimeInterval_repeats_block(0.25, true, &block) };
                unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
                *self.active.borrow_mut() = Some(Active {
                    recorder,
                    entry,
                    paste,
                    started: Instant::now(),
                    timer,
                });
            }
            Err(e) => self.notify(&format!("Nahrávání nejde spustit: {e}")),
        }
    }

    fn stop(&self, paste: bool) {
        let Some(active) = self.active.borrow_mut().take() else {
            return;
        };
        active.timer.invalidate();
        let paste = paste || active.paste;
        let entry = active.entry;
        let stopped = active.recorder.stop();
        self.window.add(&entry);
        match stopped {
            Ok(()) => self.transcribe(entry, paste),
            Err(e) => self.fail(&entry, &e, paste),
        }
    }

    fn discard(&self) {
        if let Some(active) = self.active.borrow_mut().take() {
            active.timer.invalidate();
            active.recorder.discard();
        }
    }

    fn transcribe(&self, entry: Entry, paste: bool) {
        if api_key::find().is_none() {
            self.fail(&entry, "chybí OpenAI API klíč", paste);
            self.ask_for_key();
            return;
        }
        self.window.set_transcribing(&entry.id);
        self.pending.set(self.pending.get() + 1);
        thread::spawn(move || {
            let result = transcribe::transcribe(&entry.audio);
            on_main(move |controller| controller.transcribed(&entry, paste, result));
        });
    }

    fn transcribed(&self, entry: &Entry, paste: bool, result: Result<String, String>) {
        self.pending.set(self.pending.get() - 1);
        match result {
            Ok(text) => {
                if let Err(e) = self.store.save_transcript(&entry.id, &text) {
                    self.notify(&format!("Přepis nejde uložit: {e}"));
                }
                self.window.set_text(&entry.id, &text);
                if paste && !text.is_empty() {
                    paste::copy(&text);
                    if let Err(e) = paste::paste() {
                        self.notify(&format!("Text je ve schránce, ale nejde vložit: {e}"));
                    }
                }
            }
            Err(e) => self.fail(entry, &e, paste),
        }
        self.refresh();
    }

    fn ask_for_key(&self) {
        self.window.present();
        self.key_dialog.open(self.window.ns_window());
    }

    fn save_key(&self) {
        let key = self.key_dialog.key();
        if key.is_empty() {
            self.key_dialog.show("Nejdřív klíč vložte.", true);
            return;
        }
        self.key_dialog.set_busy(true);
        self.key_dialog.show("Ověřuji klíč…", false);
        thread::spawn(move || {
            let result = match transcribe::check_key(&key) {
                Ok(()) => api_key::save(&key).map_err(|e| format!("Klíč nejde uložit: {e}")),
                Err(e) => Err(format!("Klíč nefunguje: {e}")),
            };
            on_main(move |controller| match result {
                Ok(()) => controller.key_dialog.close(),
                Err(e) => {
                    controller.key_dialog.set_busy(false);
                    controller.key_dialog.show(&e, true);
                }
            });
        });
    }

    fn fail(&self, entry: &Entry, error: &str, paste: bool) {
        self.window.set_error(&entry.id, error);
        if paste || !self.window.is_visible() {
            self.notify(&format!("Přepis selhal: {error}"));
        }
    }

    fn notify(&self, message: &str) {
        notification::send(message);
    }

    fn refresh(&self) {
        let recording = self.active.borrow().as_ref().map(|active| active.started.elapsed());
        let pending = self.pending.get();
        self.window.set_status(&Status { recording, pending });
        self.tray.set_state(match (recording, pending) {
            (Some(_), _) => TrayState::Recording,
            (None, 0) => TrayState::Idle,
            (None, _) => TrayState::Transcribing,
        });
    }
}
