use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_foundation::{NSBundle, NSError, NSString, NSUUID, ns_string};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest, UNUserNotificationCenter,
};

/// Shows the message as a notification, asking for permission the first time. Safe to call from any thread.
pub fn send(message: &str) {
    eprintln!("dictator: {message}");
    // The notification center throws for a binary that does not run from an app bundle.
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    let message = message.to_owned();
    let post = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
        if !granted.as_bool() {
            return;
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(ns_string!("Dictator"));
        content.setBody(&NSString::from_str(&message));
        let request =
            UNNotificationRequest::requestWithIdentifier_content_trigger(&NSUUID::UUID().UUIDString(), &content, None);
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, None);
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &post);
}
