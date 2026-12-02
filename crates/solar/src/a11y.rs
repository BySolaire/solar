//! What GPUI doesn't bridge to the platform's accessibility yet (QA audit
//! 2026-11-29, B1 and M1): spoken announcements, and the system's "Reduce
//! motion" setting.

/// Has the screen reader say `text` once, politely, without moving focus:
/// a Mono starting, finishing or waiting for an answer. Never per streamed
/// word.
pub(crate) fn announce(text: &str) {
    #[cfg(test)]
    SPOKEN.with(|spoken| spoken.borrow_mut().push(text.to_string()));
    #[cfg(all(target_os = "macos", not(test)))]
    macos::announce(text);
    #[cfg(not(any(test, target_os = "macos")))]
    let _ = text;
}

#[cfg(test)]
thread_local! {
    static SPOKEN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What `announce` was asked to say since the last call, for tests.
#[cfg(test)]
pub(crate) fn take_spoken() -> Vec<String> {
    SPOKEN.with(|spoken| std::mem::take(&mut *spoken.borrow_mut()))
}

/// Follows the system's "Reduce motion" setting: read at launch and each
/// time the app comes back to the front, where a change made in System
/// Settings shows up. Animations already read `cx.reduce_motion()`.
pub(crate) fn sync_reduce_motion(cx: &mut gpui::App) {
    if let Some(reduce) = system_reduce_motion()
        && cx.reduce_motion() != reduce
    {
        cx.set_reduce_motion(reduce);
        cx.refresh_windows();
    }
}

fn system_reduce_motion() -> Option<bool> {
    #[cfg(all(target_os = "macos", not(test)))]
    return Some(macos::reduce_motion());
    // Elsewhere there is no system setting to read yet. SOLAR_REDUCE_MOTION=1
    // stands in for it, for screen comparisons (tests/visual) and testing.
    #[cfg(not(all(target_os = "macos", not(test))))]
    std::env::var_os("SOLAR_REDUCE_MOTION")
        .filter(|_| !cfg!(test))
        .map(|value| value != "0")
}

#[cfg(all(target_os = "macos", not(test)))]
mod macos {
    use objc2::{MainThreadMarker, runtime::AnyObject};
    use objc2_app_kit::{
        NSAccessibilityAnnouncementKey, NSAccessibilityAnnouncementRequestedNotification,
        NSAccessibilityPostNotificationWithUserInfo, NSApplication, NSWorkspace,
    };
    use objc2_foundation::{NSDictionary, NSString};

    pub(super) fn announce(text: &str) {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(main);
        let text = NSString::from_str(text);
        let value: &AnyObject = &text;
        // SAFETY: AppKit's own constants, and a dictionary of the
        // documented key and value types.
        unsafe {
            let info = NSDictionary::<NSString, AnyObject>::from_slices(
                &[NSAccessibilityAnnouncementKey],
                &[value],
            );
            let element: &AnyObject = &app;
            NSAccessibilityPostNotificationWithUserInfo(
                element,
                NSAccessibilityAnnouncementRequestedNotification,
                Some(&*info),
            );
        }
    }

    pub(super) fn reduce_motion() -> bool {
        NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
    }
}
