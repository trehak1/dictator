use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::{ProtocolObject, Sel};
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSBox, NSBoxType, NSButton, NSColor, NSFont, NSFontWeightRegular, NSImage,
    NSLayoutAttribute, NSLayoutConstraint, NSLayoutConstraintOrientation, NSLayoutPriorityDefaultLow, NSScrollView,
    NSStackView, NSStackViewGravity, NSTextField, NSUserInterfaceItemIdentification, NSUserInterfaceLayoutOrientation,
    NSView, NSWindow, NSWindowStyleMask,
};
use objc2_avf_audio::AVAudioPlayer;
use objc2_foundation::{NSArray, NSEdgeInsets, NSPoint, NSRect, NSSize, NSString, NSURL, ns_string};

use super::Actions;
use crate::store::Entry;

pub struct Status {
    pub recording: Option<Duration>,
    pub pending: usize,
}

struct Row {
    view: Retained<NSView>,
    audio: PathBuf,
    text: Retained<NSTextField>,
    play: Retained<NSButton>,
    copy: Retained<NSButton>,
}

/// The window with the record button and every recording with its transcript.
pub struct Window {
    window: Retained<NSWindow>,
    record: Retained<NSButton>,
    discard: Retained<NSButton>,
    status: Retained<NSTextField>,
    list: Retained<NSStackView>,
    placeholder: Retained<NSTextField>,
    rows: RefCell<HashMap<String, Row>>,
    player: RefCell<Option<(String, Retained<AVAudioPlayer>)>>,
    actions: Retained<Actions>,
    mtm: MainThreadMarker,
}

impl Window {
    pub fn new(mtm: MainThreadMarker, actions: &Actions, entries: &[Entry]) -> Window {
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(600.0, 680.0)),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(ns_string!("Dictator"));
        window.setContentMinSize(NSSize::new(420.0, 300.0));
        window.center();
        window.setFrameAutosaveName(ns_string!("Dictator"));

        let record = text_button(mtm, actions, "Nahrávat", sel!(toggle:));
        record.setBezelColor(Some(&NSColor::controlAccentColor()));
        let discard = text_button(mtm, actions, "Zahodit", sel!(discard:));
        discard.setHasDestructiveAction(true);
        discard.setHidden(true);
        let status = NSTextField::labelWithString(ns_string!(""), mtm);
        status.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
            NSFont::systemFontSize(),
            unsafe { NSFontWeightRegular },
        )));
        let key = icon_button(mtm, actions, "key", "OpenAI API klíč", sel!(apiKey:));
        let toolbar = NSStackView::new(mtm);
        toolbar.setEdgeInsets(NSEdgeInsets {
            top: 10.0,
            left: 12.0,
            bottom: 10.0,
            right: 12.0,
        });
        toolbar.addView_inGravity(&record, NSStackViewGravity::Leading);
        toolbar.addView_inGravity(&discard, NSStackViewGravity::Leading);
        toolbar.addView_inGravity(&status, NSStackViewGravity::Trailing);
        toolbar.addView_inGravity(&key, NSStackViewGravity::Trailing);

        // The list starts at the top of the window, and the newest recording at the top of the list.
        let list = vertical_stack(mtm, 0.0);
        let document = FlippedView::new(mtm);
        document.addSubview(&list);
        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setDrawsBackground(false);
        scroll.setDocumentView(Some(&document));
        let placeholder = NSTextField::labelWithString(ns_string!("Zatím žádné nahrávky"), mtm);
        placeholder.setTextColor(Some(&NSColor::secondaryLabelColor()));

        let content = NSView::new(mtm);
        let separator = separator(mtm);
        let views: [&NSView; 4] = [&toolbar, &separator, &scroll, &placeholder];
        for view in views {
            content.addSubview(view);
        }
        let clip = scroll.contentView();
        let mut constraints = vec![
            toolbar.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
            separator.topAnchor().constraintEqualToAnchor(&toolbar.bottomAnchor()),
            scroll.topAnchor().constraintEqualToAnchor(&separator.bottomAnchor()),
            scroll.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
            document.topAnchor().constraintEqualToAnchor(&clip.topAnchor()),
            document.widthAnchor().constraintEqualToAnchor(&clip.widthAnchor()),
            list.topAnchor().constraintEqualToAnchor(&document.topAnchor()),
            list.bottomAnchor().constraintEqualToAnchor(&document.bottomAnchor()),
            placeholder
                .centerXAnchor()
                .constraintEqualToAnchor(&scroll.centerXAnchor()),
            placeholder
                .topAnchor()
                .constraintEqualToAnchor_constant(&scroll.topAnchor(), 48.0),
        ];
        let pinned: [(&NSView, &NSView); 4] = [
            (&toolbar, &content),
            (&separator, &content),
            (&scroll, &content),
            (&list, &document),
        ];
        for (view, container) in pinned {
            constraints.extend(same_width(view, container));
        }
        let views: [&NSView; 3] = [&document, &list, &placeholder];
        for view in views {
            view.setTranslatesAutoresizingMaskIntoConstraints(false);
        }
        activate(&constraints);
        window.setContentView(Some(&content));

        let window = Window {
            window,
            record,
            discard,
            status,
            list,
            placeholder,
            rows: RefCell::default(),
            player: RefCell::default(),
            actions: actions.retain(),
            mtm,
        };
        for entry in entries {
            window.insert(entry, false);
            window.show_transcript(entry);
        }
        window
    }

    pub fn ns_window(&self) -> &NSWindow {
        &self.window
    }

    pub fn present(&self) {
        #[allow(deprecated)]
        NSApplication::sharedApplication(self.mtm).activateIgnoringOtherApps(true);
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn is_visible(&self) -> bool {
        self.window.isVisible()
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
        self.status.setStringValue(&NSString::from_str(&text));
        self.status.setTextColor(Some(&*if recording {
            NSColor::systemRedColor()
        } else {
            NSColor::secondaryLabelColor()
        }));
        self.record.setTitle(&NSString::from_str(if recording {
            "Stop a přepsat"
        } else {
            "Nahrávat"
        }));
        self.discard.setHidden(!recording);
    }

    pub fn add(&self, entry: &Entry) {
        self.insert(entry, true);
    }

    pub fn remove(&self, id: &str) {
        if self.player.borrow().as_ref().is_some_and(|(playing, _)| playing == id) {
            self.play(id);
        }
        if let Some(row) = self.rows.borrow_mut().remove(id) {
            self.list.removeArrangedSubview(&row.view);
            row.view.removeFromSuperview();
        }
        self.placeholder.setHidden(!self.rows.borrow().is_empty());
    }

    pub fn text(&self, id: &str) -> Option<String> {
        self.rows.borrow().get(id).map(|row| row.text.stringValue().to_string())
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
            None => self.show(&entry.id, "Bez přepisu", Style::Dim, false),
        }
    }

    pub fn set_transcribing(&self, id: &str) {
        self.show(id, "Přepisuji…", Style::Dim, false);
    }

    pub fn set_text(&self, id: &str, text: &str) {
        if text.is_empty() {
            self.show(id, "Nic nezaznělo", Style::Dim, false);
        } else {
            self.show(id, text, Style::Normal, true);
        }
    }

    pub fn set_error(&self, id: &str, error: &str) {
        self.show(id, &format!("Chyba: {error}"), Style::Error, false);
    }

    /// Plays the recording, or stops it when it is the one playing.
    pub fn play(&self, id: &str) {
        let playing = self.player.borrow_mut().take();
        if let Some((playing, player)) = playing {
            unsafe { player.stop() };
            self.set_playing(&playing, false);
            if playing == id {
                return;
            }
        }
        let Some(audio) = self.rows.borrow().get(id).map(|row| row.audio.clone()) else {
            return;
        };
        let url = NSURL::fileURLWithPath(&NSString::from_str(&audio.to_string_lossy()));
        match unsafe { AVAudioPlayer::initWithContentsOfURL_error(AVAudioPlayer::alloc(), &url) } {
            Ok(player) => unsafe {
                player.setDelegate(Some(ProtocolObject::from_ref(&*self.actions)));
                player.play();
                self.set_playing(id, true);
                *self.player.borrow_mut() = Some((id.to_owned(), player));
            },
            Err(e) => self.set_error(id, &e.localizedDescription().to_string()),
        }
    }

    pub fn playback_finished(&self) {
        let finished = self
            .player
            .borrow_mut()
            .take_if(|(_, player)| !unsafe { player.isPlaying() });
        if let Some((id, _)) = finished {
            self.set_playing(&id, false);
        }
    }

    fn set_playing(&self, id: &str, playing: bool) {
        if let Some(row) = self.rows.borrow().get(id) {
            let (symbol, tooltip) = if playing {
                ("stop.fill", "Zastavit")
            } else {
                ("play.fill", "Přehrát")
            };
            row.play.setImage(symbol_image(symbol, tooltip).as_deref());
            row.play.setToolTip(Some(&NSString::from_str(tooltip)));
        }
    }

    fn show(&self, id: &str, text: &str, style: Style, copyable: bool) {
        if let Some(row) = self.rows.borrow().get(id) {
            row.text.setStringValue(&NSString::from_str(text));
            row.text.setTextColor(Some(&*match style {
                Style::Normal => NSColor::labelColor(),
                Style::Dim => NSColor::secondaryLabelColor(),
                Style::Error => NSColor::systemRedColor(),
            }));
            row.copy.setEnabled(copyable);
        }
    }

    fn insert(&self, entry: &Entry, first: bool) {
        let mtm = self.mtm;
        let title = NSTextField::labelWithString(&NSString::from_str(&entry.title()), mtm);
        title.setFont(Some(&NSFont::boldSystemFontOfSize(NSFont::systemFontSize())));
        title.setContentHuggingPriority_forOrientation(
            NSLayoutPriorityDefaultLow,
            NSLayoutConstraintOrientation::Horizontal,
        );
        let id = NSString::from_str(&entry.id);
        let play = icon_button(mtm, &self.actions, "play.fill", "Přehrát", sel!(play:));
        let copy = icon_button(mtm, &self.actions, "doc.on.doc", "Kopírovat text", sel!(copyText:));
        let retry = icon_button(
            mtm,
            &self.actions,
            "arrow.clockwise",
            "Přepsat znovu",
            sel!(retranscribe:),
        );
        let delete = icon_button(mtm, &self.actions, "trash", "Smazat", sel!(delete:));
        let header = NSStackView::new(mtm);
        header.setSpacing(2.0);
        header.addView_inGravity(&title, NSStackViewGravity::Leading);
        for button in [&play, &copy, &retry, &delete] {
            button.setIdentifier(Some(&id));
            header.addView_inGravity(button, NSStackViewGravity::Trailing);
        }

        let text = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        text.setSelectable(true);
        text.setContentCompressionResistancePriority_forOrientation(
            NSLayoutPriorityDefaultLow,
            NSLayoutConstraintOrientation::Horizontal,
        );

        let row = vertical_stack(mtm, 4.0);
        row.setEdgeInsets(NSEdgeInsets {
            top: 10.0,
            left: 16.0,
            bottom: 10.0,
            right: 16.0,
        });
        row.addArrangedSubview(&header);
        row.addArrangedSubview(&text);
        let separator = separator(mtm);
        let view = vertical_stack(mtm, 0.0);
        view.addArrangedSubview(&row);
        view.addArrangedSubview(&separator);

        if first {
            self.list.insertArrangedSubview_atIndex(&view, 0);
        } else {
            self.list.addArrangedSubview(&view);
        }
        activate(&[
            view.widthAnchor().constraintEqualToAnchor(&self.list.widthAnchor()),
            row.widthAnchor().constraintEqualToAnchor(&view.widthAnchor()),
            separator.widthAnchor().constraintEqualToAnchor(&view.widthAnchor()),
            header
                .widthAnchor()
                .constraintEqualToAnchor_constant(&row.widthAnchor(), -32.0),
            text.widthAnchor()
                .constraintEqualToAnchor_constant(&row.widthAnchor(), -32.0),
        ]);
        self.placeholder.setHidden(true);
        self.rows.borrow_mut().insert(
            entry.id.clone(),
            Row {
                view: Retained::into_super(view),
                audio: entry.audio.clone(),
                text,
                play,
                copy,
            },
        );
    }
}

define_class!(
    /// A document view that grows down from the top of its scroll view.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "DictatorFlippedView"]
    struct FlippedView;

    impl FlippedView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl FlippedView {
    fn new(mtm: MainThreadMarker) -> Retained<FlippedView> {
        unsafe { msg_send![FlippedView::alloc(mtm), init] }
    }
}

enum Style {
    Normal,
    Dim,
    Error,
}

fn vertical_stack(mtm: MainThreadMarker, spacing: f64) -> Retained<NSStackView> {
    let stack = NSStackView::new(mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(NSLayoutAttribute::Leading);
    stack.setSpacing(spacing);
    stack
}

fn separator(mtm: MainThreadMarker) -> Retained<NSBox> {
    let separator = NSBox::new(mtm);
    separator.setBoxType(NSBoxType::Separator);
    separator
}

/// Pins the view's leading and trailing edges to the container's, for a view that is not in a stack.
fn same_width(view: &NSView, container: &NSView) -> [Retained<NSLayoutConstraint>; 2] {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    [
        view.leadingAnchor().constraintEqualToAnchor(&container.leadingAnchor()),
        view.trailingAnchor()
            .constraintEqualToAnchor(&container.trailingAnchor()),
    ]
}

fn activate(constraints: &[Retained<NSLayoutConstraint>]) {
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(constraints));
}

fn text_button(mtm: MainThreadMarker, actions: &Actions, title: &str, action: Sel) -> Retained<NSButton> {
    unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(title), Some(actions), Some(action), mtm) }
}

fn icon_button(
    mtm: MainThreadMarker,
    actions: &Actions,
    symbol: &str,
    tooltip: &str,
    action: Sel,
) -> Retained<NSButton> {
    let image = symbol_image(symbol, tooltip).unwrap_or_default();
    let button = unsafe { NSButton::buttonWithImage_target_action(&image, Some(actions), Some(action), mtm) };
    button.setBordered(false);
    button.setToolTip(Some(&NSString::from_str(tooltip)));
    button
}

fn symbol_image(symbol: &str, description: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(symbol),
        Some(&NSString::from_str(description)),
    )
}
