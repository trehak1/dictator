use std::path::Path;

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSBackingStoreType, NSButton, NSColor, NSFont, NSLayoutAttribute, NSLayoutConstraint, NSSecureTextField,
    NSStackView, NSStackViewGravity, NSTextField, NSUserInterfaceLayoutOrientation, NSView, NSWindow,
    NSWindowStyleMask,
};
use objc2_foundation::{NSArray, NSEdgeInsets, NSPoint, NSRect, NSSize, NSString, ns_string};

use super::Actions;
use crate::{api_key, paths};

const WIDTH: f64 = 460.0;
const MARGIN: f64 = 20.0;

/// The sheet that asks for the OpenAI API key.
pub struct KeyDialog {
    sheet: Retained<NSWindow>,
    content: Retained<NSStackView>,
    field: Retained<NSSecureTextField>,
    status: Retained<NSTextField>,
    remove: Retained<NSButton>,
    save: Retained<NSButton>,
}

impl KeyDialog {
    pub fn new(mtm: MainThreadMarker, actions: &Actions) -> KeyDialog {
        let sheet = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDTH, 240.0)),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { sheet.setReleasedWhenClosed(false) };

        let intro = NSTextField::wrappingLabelWithString(
            ns_string!("Dictator posílá nahrávky k přepisu do OpenAI. Klíč vytvoříte na stránce"),
            mtm,
        );
        let link = button(mtm, actions, "platform.openai.com/api-keys", sel!(openKeysPage:));
        link.setBordered(false);
        link.setContentTintColor(Some(&NSColor::linkColor()));
        let field = NSSecureTextField::new(mtm);
        field.setPlaceholderString(Some(ns_string!("sk-…")));
        let status = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        let home = paths::home();
        let path = api_key::path();
        let path = path
            .strip_prefix(&home)
            .map_or(path.clone(), |rest| Path::new("~").join(rest));
        let note = NSTextField::wrappingLabelWithString(
            &NSString::from_str(&format!("Klíč se uloží do {} a číst ho můžete jen vy.", path.display())),
            mtm,
        );
        note.setTextColor(Some(&NSColor::secondaryLabelColor()));
        note.setFont(Some(&NSFont::systemFontOfSize(NSFont::smallSystemFontSize())));

        let remove = button(mtm, actions, "Smazat uložený", sel!(removeKey:));
        remove.setHasDestructiveAction(true);
        let cancel = button(mtm, actions, "Zrušit", sel!(closeKeyDialog:));
        cancel.setKeyEquivalent(ns_string!("\u{1b}"));
        let save = button(mtm, actions, "Uložit", sel!(saveKey:));
        save.setKeyEquivalent(ns_string!("\r"));
        let buttons = NSStackView::new(mtm);
        buttons.addView_inGravity(&remove, NSStackViewGravity::Leading);
        buttons.addView_inGravity(&cancel, NSStackViewGravity::Trailing);
        buttons.addView_inGravity(&save, NSStackViewGravity::Trailing);

        let content = NSStackView::new(mtm);
        content.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        content.setAlignment(NSLayoutAttribute::Leading);
        content.setSpacing(12.0);
        content.setEdgeInsets(NSEdgeInsets {
            top: MARGIN,
            left: MARGIN,
            bottom: MARGIN,
            right: MARGIN,
        });
        content.addArrangedSubview(&intro);
        content.setCustomSpacing_afterView(0.0, &intro);
        content.addArrangedSubview(&link);
        let full_width: [&NSView; 5] = [&intro, &field, &status, &note, &buttons];
        for view in &full_width[1..] {
            content.addArrangedSubview(view);
        }
        let mut constraints = vec![content.widthAnchor().constraintEqualToConstant(WIDTH)];
        constraints.extend(
            full_width
                .iter()
                .map(|view| view.widthAnchor().constraintEqualToConstant(WIDTH - 2.0 * MARGIN)),
        );
        NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(&constraints));
        sheet.setContentView(Some(&content));

        KeyDialog {
            sheet,
            content,
            field,
            status,
            remove,
            save,
        }
    }

    pub fn open(&self, parent: &NSWindow) {
        if self.sheet.isVisible() {
            self.sheet.makeKeyAndOrderFront(None);
            return;
        }
        self.field.setStringValue(ns_string!(""));
        self.set_busy(false);
        self.refresh();
        parent.beginSheet_completionHandler(&self.sheet, None);
        self.sheet.makeFirstResponder(Some(&self.field));
    }

    pub fn close(&self) {
        if let Some(parent) = self.sheet.sheetParent() {
            parent.endSheet(&self.sheet);
        }
        self.sheet.orderOut(None);
    }

    pub fn key(&self) -> String {
        self.field.stringValue().to_string().trim().to_owned()
    }

    pub fn set_busy(&self, busy: bool) {
        self.save.setEnabled(!busy);
        self.field.setEnabled(!busy);
        if !busy {
            self.sheet.makeFirstResponder(Some(&self.field));
        }
    }

    /// Shows which key is in use and offers to remove a stored one.
    pub fn refresh(&self) {
        self.show(&api_key::describe(), false);
        self.remove.setHidden(!api_key::is_saved());
    }

    pub fn show(&self, text: &str, error: bool) {
        self.status.setStringValue(&NSString::from_str(text));
        self.status.setTextColor(Some(&*if error {
            NSColor::systemRedColor()
        } else {
            NSColor::secondaryLabelColor()
        }));
        self.sheet.setContentSize(self.content.fittingSize());
    }
}

fn button(mtm: MainThreadMarker, actions: &Actions, title: &str, action: Sel) -> Retained<NSButton> {
    unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(title), Some(actions), Some(action), mtm) }
}
