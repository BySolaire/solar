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

/// "MonoCat finished, 3 files changed": the end of a turn with what it
/// left to review, when it changed files (QA n5).
pub(crate) fn finished_text(name: &str, files: usize) -> String {
    match files {
        0 => format!("{name} finished"),
        1 => format!("{name} finished, 1 file changed"),
        n => format!("{name} finished, {n} files changed"),
    }
}

/// How long announcements that someone waits for an answer gather before
/// one is said: several Monos that start waiting together are heard once.
pub(crate) const WAITING_WINDOW: std::time::Duration = std::time::Duration::from_secs(1);

/// The names of who began waiting in the current `WAITING_WINDOW`, each
/// marked whether it is a Mono, and the pending announcement.
#[derive(Default)]
struct Waiting {
    names: Vec<(String, bool)>,
    said: Option<gpui::Task<()>>,
}
impl gpui::Global for Waiting {}

/// Says that `name` waits for the user's input, grouped with any other that
/// starts waiting within `WAITING_WINDOW`: "MonoCat is waiting for your
/// input" alone, "3 Monos are waiting for your input" together. `mono`: a
/// Mono rather than a session.
pub(crate) fn announce_waiting(name: String, mono: bool, cx: &mut gpui::App) {
    let waiting = cx.default_global::<Waiting>();
    if !waiting.names.iter().any(|(n, _)| *n == name) {
        waiting.names.push((name, mono));
    }
    if waiting.said.is_some() {
        return;
    }
    let said = cx.spawn(async move |cx| {
        cx.background_executor().timer(WAITING_WINDOW).await;
        cx.update(|cx| {
            let waiting = cx.default_global::<Waiting>();
            waiting.said = None;
            if let Some(text) = waiting_text(&std::mem::take(&mut waiting.names)) {
                announce(&text);
            }
        });
    });
    cx.default_global::<Waiting>().said = Some(said);
}

/// `name` stopped waiting before the group was said: it is not counted
/// (QA grid, minor).
pub(crate) fn stop_waiting(name: &str, cx: &mut gpui::App) {
    if let Some(waiting) = cx.try_global::<Waiting>()
        && waiting.names.iter().any(|(n, _)| n == name)
    {
        cx.global_mut::<Waiting>().names.retain(|(n, _)| n != name);
    }
}

/// One sentence for everyone waiting (see `announce_waiting`).
fn waiting_text(names: &[(String, bool)]) -> Option<String> {
    match names {
        [] => None,
        [(name, _)] => Some(format!("{name} is waiting for your input")),
        _ => {
            let who = if names.iter().all(|(_, mono)| *mono) {
                "Monos"
            } else if names.iter().all(|(_, mono)| !*mono) {
                "sessions"
            } else {
                "agents"
            };
            Some(format!("{} {who} are waiting for your input", names.len()))
        }
    }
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
/// Settings > Appearance > Reduce motion ("on" or "off") wins over it (QA
/// n7).
pub(crate) fn sync_reduce_motion(cx: &mut gpui::App) {
    let choice = cx
        .try_global::<crate::settings::Preferences>()
        .map(|p| p.reduce_motion.clone())
        .unwrap_or_default();
    apply_reduce_motion(&choice, cx);
}

/// Applies the Reduce motion choice at once: "on", "off", or the system's.
pub(crate) fn apply_reduce_motion(choice: &str, cx: &mut gpui::App) {
    let reduce = match choice {
        "on" => Some(true),
        "off" => Some(false),
        _ => system_reduce_motion(),
    };
    if let Some(reduce) = reduce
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

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn monos_that_start_waiting_together_are_heard_once(cx: &mut gpui::TestAppContext) {
        take_spoken();
        cx.update(|cx| {
            for name in ["MonoCat", "MonoDino", "MonoFrog"] {
                announce_waiting(name.into(), true, cx);
            }
        });
        cx.run_until_parked();
        assert!(take_spoken().is_empty(), "not before the window closes");
        cx.executor().advance_clock(WAITING_WINDOW);
        cx.run_until_parked();
        assert_eq!(take_spoken(), ["3 Monos are waiting for your input"]);
        // Alone, a Mono is named; a later one is a new announcement.
        cx.update(|cx| announce_waiting("MonoCat".into(), true, cx));
        cx.executor().advance_clock(WAITING_WINDOW);
        cx.run_until_parked();
        cx.update(|cx| announce_waiting("Fix the build".into(), false, cx));
        cx.executor().advance_clock(WAITING_WINDOW);
        cx.run_until_parked();
        assert_eq!(
            take_spoken(),
            [
                "MonoCat is waiting for your input",
                "Fix the build is waiting for your input"
            ]
        );
    }

    #[gpui::test]
    fn a_mono_that_stops_waiting_in_the_window_is_not_counted(cx: &mut gpui::TestAppContext) {
        take_spoken();
        cx.update(|cx| {
            announce_waiting("MonoCat".into(), true, cx);
            announce_waiting("MonoDino".into(), true, cx);
            stop_waiting("MonoDino", cx);
        });
        cx.executor().advance_clock(WAITING_WINDOW);
        cx.run_until_parked();
        assert_eq!(take_spoken(), ["MonoCat is waiting for your input"]);
    }

    #[gpui::test]
    fn the_apps_reduce_motion_choice_wins_over_the_system(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            apply_reduce_motion("on", cx);
            assert!(cx.reduce_motion());
            apply_reduce_motion("off", cx);
            assert!(!cx.reduce_motion());
            cx.set_global(crate::settings::Preferences {
                reduce_motion: "on".into(),
                ..Default::default()
            });
            sync_reduce_motion(cx);
            assert!(cx.reduce_motion(), "kept when Solar comes back");
        });
    }

    #[test]
    fn a_finish_says_how_many_files_changed() {
        assert_eq!(finished_text("MonoCat", 0), "MonoCat finished");
        assert_eq!(
            finished_text("MonoCat", 1),
            "MonoCat finished, 1 file changed"
        );
        assert_eq!(
            finished_text("MonoCat", 3),
            "MonoCat finished, 3 files changed"
        );
    }

    #[test]
    fn the_grouped_sentence_names_who_waits() {
        let n = |names: &[(&str, bool)]| {
            waiting_text(
                &names
                    .iter()
                    .map(|(name, mono)| (name.to_string(), *mono))
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(n(&[]), None);
        assert_eq!(
            n(&[("A", false), ("B", false)]).unwrap(),
            "2 sessions are waiting for your input"
        );
        assert_eq!(
            n(&[("A", true), ("B", false)]).unwrap(),
            "2 agents are waiting for your input"
        );
    }
}
