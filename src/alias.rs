//! A stable identity for a test role.

use rand_core::TryRng;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

#[cfg(feature = "get_random_rng")]
use getrandom::SysRng;
#[cfg(feature = "get_random_rng")]
type DefaultSource = SysRng;
#[cfg(not(feature = "get_random_rng"))]
type DefaultSource = ();

/// A stable identity for a test role.
///
/// Create one alias for each role in the scenario DSL. The alias gives a name,
/// an email address, the correct secret, and an incorrect secret.
///
/// ```
/// use ewe_specs::AliasGenerator;
/// use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};
///
/// let source = AliasGenerator::with_rng(ChaCha8Rng::seed_from_u64(42));
/// let alias = source.alias("owner");
/// let address = alias.email("example.test");
/// let secret = alias.secret();
/// let wrong_secret = alias.wrong_secret();
///
/// assert!(address.ends_with("@example.test"));
/// assert!(secret.ends_with("-secret"));
/// assert!(wrong_secret.ends_with("-wrong"));
/// ```
///
/// System randomness makes collisions across processes very unlikely.
/// Repeated seeds can intentionally produce the same identities.
/// Use [`AliasGenerator`] for replay and [`CachedAlias`] to reuse a role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alias(String);

impl Alias {
    /// Creates an alias with the role name `name` and a new suffix.
    ///
    /// # Panics
    ///
    /// Panics if the operating system cannot provide random bytes.
    #[cfg(feature = "get_random_rng")]
    pub fn new(name: &str) -> Self {
        AliasGenerator::new().alias(name)
    }

    /// Returns the stable base name for this alias.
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

struct Sequence<R> {
    rng: R,
    next: u64,
}

/// A source of fresh test identities. Clones share the random source and counter.
///
/// The optional `get_random_rng` feature provides 128 random bits for each identity.
/// By default, supply a `rand_core` 0.10 `TryRng` to [`Self::with_rng`].
/// Supply a seeded random number generator to repeat a sequence.
/// The seed, generator algorithm and call order must match for replay.
///
/// ```
/// use ewe_specs::{AliasGenerator, CachedAlias};
/// use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};
///
/// let replay = || AliasGenerator::with_rng(ChaCha8Rng::seed_from_u64(42));
/// let cache = CachedAlias::with_generator(replay());
/// assert_eq!(cache.alias("owner"), replay().alias("owner").name());
/// ```
pub struct AliasGenerator<R = DefaultSource> {
    sequence: Arc<Mutex<Sequence<R>>>,
}

impl<R> Clone for AliasGenerator<R> {
    fn clone(&self) -> Self {
        Self {
            sequence: Arc::clone(&self.sequence),
        }
    }
}

impl<R> fmt::Debug for AliasGenerator<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AliasGenerator").finish_non_exhaustive()
    }
}

#[cfg(feature = "get_random_rng")]
impl Default for AliasGenerator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "get_random_rng")]
impl AliasGenerator {
    /// Creates a generator that uses the operating system random source.
    pub fn new() -> Self {
        Self::with_rng(SysRng)
    }
}

impl<R: TryRng> AliasGenerator<R> {
    /// Starts an independent sequence with the supplied random number generator.
    pub fn with_rng(rng: R) -> Self {
        Self {
            sequence: Arc::new(Mutex::new(Sequence { rng, next: 0 })),
        }
    }

    /// Allocates an identity even if this role already has an alias.
    ///
    /// # Panics
    ///
    /// Panics on a random source failure, counter exhaustion or a poisoned lock.
    pub fn alias(&self, name: &str) -> Alias {
        let mut sequence = self.sequence.lock().expect("alias generator lock poisoned");
        let count = sequence.next;
        sequence.next = count.checked_add(1).expect("alias counter exhausted");
        let mut bytes = [0; 16];
        sequence
            .rng
            .try_fill_bytes(&mut bytes)
            .expect("cannot generate alias randomness");
        let random = u128::from_be_bytes(bytes);
        Alias(format!("{name}-{random:032x}-{count:x}"))
    }
}

/// A cache of aliases, keyed by role name.
///
/// A call returns the same value for the same role name. The first call
/// creates the alias. Later calls reuse it. Clone the cache to use it in
/// several places. Clones share the same map.
///
/// ```
/// use ewe_specs::{AliasGenerator, CachedAlias};
/// use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};
///
/// let source = AliasGenerator::with_rng(ChaCha8Rng::seed_from_u64(42));
/// let aliases = CachedAlias::with_generator(source);
/// let first = aliases.alias("owner");
/// let second = aliases.alias("owner");
///
/// assert_eq!(first, second);
/// assert_ne!(first, aliases.alias("other"));
/// ```
///
/// Use one cache for each test case. Do not share a cache between test cases.
/// A shared cache gives the same data to two tests.
#[derive(Debug)]
pub struct CachedAlias<R = DefaultSource> {
    generator: AliasGenerator<R>,
    aliases: Arc<Mutex<HashMap<String, Alias>>>,
}

impl<R> Clone for CachedAlias<R> {
    fn clone(&self) -> Self {
        Self {
            generator: self.generator.clone(),
            aliases: Arc::clone(&self.aliases),
        }
    }
}

#[cfg(feature = "get_random_rng")]
impl Default for CachedAlias {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "get_random_rng")]
impl CachedAlias {
    /// Creates an empty cache.
    pub fn new() -> Self {
        Self::with_generator(AliasGenerator::new())
    }
}

impl<R: TryRng> CachedAlias<R> {
    /// Creates an empty cache. Only a new role advances the generator.
    pub fn with_generator(generator: AliasGenerator<R>) -> Self {
        Self {
            generator,
            aliases: Arc::default(),
        }
    }

    /// Returns the stable base name for `name`.
    ///
    /// The first call creates the alias. A later call returns the same value.
    ///
    /// # Panics
    ///
    /// Panics on a poisoned lock or a failure to generate a new identity.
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
            .or_insert_with(|| self.generator.alias(name))
            .clone()
    }
}
