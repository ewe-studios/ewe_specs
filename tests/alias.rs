//! Alias tests: each alias gives unique test values in the run.

use ewe_specs::{Alias, CachedAlias};

#[test]
fn each_alias_gets_a_new_suffix() {
    let first = Alias::new("owner");
    let second = Alias::new("owner");

    assert_ne!(first.email("example.test"), second.email("example.test"));
    assert_ne!(first.secret(), second.secret());
}

#[test]
fn each_role_gets_a_clear_value() {
    let alias = Alias::new("owner");

    assert!(alias.email("example.test").ends_with("@example.test"));
    assert!(alias.secret().ends_with("-secret"));
    assert!(alias.wrong_secret().ends_with("-wrong"));
    assert_ne!(alias.secret(), alias.wrong_secret());
}

#[test]
fn alias_name_is_stable() {
    let alias = Alias::new("owner");

    assert_eq!(alias.name(), alias.name());
    assert!(alias.name().starts_with("owner-"));
}

#[test]
fn cached_alias_returns_the_same_value_for_one_name() {
    let aliases = CachedAlias::new();

    assert_eq!(aliases.alias("owner"), aliases.alias("owner"));
    assert!(aliases.alias("owner").starts_with("owner-"));
    assert_eq!(
        aliases.email("owner", "example.test"),
        aliases.email("owner", "example.test")
    );
    assert_eq!(aliases.secret("owner"), aliases.secret("owner"));
    assert_eq!(aliases.wrong_secret("owner"), aliases.wrong_secret("owner"));
}

#[test]
fn cached_alias_separates_names() {
    let aliases = CachedAlias::new();

    assert_ne!(aliases.alias("first"), aliases.alias("second"));
    assert_ne!(
        aliases.email("first", "example.test"),
        aliases.email("second", "example.test")
    );
    assert_ne!(aliases.secret("first"), aliases.secret("second"));
}

#[test]
fn cloned_caches_share_values() {
    let aliases = CachedAlias::new();
    let other = aliases.clone();

    assert_eq!(aliases.alias("alex"), other.alias("alex"));
    assert_eq!(
        aliases.email("alex", "example.test"),
        other.email("alex", "example.test")
    );
    assert_eq!(aliases.secret("alex"), other.secret("alex"));
    assert_eq!(aliases.wrong_secret("alex"), other.wrong_secret("alex"));
}

#[test]
fn cached_alias_is_shared_across_threads() {
    use std::sync::Arc;
    use std::thread;

    let aliases = Arc::new(CachedAlias::new());
    let mut handles = Vec::new();

    for _ in 0..8 {
        let aliases = Arc::clone(&aliases);
        handles.push(thread::spawn(move || {
            aliases.email("owner", "example.test")
        }));
    }

    let values: Vec<String> = handles
        .into_iter()
        .map(|handle| handle.join().expect("the worker finishes"))
        .collect();

    assert!(values.windows(2).all(|pair| pair[0] == pair[1]));
}
