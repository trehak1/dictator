mod app;
mod hotkey;
mod key_dialog;
mod login;
mod notification;
mod paste;
mod recorder;
mod tray;
mod web_dialog;
mod window;

use std::process::ExitCode;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSEventModifierFlags, NSMenu, NSMenuItem,
    NSUserInterfaceItemIdentification, NSView,
};
use objc2_avf_audio::{AVAudioPlayer, AVAudioPlayerDelegate};
use objc2_foundation::{NSAppleEventManager, NSNotification, NSObject, NSObjectProtocol, NSString};

use self::app::Command;

const USAGE: &str = "usage: dictator [tray]";

pub fn main() -> ExitCode {
    let tray_only = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("tray") => true,
        Some("-h" | "--help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some(other) => {
            eprintln!("unknown command: {other}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let mtm = MainThreadMarker::new().expect("Dictator must start on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.setMainMenu(Some(&main_menu(mtm)));
    let actions = Actions::new(mtm, tray_only);
    app.setDelegate(Some(ProtocolObject::from_ref(&*actions)));
    app.run();
    ExitCode::SUCCESS
}

pub struct Ivars {
    tray_only: bool,
}

define_class!(
    /// Receives every AppKit action, delegate call and menu item and turns it into a [`Command`].
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "DictatorActions"]
    #[ivars = Ivars]
    pub struct Actions;

    unsafe impl NSObjectProtocol for Actions {}

    unsafe impl NSApplicationDelegate for Actions {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            let show_window = !self.ivars().tray_only && !launched_at_login();
            app::start(self.mtm(), self, show_window);
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _app: &NSApplication, _visible: bool) -> bool {
            app::send(Command::ShowWindow);
            false
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _notification: &NSNotification) {
            app::discard_now();
        }
    }

    unsafe impl AVAudioPlayerDelegate for Actions {
        #[unsafe(method(audioPlayerDidFinishPlaying:successfully:))]
        fn finished_playing(&self, _player: &AVAudioPlayer, _successfully: bool) {
            app::send(Command::PlaybackFinished);
        }
    }

    impl Actions {
        #[unsafe(method(toggle:))]
        fn toggle(&self, _sender: Option<&AnyObject>) {
            app::send(Command::Toggle);
        }

        #[unsafe(method(record:))]
        fn record(&self, _sender: Option<&AnyObject>) {
            app::send(Command::Record);
        }

        #[unsafe(method(stop:))]
        fn stop(&self, _sender: Option<&AnyObject>) {
            app::send(Command::Stop);
        }

        #[unsafe(method(discard:))]
        fn discard(&self, _sender: Option<&AnyObject>) {
            app::send(Command::Discard);
        }

        #[unsafe(method(showWindow:))]
        fn show_window(&self, _sender: Option<&AnyObject>) {
            app::send(Command::ShowWindow);
        }

        #[unsafe(method(apiKey:))]
        fn api_key(&self, _sender: Option<&AnyObject>) {
            app::send(Command::ApiKey);
        }

        #[unsafe(method(web:))]
        fn web(&self, _sender: Option<&AnyObject>) {
            app::send(Command::Web);
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _sender: Option<&AnyObject>) {
            app::send(Command::Quit);
        }

        #[unsafe(method(play:))]
        fn play(&self, sender: Option<&AnyObject>) {
            if let Some(id) = entry_id(sender) {
                app::send(Command::Play(id));
            }
        }

        #[unsafe(method(copyText:))]
        fn copy_text(&self, sender: Option<&AnyObject>) {
            if let Some(id) = entry_id(sender) {
                app::send(Command::Copy(id));
            }
        }

        #[unsafe(method(retranscribe:))]
        fn retranscribe(&self, sender: Option<&AnyObject>) {
            if let Some(id) = entry_id(sender) {
                app::send(Command::Retranscribe(id));
            }
        }

        #[unsafe(method(delete:))]
        fn delete(&self, sender: Option<&AnyObject>) {
            if let Some(id) = entry_id(sender) {
                app::send(Command::Delete(id));
            }
        }

        #[unsafe(method(saveKey:))]
        fn save_key(&self, _sender: Option<&AnyObject>) {
            app::send(Command::SaveKey);
        }

        #[unsafe(method(removeKey:))]
        fn remove_key(&self, _sender: Option<&AnyObject>) {
            app::send(Command::RemoveKey);
        }

        #[unsafe(method(closeKeyDialog:))]
        fn close_key_dialog(&self, _sender: Option<&AnyObject>) {
            app::send(Command::CloseKeyDialog);
        }

        #[unsafe(method(openKeysPage:))]
        fn open_keys_page(&self, _sender: Option<&AnyObject>) {
            app::send(Command::OpenKeysPage);
        }
    }
);

impl Actions {
    fn new(mtm: MainThreadMarker, tray_only: bool) -> Retained<Actions> {
        let this = Actions::alloc(mtm).set_ivars(Ivars { tray_only });
        unsafe { msg_send![super(this), init] }
    }
}

/// The recording a row button belongs to: the window sets it as the button's identifier.
fn entry_id(sender: Option<&AnyObject>) -> Option<String> {
    let view = sender?.downcast_ref::<NSView>()?;
    Some(view.identifier()?.to_string())
}

/// Whether macOS started Dictator as a login item rather than the user opening it.
fn launched_at_login() -> bool {
    const OPEN_APPLICATION: u32 = u32::from_be_bytes(*b"oapp");
    const PROPERTY_DATA: u32 = u32::from_be_bytes(*b"prdt");
    const LAUNCHED_AS_LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");
    let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
        return false;
    };
    event.eventID() == OPEN_APPLICATION
        && event
            .paramDescriptorForKeyword(PROPERTY_DATA)
            .is_some_and(|data| data.enumCodeValue() == LAUNCHED_AS_LOGIN_ITEM)
}

/// The menu bar never shows for a menu bar app, but its key equivalents make ⌘C, ⌘V, ⌘W and ⌘Q work.
fn main_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let app_menu = menu(
        mtm,
        "Dictator",
        &[
            ("Zavřít okno", Some(sel!(performClose:)), "w"),
            ("Ukončit Dictator", Some(sel!(terminate:)), "q"),
        ],
    );
    let edit_menu = menu(
        mtm,
        "Úpravy",
        &[
            ("Zpět", Some(sel!(undo:)), "z"),
            ("Znovu", Some(sel!(redo:)), "Z"),
            ("", None, ""),
            ("Vyjmout", Some(sel!(cut:)), "x"),
            ("Kopírovat", Some(sel!(copy:)), "c"),
            ("Vložit", Some(sel!(paste:)), "v"),
            ("Vybrat vše", Some(sel!(selectAll:)), "a"),
        ],
    );
    let main = NSMenu::new(mtm);
    for submenu in [app_menu, edit_menu] {
        let item = NSMenuItem::new(mtm);
        item.setSubmenu(Some(&submenu));
        main.addItem(&item);
    }
    main
}

fn menu(mtm: MainThreadMarker, title: &str, items: &[(&str, Option<Sel>, &str)]) -> Retained<NSMenu> {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
    for &(title, action, key) in items {
        if action.is_none() {
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            continue;
        }
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str(title),
                action,
                &NSString::from_str(key),
            )
        };
        item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        menu.addItem(&item);
    }
    menu
}
