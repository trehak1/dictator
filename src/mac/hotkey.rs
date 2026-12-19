use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use super::app::{self, Command};

/// Keeps ⌃⌥R registered while it lives.
pub struct Hotkey {
    _manager: GlobalHotKeyManager,
}

pub fn register() -> Result<Hotkey, String> {
    let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
    manager
        .register(HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyR))
        .map_err(|e| e.to_string())?;
    GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
        if event.state() == HotKeyState::Pressed {
            app::send(Command::Dictate);
        }
    }));
    Ok(Hotkey { _manager: manager })
}
