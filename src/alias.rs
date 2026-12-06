//! A test value that is unique in the run.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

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

    /// Returns the unique base name for this alias.
    pub fn name(&self) -> &str {
        &self.0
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

/// A cache of aliases, keyed by role name.
///
/// A call returns the same value for the same role name. The first call
/// creates the alias. Later calls reuse it. Clone the cache to use it in
/// several places. Clones share the same map.
///
/// ```
/// use ewe_specs::CachedAlias;
///
/// let aliases = CachedAlias::new();
/// let first = aliases.alias("owner");
/// let second = aliases.alias("owner");
///
/// assert_eq!(first, second);
/// assert_ne!(first, aliases.alias("other"));
/// ```
///
/// Use one cache for each test case. Do not share a cache between test cases.
/// A shared cache gives the same data to two tests.
#[derive(Clone, Debug, Default)]
pub struct CachedAlias {
    aliases: Arc<Mutex<HashMap<String, Alias>>>,
}

impl CachedAlias {
    /// Creates an empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the unique base name for `name`.
    ///
    /// The first call creates the alias. A later call returns the same value.
    ///
    /// # Panics
    ///
    /// Panics when a thread panicked while it held the lock.
    pub fn alias(&self, name: &str) -> String {
        self.cached(name).name().to_owned()
    }

    /// Returns an email address for `name` at `domain`.
    pub fn email(&self, name: &str, domain: &str) -> String {
        self.cached(name).email(domain)
    }

    /// Returns the correct secret for `name`.
    pub fn secret(&self, name: &str) -> String {
        self.cached(name).secret()
    }

    /// Returns an incorrect secret for `name`.
    pub fn wrong_secret(&self, name: &str) -> String {
        self.cached(name).wrong_secret()
    }

    fn cached(&self, name: &str) -> Alias {
        let mut aliases = self
            .aliases
            .lock()
            .expect("the alias cache is not poisoned");
        aliases
            .entry(name.to_owned())
            .or_insert_with(|| Alias::new(name))
            .clone()
    }
}
