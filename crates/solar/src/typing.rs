//! Whether the user is typing anywhere in a window (QA D1). A request that
//! arrives then (a permission request, a question) is announced and waits
//! for ⇧⌘E instead of taking the keyboard: no keystroke is lost, and no Esc
//! answers a request nobody read. "Typing" is a text field of the window
//! that has the keyboard (a composer, another session beside it, the
//! terminal, a note, a search field), or a key pressed in the window less
//! than [`RECENT`] ago.
use gpui::{
    AnyWindowHandle, App, Entity, FocusHandle, Global, WeakEntity, WeakFocusHandle, Window,
};
use std::time::{Duration, Instant};

use crate::conversation::Conversation;

/// The keys to a request that waits, as VoiceOver says them, as
/// `aria-keyshortcuts` declares them, and as the card shows them.
#[cfg(target_os = "macos")]
pub(crate) const ANSWER_KEYS: &str = "Command-Shift-E";
#[cfg(not(target_os = "macos"))]
pub(crate) const ANSWER_KEYS: &str = "Control-Shift-E";
#[cfg(target_os = "macos")]
pub(crate) const ANSWER_KEYSHORTCUTS: &str = "Shift+Meta+E";
#[cfg(not(target_os = "macos"))]
pub(crate) const ANSWER_KEYSHORTCUTS: &str = "Control+Shift+E";
#[cfg(target_os = "macos")]
pub(crate) const ANSWER_LABEL: &str = "⇧⌘E";
#[cfg(not(target_os = "macos"))]
pub(crate) const ANSWER_LABEL: &str = "Ctrl+Shift+E";

/// How long after a keystroke the user still counts as typing.
pub(crate) const RECENT: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Typing {
    /// Every text field's focus handle; dropped ones are pruned.
    fields: Vec<WeakFocusHandle>,
    last_key: Option<(AnyWindowHandle, Instant)>,
    /// Conversations whose request did not take the keyboard, newest last:
    /// where ⇧⌘E goes when the keyboard is elsewhere.
    waiting: Vec<WeakEntity<Conversation>>,
}
impl Global for Typing {}

/// Notes each keystroke and the window it went to.
pub(crate) fn init(cx: &mut App) {
    cx.observe_keystrokes(|_, window, cx| {
        cx.default_global::<Typing>().last_key = Some((window.window_handle(), Instant::now()));
    })
    .detach();
}

/// `focus` belongs to a field the user types text into.
pub(crate) fn register_field(focus: &FocusHandle, cx: &mut App) {
    let typing = cx.default_global::<Typing>();
    typing.fields.retain(|field| field.upgrade().is_some());
    typing.fields.push(focus.downgrade());
}

/// Whether a text field of `window` has the keyboard, or a key was pressed
/// in it less than [`RECENT`] ago.
pub(crate) fn busy(window: &Window, cx: &App) -> bool {
    let Some(typing) = cx.try_global::<Typing>() else {
        return false;
    };
    typing
        .last_key
        .is_some_and(|(at_window, at)| at_window == window.window_handle() && at.elapsed() < RECENT)
        || typing
            .fields
            .iter()
            .filter_map(WeakFocusHandle::upgrade)
            .any(|field| field.is_focused(window))
}

/// `conversation` holds a request that did not take the keyboard.
pub(crate) fn waits(conversation: WeakEntity<Conversation>, cx: &mut App) {
    let typing = cx.default_global::<Typing>();
    typing
        .waiting
        .retain(|w| w.upgrade().is_some() && *w != conversation);
    typing.waiting.push(conversation);
}

/// ⇧⌘E from outside the conversation that asks: the keyboard goes to the
/// newest request still open in this window. Whether there was one.
pub(crate) fn answer_newest(window: &mut Window, cx: &mut App) -> bool {
    let waiting: Vec<Entity<Conversation>> = cx
        .try_global::<Typing>()
        .map(|t| {
            t.waiting
                .iter()
                .rev()
                .filter_map(WeakEntity::upgrade)
                .collect()
        })
        .unwrap_or_default();
    waiting
        .into_iter()
        .any(|conversation| conversation.update(cx, |c, cx| c.focus_pending_request(window, cx)))
}
