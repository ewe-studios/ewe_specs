//! A test value that is unique in the run.

use std::sync::atomic::{AtomicU64, Ordering};

/// A test value that is unique in the run.
///
/// Create one alias for each role in the scenario DSL. The alias gives a name,
/// an email address, the correct secret, and an incorrect secret.
///
/// ```
/// use ewe_specs::Alias;
///
/// let alias = Alias::new("owner");
/// let address = alias.email("example.test");
/// let secret = alias.secret();
/// let wrong_secret = alias.wrong_secret();
///
/// assert!(address.ends_with("@example.test"));
/// assert!(secret.ends_with("-secret"));
/// assert!(wrong_secret.ends_with("-wrong"));
/// ```
///
/// Each call to [`Alias::new`] returns a new suffix, so two test cases never
/// collide. The suffix is unique inside the process. For separate worker
/// processes, add the process identifier to the role name.
///
/// A fixed literal is correct only when the literal is the behaviour: a
/// boundary, a format rule, or the exact case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alias(String);

impl Alias {
    /// Creates an alias with the role name `name` and a new suffix.
    ///
    /// The role name helps a person read the test value. The suffix makes the
    /// value unique in the run.
    pub fn new(name: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let suffix = NEXT.fetch_add(1, Ordering::Relaxed);
        Self(format!("{name}-{suffix}"))
    }

    /// Returns an email address for this alias at `domain`.
    pub fn email(&self, domain: &str) -> String {
        format!("{}@{domain}", self.0)
    }

    /// Returns the correct secret for this alias.
    pub fn secret(&self) -> String {
        format!("{}-secret", self.0)
    }

    /// Returns an incorrect secret for this alias.
    pub fn wrong_secret(&self) -> String {
        format!("{}-wrong", self.0)
    }
}
