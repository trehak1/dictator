use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSWindow};
use objc2_foundation::NSString;

use crate::web::{self, Login};

/// Shows where the web interface runs and how to log in, or why it does not run.
pub fn open(mtm: MainThreadMarker, parent: &NSWindow, running: &Result<(), String>) {
    let (title, text) = match running.clone().and_then(|()| Login::load()) {
        Ok(login) => (
            web::url(),
            format!(
                "Jméno: {}\nHeslo: {}\n\nDiktovat můžete i z prohlížeče na jiném počítači nebo telefonu. Prohlížeč \
                 poprvé varuje před neznámým certifikátem, Dictator si ho vyrobil sám. Jméno a heslo změníte ve \
                 webovém rozhraní v nastavení.",
                login.name, login.password
            ),
        ),
        Err(e) => ("Webové rozhraní neběží".to_owned(), e),
    };
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(&title));
    alert.setInformativeText(&NSString::from_str(&text));
    alert.beginSheetModalForWindow_completionHandler(parent, None);
}
