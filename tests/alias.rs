//! Verify identities, cache scope and deterministic replay.

use ewe_specs::{Alias, AliasGenerator, CachedAlias};
use rand_chacha::{
    ChaCha8Rng,
    rand_core::{SeedableRng, TryRng},
};

#[cfg(feature = "get_random_rng")]
#[test]
fn each_alias_gets_a_new_suffix() {
    let first = CachedAlias::with_generator(AliasGenerator::new()).identity("owner");
    let second = CachedAlias::with_generator(AliasGenerator::new()).identity("owner");

    assert_ne!(first.email("example.test"), second.email("example.test"));
    assert_ne!(first.secret(), second.secret());
}

#[test]
fn each_role_gets_a_clear_value() {
    let alias = CachedAlias::with_generator(seeded()).identity("owner");

    assert!(alias.email("example.test").ends_with("@example.test"));
    assert!(alias.secret().ends_with("-secret"));
    assert!(alias.wrong_secret().ends_with("-wrong"));
    assert_ne!(alias.secret(), alias.wrong_secret());
}

#[test]
fn alias_name_is_stable() {
    let cache = CachedAlias::with_generator(seeded());
    let alias: Alias = cache.identity("owner");
    assert_eq!(alias, cache.identity("owner"));
    assert_eq!(alias, cache.clone().identity("owner"));
    assert_eq!(alias.name(), cache.alias("owner"));
    assert!(alias.name().starts_with("owner-"));
}

#[test]
fn cached_alias_returns_the_same_value_for_one_name() {
    let aliases = CachedAlias::with_generator(seeded());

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
    let aliases = CachedAlias::with_generator(seeded());

    assert_ne!(aliases.alias("first"), aliases.alias("second"));
    assert_ne!(
        aliases.email("first", "example.test"),
        aliases.email("second", "example.test")
    );
    assert_ne!(aliases.secret("first"), aliases.secret("second"));
}

#[test]
fn cloned_caches_share_values() {
    let aliases = CachedAlias::with_generator(seeded());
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

    let aliases = Arc::new(CachedAlias::with_generator(seeded()));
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

fn seeded() -> AliasGenerator<ChaCha8Rng> {
    AliasGenerator::with_rng(ChaCha8Rng::seed_from_u64(42))
}

#[test]
fn runtime_seed_selects_an_independent_sequence() {
    fn local_cache(seed: u64) -> CachedAlias<ChaCha8Rng> {
        CachedAlias::with_generator(AliasGenerator::with_rng(ChaCha8Rng::seed_from_u64(seed)))
    }

    let seed = u64::from(std::process::id());
    let first = local_cache(seed).identity("owner");
    assert_eq!(first, local_cache(seed).identity("owner"));
    assert_ne!(first, local_cache(seed + 1).identity("owner"));
}

#[test]
fn replay_depends_only_on_the_local_sequence() {
    let source = seeded();
    let replay = seeded();
    let first = CachedAlias::with_generator(source.clone()).identity("owner");
    let second = CachedAlias::with_generator(source).identity("owner");
    assert_ne!(first, second);
    assert_eq!(
        first,
        CachedAlias::with_generator(replay.clone()).identity("owner")
    );
    #[cfg(feature = "get_random_rng")]
    let _ = CachedAlias::with_generator(AliasGenerator::new()).identity("owner");
    let _ = CachedAlias::with_generator(seeded()).identity("owner");
    assert_eq!(
        second,
        CachedAlias::with_generator(replay).identity("owner")
    );
}

#[test]
fn cache_misses_alone_consume_the_generator() {
    let source = seeded();
    let cache = CachedAlias::with_generator(source.clone());
    let other = CachedAlias::with_generator(source);
    let replay = seeded();
    let owner = CachedAlias::with_generator(replay.clone()).identity("owner");
    assert_eq!(cache.alias("owner"), owner.name());
    assert_eq!(
        cache.clone().email("owner", "example.test"),
        owner.email("example.test")
    );
    assert_eq!(cache.secret("owner"), owner.secret());
    assert_eq!(cache.wrong_secret("owner"), owner.wrong_secret());
    assert_eq!(
        other.alias("owner"),
        CachedAlias::with_generator(replay).alias("owner")
    );
    assert_ne!(cache.alias("owner"), other.alias("owner"));
    for role in ["owner", "second-owner"] {
        assert!(cache.alias(role).starts_with(&format!("{role}-")));
        assert!(cache.alias(role).len() <= 64);
    }
}

#[test]
fn concurrent_clones_share_one_sequence() {
    let generator = seeded();
    let workers: Vec<_> = (0..8)
        .map(|_| {
            let worker = CachedAlias::with_generator(generator.clone());
            std::thread::spawn(move || worker.alias("owner"))
        })
        .collect();
    let mut actual: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    let replay = seeded();
    let mut expected: Vec<_> = (0..8)
        .map(|_| CachedAlias::with_generator(replay.clone()).alias("owner"))
        .collect();
    expected.sort();
    actual.sort();
    assert_eq!(expected, actual);
}

#[cfg(feature = "get_random_rng")]
#[test]
fn fresh_processes_generate_different_first_aliases() {
    use std::process::{Command, Stdio};
    const PROBE: &str = "EWE_SPECS_ALIAS_CHILD";
    if std::env::var_os(PROBE).is_some() {
        println!(
            "identity={}",
            CachedAlias::with_generator(AliasGenerator::new()).alias("owner")
        );
        return;
    }
    let spawn = || {
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "fresh_processes_generate_different_first_aliases",
                "--nocapture",
            ])
            .env(PROBE, "1")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let children = [spawn(), spawn()];
    let identities = children.map(|child| {
        let result = child.wait_with_output().unwrap();
        assert!(result.status.success());
        let output = String::from_utf8(result.stdout).unwrap();
        output
            .lines()
            .find_map(|line| line.strip_prefix("identity=owner-"))
            .unwrap()
            .to_owned()
    });
    assert_ne!(identities[0], identities[1]);
}

struct TestSource<R>(R);

impl<R: std::io::Read> TryRng for TestSource<R> {
    type Error = std::io::Error;

    fn try_next_u32(&mut self) -> std::io::Result<u32> {
        let mut bytes = [0; 4];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn try_next_u64(&mut self) -> std::io::Result<u64> {
        let mut bytes = [0; 8];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> std::io::Result<()> {
        self.0.read_exact(bytes)
    }
}

#[test]
fn counter_separates_repeated_random_values() {
    let source = AliasGenerator::with_rng(TestSource(std::io::repeat(0)));
    assert_ne!(
        CachedAlias::with_generator(source.clone()).identity("owner"),
        CachedAlias::with_generator(source).identity("owner")
    );
}

#[test]
#[should_panic(expected = "cannot generate alias randomness")]
fn source_failure_stops_allocation() {
    let source = AliasGenerator::with_rng(TestSource(std::io::empty()));
    let _ = CachedAlias::with_generator(source).identity("owner");
}

#[cfg(feature = "get_random_rng")]
#[test]
fn system_generator_needs_no_type_annotation() {
    let cache = CachedAlias::with_generator(AliasGenerator::default());
    assert!(cache.alias("owner").starts_with("owner-"));
}

#[test]
fn static_generator_shares_a_sequence_across_independent_caches() {
    static SOURCE: AliasGenerator<TestSource<&'static [u8]>> =
        AliasGenerator::with_rng(TestSource(&[0; 16 * 8]));
    let handles = [(); 8].map(|_| {
        std::thread::spawn(|| {
            let cache = CachedAlias::with_generator(SOURCE.clone());
            let owner = cache.identity("owner");
            assert_eq!(owner, cache.identity("owner"));
            owner.name().to_owned()
        })
    });
    let owners = handles.map(|handle| handle.join().unwrap());
    assert_eq!(
        owners
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        8
    );
}

#[cfg(feature = "get_random_rng")]
#[test]
fn static_system_generator_supports_separate_caches() {
    static SOURCE: AliasGenerator = AliasGenerator::new();
    let first = CachedAlias::with_generator(SOURCE.clone());
    let second = CachedAlias::with_generator(SOURCE.clone());
    assert_ne!(first.identity("owner"), second.identity("owner"));
}
