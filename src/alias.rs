//! A stable identity for a test role.

use rand_core::TryRng;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

#[cfg(feature = "get_random_rng")]
use getrandom::SysRng;
#[cfg(feature = "get_random_rng")]
type DefaultSource = SysRng;
#[cfg(not(feature = "get_random_rng"))]
type DefaultSource = ();

/// A stable identity for a test role.
///
/// Request each identity through [`CachedAlias::identity`]. The alias gives a name,
/// an email address, the correct secret, and an incorrect secret.
///
/// ```
/// use ewe_specs::{AliasGenerator, CachedAlias};
/// use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};
///
/// let source = AliasGenerator::with_rng(ChaCha8Rng::seed_from_u64(42));
/// let aliases = CachedAlias::with_generator(source);
/// let alias = aliases.identity("owner");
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
///
/// Callers cannot create an identity outside the cache.
///
/// ```compile_fail,E0624
/// let owner = ewe_specs::Alias::new("owner", 42, 0);
/// ```
///
/// ```compile_fail,E0603
/// let owner = ewe_specs::Alias("owner".to_owned());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alias(String);

impl Alias {
    fn new(role: &str, random: u128, count: u64) -> Self {
        Self(format!("{role}-{random:032x}-{count:x}"))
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
/// let other = CachedAlias::with_generator(replay());
/// assert_eq!(cache.identity("owner"), other.identity("owner"));
/// ```
///
/// Only the cache can ask a generator to allocate an identity.
///
/// ```compile_fail,E0624
/// use ewe_specs::AliasGenerator;
/// use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};
///
/// let generator = AliasGenerator::with_rng(ChaCha8Rng::seed_from_u64(42));
/// let owner = generator.alias("owner");
/// ```
pub struct AliasGenerator<R = DefaultSource> {
    initial: Mutex<Option<R>>,
    sequence: OnceLock<Arc<Mutex<Sequence<R>>>>,
}

impl<R> AliasGenerator<R> {
    // A static generator cannot allocate its shared sequence until first use.
    fn sequence(&self) -> &Arc<Mutex<Sequence<R>>> {
        self.sequence.get_or_init(|| {
            let rng = self
                .initial
                .lock()
                .expect("alias source lock poisoned")
                .take()
                .expect("an uninitialized generator has a source");
            Arc::new(Mutex::new(Sequence { rng, next: 0 }))
        })
    }
}

impl<R> Clone for AliasGenerator<R> {
    fn clone(&self) -> Self {
        Self {
            initial: Mutex::new(None),
            sequence: OnceLock::from(Arc::clone(self.sequence())),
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
    pub const fn new() -> Self {
        Self::with_rng(SysRng)
    }
}

impl<R: TryRng> AliasGenerator<R> {
    /// Starts an independent sequence with the supplied random number generator.
    /// A static generator can supply separate caches when the source supports constant initialization.
    pub const fn with_rng(rng: R) -> Self {
        Self {
            initial: Mutex::new(Some(rng)),
            sequence: OnceLock::new(),
        }
    }

    fn alias(&self, name: &str) -> Alias {
        let mut sequence = self
            .sequence()
            .lock()
            .expect("alias generator lock poisoned");
        let count = sequence.next;
        sequence.next = count.checked_add(1).expect("alias counter exhausted");
        let mut bytes = [0; 16];
        sequence
            .rng
            .try_fill_bytes(&mut bytes)
            .expect("cannot generate alias randomness");
        Alias::new(name, u128::from_be_bytes(bytes), count)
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
/// Every cache requires an explicit generator, including with `get_random_rng`.
///
/// ```compile_fail,E0599
/// let cache = ewe_specs::CachedAlias::new();
/// ```
///
/// ```compile_fail,E0599
/// let cache = ewe_specs::CachedAlias::default();
/// ```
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
        self.identity(name).0
    }

    /// Returns an email address for `name` at `domain`.
    pub fn email(&self, name: &str, domain: &str) -> String {
        self.identity(name).email(domain)
    }

    /// Returns the correct secret for `name`.
    pub fn secret(&self, name: &str) -> String {
        self.identity(name).secret()
    }

    /// Returns an incorrect secret for `name`.
    pub fn wrong_secret(&self, name: &str) -> String {
        self.identity(name).wrong_secret()
    }

    /// Returns a clone of the identity for this role. Only the first lookup allocates it.
    ///
    /// # Panics
    ///
    /// Panics on a random source failure, counter exhaustion or a poisoned lock.
    pub fn identity(&self, name: &str) -> Alias {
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
