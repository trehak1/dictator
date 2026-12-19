use arboard::{Clipboard, LinuxClipboardKind, SetExtLinux};
use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, KeyCode, KeyEvent};

pub struct Paster {
    clipboard: Clipboard,
    keyboard: VirtualDevice,
}

impl Paster {
    pub fn new() -> Result<Paster, String> {
        let clipboard = Clipboard::new().map_err(|e| format!("schránka: {e}"))?;
        let keys: AttributeSet<KeyCode> = [KeyCode::KEY_LEFTSHIFT, KeyCode::KEY_INSERT].into_iter().collect();
        let keyboard = VirtualDevice::builder()
            .and_then(|builder| builder.name("Dictator").with_keys(&keys))
            .and_then(evdev::uinput::VirtualDeviceBuilder::build)
            .map_err(|e| format!("/dev/uinput: {e}"))?;
        Ok(Paster { clipboard, keyboard })
    }

    pub fn copy(&mut self, text: &str) -> Result<(), String> {
        for kind in [LinuxClipboardKind::Clipboard, LinuxClipboardKind::Primary] {
            self.clipboard
                .set()
                .clipboard(kind)
                .text(text.to_owned())
                .map_err(|e| format!("schránka: {e}"))?;
        }
        Ok(())
    }

    pub fn paste(&mut self) -> Result<(), String> {
        let key = |code, value| *KeyEvent::new(code, value);
        self.keyboard
            .emit(&[key(KeyCode::KEY_LEFTSHIFT, 1), key(KeyCode::KEY_INSERT, 1)])
            .and_then(|()| {
                self.keyboard
                    .emit(&[key(KeyCode::KEY_INSERT, 0), key(KeyCode::KEY_LEFTSHIFT, 0)])
            })
            .map_err(|e| format!("/dev/uinput: {e}"))
    }
}
