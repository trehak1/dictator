use std::cell::Cell;

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, MainThreadOnly, Message, sel};
use objc2_app_kit::{
    NSColor, NSImage, NSImageSymbolConfiguration, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem,
    NSVariableStatusItemLength,
};
use objc2_foundation::NSString;

use super::Actions;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    Idle,
    Recording,
    Transcribing,
}

/// The menu bar icon with its menu.
pub struct Tray {
    item: Retained<NSStatusItem>,
    actions: Retained<Actions>,
    state: Cell<Option<TrayState>>,
    mtm: MainThreadMarker,
}

impl Tray {
    pub fn new(mtm: MainThreadMarker, actions: &Actions) -> Tray {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let tray = Tray {
            item,
            actions: actions.retain(),
            state: Cell::new(None),
            mtm,
        };
        tray.set_state(TrayState::Idle);
        tray
    }

    pub fn set_state(&self, state: TrayState) {
        if self.state.replace(Some(state)) == Some(state) {
            return;
        }
        if let Some(button) = self.item.button(self.mtm) {
            let (symbol, tooltip) = match state {
                TrayState::Idle => ("mic.fill", "Dictator"),
                TrayState::Recording => ("record.circle.fill", "Dictator: nahrávám"),
                TrayState::Transcribing => ("ellipsis.circle", "Dictator: přepisuji"),
            };
            let tooltip = NSString::from_str(tooltip);
            let mut image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str(symbol),
                Some(&tooltip),
            );
            // The menu bar draws template images in its own colour; recording shows in red instead.
            if state == TrayState::Recording {
                let red = NSImageSymbolConfiguration::configurationWithHierarchicalColor(&NSColor::systemRedColor());
                image = image.and_then(|image| image.imageWithSymbolConfiguration(&red));
            } else if let Some(image) = &image {
                image.setTemplate(true);
            }
            button.setImage(image.as_deref());
            button.setToolTip(Some(&tooltip));
        }
        self.item.setMenu(Some(&self.menu(state)));
    }

    fn menu(&self, state: TrayState) -> Retained<NSMenu> {
        let menu = NSMenu::new(self.mtm);
        let mut items: Vec<(&str, Option<Sel>)> = if state == TrayState::Recording {
            vec![("Stop a přepsat", Some(sel!(stop:))), ("Zahodit", Some(sel!(discard:)))]
        } else {
            vec![("Nahrávat", Some(sel!(record:)))]
        };
        items.extend([
            ("", None),
            ("Otevřít okno", Some(sel!(showWindow:))),
            ("OpenAI API klíč…", Some(sel!(apiKey:))),
            ("Webové rozhraní…", Some(sel!(web:))),
            ("Ukončit", Some(sel!(quit:))),
        ]);
        for (title, action) in items {
            if action.is_none() {
                menu.addItem(&NSMenuItem::separatorItem(self.mtm));
                continue;
            }
            let item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(self.mtm),
                    &NSString::from_str(title),
                    action,
                    &NSString::new(),
                )
            };
            unsafe { item.setTarget(Some(&self.actions)) };
            menu.addItem(&item);
        }
        menu
    }
}
