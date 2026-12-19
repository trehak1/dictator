use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGPreflightPostEventAccess,
    CGRequestPostEventAccess,
};
use objc2_foundation::NSString;

/// The V key, which is V in every Latin layout, so ⌘ with it pastes.
const KEY_V: u16 = 9;

pub fn copy(text: &str) {
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    pasteboard.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
}

/// Presses ⌘V in the focused app.
pub fn paste() -> Result<(), String> {
    if !CGPreflightPostEventAccess() {
        CGRequestPostEventAccess();
        return Err("povolte Dictator v Nastavení systému → Soukromí a zabezpečení → Zpřístupnění".to_owned());
    }
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), KEY_V, down).ok_or("⌘V nejde vytvořit")?;
        CGEvent::set_flags(Some(&event), CGEventFlags::MaskCommand);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
    Ok(())
}
