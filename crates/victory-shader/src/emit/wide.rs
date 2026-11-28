//! The wave-wide form in chosen programs (`VICTORY_WAVE_WIDE`).
//!
//! On a host of 32-lane waves, a console wave64 compute program whose
//! cross-lane code sits where not every lane runs can be translated with the
//! branches around that code taken by the whole console wave at once
//! ([`super::widen`]). That form is exact, and it puts group barriers inside
//! branches and loops; it is off by default (see [`super::emit`]).
//!
//! `VICTORY_WAVE_WIDE=1` asks for it in every program that needs it. The
//! value may also be 16-digit shader hashes as a run's log names them
//! (`hash=` in "first bind"), separated by commas: the form is then asked
//! for in those programs alone, so that one program's exact form can be
//! tried without the others. Part of the translation, so the shader cache
//! keys on the value (`victory-gpu`'s does).

use std::cell::Cell;
use std::sync::OnceLock;

thread_local! {
    /// Whether the translation running on this thread was named by the switch.
    static NAMED: Cell<bool> = const { Cell::new(false) };
}

fn value() -> Option<&'static str> {
    static VALUE: OnceLock<Option<String>> = OnceLock::new();
    VALUE.get_or_init(|| std::env::var("VICTORY_WAVE_WIDE").ok()).as_deref()
}

/// Whether the switch names the program with this hash in a list of hashes.
pub fn for_program(hash: &str) -> bool {
    names(value(), hash)
}

/// Whether a switch's value lists the program with this hash. Pure, for
/// testing.
fn names(value: Option<&str>, hash: &str) -> bool {
    value.is_some_and(|value| {
        value
            .split(',')
            .map(str::trim)
            .any(|item| item.len() == 16 && item.eq_ignore_ascii_case(hash))
    })
}

/// Runs `f`, a translation, as one the switch named (`named`) or did not.
pub fn with<R>(named: bool, f: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            NAMED.set(self.0);
        }
    }
    let _restore = Restore(NAMED.replace(named));
    f()
}

/// Whether the translation running on this thread may take the wave-wide
/// form: the switch is `1`, or it named this program.
pub(super) fn on() -> bool {
    value().is_some_and(|v| v == "1") || NAMED.get()
}

#[cfg(test)]
mod tests {
    use super::{NAMED, names, with};

    #[test]
    fn the_switch_names_listed_hashes_only() {
        let hash = "2cc4c197ee29e291";
        assert!(!names(None, hash));
        assert!(!names(Some(""), hash));
        // `1` and `0` are for every program and for none: no list.
        assert!(!names(Some("1"), hash));
        assert!(!names(Some("0"), hash));
        assert!(names(Some("d3e5b737ea7cc150, 2CC4C197EE29E291"), hash));
        assert!(!names(Some("d3e5b737ea7cc150"), hash));
        // A prefix is not a hash.
        assert!(!names(Some("2cc4c197"), hash));
    }

    #[test]
    fn a_named_translation_holds_inside_the_call_only() {
        assert!(!NAMED.get());
        with(true, || {
            assert!(NAMED.get());
            with(false, || assert!(!NAMED.get()));
            assert!(NAMED.get());
        });
        assert!(!NAMED.get());
        let _ = std::panic::catch_unwind(|| with(true, || panic!("a translation that panics")));
        assert!(!NAMED.get());
    }
}
