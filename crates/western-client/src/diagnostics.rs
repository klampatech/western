//! The client's diagnostic switches.
//!
//! These are **permanent surfaces**, not one-shot probes. Each one exists
//! so that a claim about the netcode can be *proved* by a negative
//! control instead of asserted, and a probe that existed only to prove
//! one fix is a liability: the next person cannot tell a working switch
//! from a dead one.
//!
//! The family:
//!
//! | Switch | Who acts | What it does |
//! |---|---|---|
//! | `?desync=<n>` | the **server** | publishes a position `n` blocks from the truth — the server lies |
//! | `?reconcile=0` | the **client** | stops correcting its prediction against the server — the client ignores |
//! | `?others=0` | the **client** | stops drawing the other players — the rendering control |
//!
//! The first two are the control pair: the same lie, and the client's
//! answer to it on and off. The two arms differ in exactly one switch,
//! so that switch *is* the mechanism, and the distance between the arms
//! is a number that can be reported rather than a description.
//!
//! **The parsing lives here, as a pure function of the query string, and
//! it is tested natively.** That is not tidiness: a switch that never
//! arrives — a query-string parser that strips the `=`, a parameter
//! dropped in a redirect — makes the "the server lies" arm look like
//! "the client ignores the server", and the false negative sends the
//! whole proof in the wrong direction. The same bug shipped once, in the
//! shape of a key that was searched for with its `=` already attached,
//! and it made the proof read "the client does not follow the server"
//! for a server that had never been asked to lie.

/// The key that makes the server publish a position away from the truth.
pub const DESYNC: &str = "desync";

/// The key that turns the client's correction off, with the value `0`.
pub const RECONCILE: &str = "reconcile";

/// The key that stops the client drawing the other players, value `0`.
pub const OTHERS: &str = "others";

/// The key that stops the client **editing** the world, value `0`.
///
/// A click on the canvas is an edit — the left button breaks the block
/// you are looking at — and a photograph of the world clicks the canvas
/// to take the mouse. So a capture was chewing holes in the world it
/// was photographing, and the world is the thing being measured. With
/// this switch off, a capture cannot change what it is measuring.
pub const EDIT: &str = "edit";

/// The value that turns a switch off.
pub const OFF: &str = "0";

/// Read a number out of a URL's query string.
///
/// The key is given **without** its `=`, because the value is what
/// follows it: `?desync=3` is the key `desync` and the value `3`.
pub fn number_in(search: &str, key: &str) -> Option<f32> {
    search
        .trim_start_matches('?')
        .split('&')
        // Every pair that starts with the key, and then only the ones
        // whose remainder is the value. Filtering rather than
        // short-circuiting matters: `?desynced=1&desync=3` must read
        // the `desync=3`, and a parser that stops at the first
        // key-shaped pair would read neither.
        .filter_map(|pair| pair.strip_prefix(key))
        .filter_map(|rest| rest.strip_prefix('='))
        .find_map(|value| value.trim().parse::<f32>().ok())
}

/// Is a key in a URL's query string set to a value?
///
/// The pair has to match exactly. `?reconcile=0` is the switch being
/// off; `?reconcile=0x` and `?reconcile=1` are not.
pub fn is_in(search: &str, key: &str, value: &str) -> bool {
    search
        .trim_start_matches('?')
        .split('&')
        .any(|pair| pair == format!("{key}={value}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_in_the_query_is_read() {
        assert_eq!(number_in("?desync=3", DESYNC), Some(3.0));
        assert_eq!(number_in("?desync=3&reconcile=0", DESYNC), Some(3.0));
        assert_eq!(number_in("?reconcile=0&desync=3", DESYNC), Some(3.0));
        assert_eq!(number_in("desync=3", DESYNC), Some(3.0));
        assert_eq!(number_in("?desync=-2.5", DESYNC), Some(-2.5));
    }

    #[test]
    fn a_missing_number_is_none() {
        assert_eq!(number_in("", DESYNC), None);
        assert_eq!(number_in("?reconcile=0", DESYNC), None);
        assert_eq!(number_in("?desync=not-a-number", DESYNC), None);
        assert_eq!(number_in("?desync=", DESYNC), None);
    }

    #[test]
    fn a_key_that_merely_starts_like_another_is_not_that_key() {
        // `?desynced=5` must not be read as `?desync=5`. A switch that
        // fires when it should not is as bad as one that does not fire
        // at all: both make the proof read wrong.
        assert_eq!(number_in("?desynced=5", DESYNC), None);
        assert_eq!(number_in("?desynced=5&desync=3", DESYNC), Some(3.0));
        assert_eq!(number_in("?desync=3&desynced=5", DESYNC), Some(3.0));
    }

    #[test]
    fn a_switch_is_on_only_for_its_own_value() {
        assert!(is_in("?reconcile=0", RECONCILE, OFF));
        assert!(is_in("?desync=3&reconcile=0", RECONCILE, OFF));
        assert!(is_in("?reconcile=0&others=0", OTHERS, OFF));
        assert!(!is_in("?reconcile=1", RECONCILE, OFF));
        assert!(!is_in("?reconcile=0x", RECONCILE, OFF));
        assert!(!is_in("?reconcile=", RECONCILE, OFF));
        assert!(!is_in("", RECONCILE, OFF));
    }

    #[test]
    fn the_switches_do_not_collide() {
        // Every switch in the family has to be independent: turning one
        // off must not turn another on, and the whole family has to be
        // expressible in one URL.
        let all = format!("?{DESYNC}=3&{RECONCILE}=0&{OTHERS}=0&{EDIT}=0");
        assert_eq!(number_in(&all, DESYNC), Some(3.0));
        assert!(is_in(&all, RECONCILE, OFF));
        assert!(is_in(&all, OTHERS, OFF));
        assert!(is_in(&all, EDIT, OFF));
        assert!(!is_in(&all, DESYNC, OFF));
    }
}
