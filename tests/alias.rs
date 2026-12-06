//! Alias tests: each alias gives unique test values in the run.

use ewe_specs::Alias;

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
