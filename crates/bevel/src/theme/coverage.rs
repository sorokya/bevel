//! A test hook that records the theme parts widgets ask for (M4 item 16).
//!
//! The part-coverage test renders the widget set under XP and Vista and checks that every
//! full `Class.Part.State` name a widget requested exists in both themes. A name that only
//! falls back to Classic would otherwise go unnoticed, because the fallback is silent by
//! design.
//!
//! The recorder is thread-local and inert unless [`record_requests`] is running, so a normal
//! build pays one check of a `Cell` per part lookup and allocates nothing. It is not
//! compiled for the browser, where `bevel::testing` does not exist.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
};

thread_local! {
    /// Whether this thread is recording. The set below is only touched while it is on, so a
    /// normal part lookup pays one `Cell` read and allocates nothing.
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static REQUESTS: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
}

/// Records a full part name that a widget looked up.
pub(crate) fn record(name: &str) {
    if !ACTIVE.get() {
        return;
    }
    REQUESTS.with_borrow_mut(|set| {
        set.insert(name.to_owned());
    });
}

/// Records the full name of a `(class, part, state)` lookup, formatting only while recording.
pub(crate) fn record_parts(class: &str, part: &str, state: &str) {
    if !ACTIVE.get() {
        return;
    }
    REQUESTS.with_borrow_mut(|set| {
        set.insert(format!("{class}.{part}.{state}"));
    });
}

/// Runs `f` while collecting every theme part name widgets request on this thread, and returns
/// `f`'s result with the sorted names.
///
/// ```no_run
/// use bevel::{Theme, testing::{Harness, record_requests}};
/// # struct App;
/// # impl bevel::Application for App {
/// #     type Message = ();
/// #     fn init(_: &mut bevel::Ui<()>) -> Self { App }
/// #     fn update(&mut self, _: (), _: &mut bevel::Ui<()>) {}
/// # }
/// let ((), names) = record_requests(|| {
///     let mut harness = Harness::<App>::new(20, 20).unwrap();
///     harness.ui().set_theme(Theme::classic());
///     harness.render();
/// });
/// ```
///
/// Only one recording may be active per thread; the previous one is restored when `f`
/// returns (or panics), which keeps nested use from losing an outer capture's names.
pub fn record_requests<R>(f: impl FnOnce() -> R) -> (R, Vec<String>) {
    struct Restore {
        active: bool,
        set: BTreeSet<String>,
    }

    impl Drop for Restore {
        fn drop(&mut self) {
            // Put the outer capture's names back, so a nested call is additive.
            REQUESTS.with_borrow_mut(|set| *set = std::mem::take(&mut self.set));
            ACTIVE.set(self.active);
        }
    }

    let previous = ACTIVE.replace(true);
    let set = REQUESTS.with_borrow_mut(std::mem::take);
    let restore = Restore {
        active: previous,
        set,
    };
    let value = f();
    let names = REQUESTS.with_borrow(|set| set.iter().cloned().collect());
    drop(restore);
    (value, names)
}
