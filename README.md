# ewe_specs

[![CI](https://github.com/ewe-studios/ewe_specs/actions/workflows/check.yaml/badge.svg?branch=master)](https://github.com/ewe-studios/ewe_specs/actions/workflows/check.yaml)
[![crates.io](https://img.shields.io/crates/v/ewe_specs.svg)](https://crates.io/crates/ewe_specs)
[![docs.rs](https://docs.rs/ewe_specs/badge.svg)](https://docs.rs/ewe_specs)
[![license](https://img.shields.io/crates/l/ewe_specs.svg)](LICENSE)

A small specification-by-example test framework for Rust.

Mark each scenario method with `#[scenario]`. Put `#[specification(tests = counter_tests)]`
on the implementation to add a `run` method and define the `counter_tests!` macro.
Each call to that macro registers one Rust test per scenario for a protocol driver or fixture.

See [Test macro names](#test-macro-names) for the call forms or go to [Async fixture](#async-fixture).

## Install

```sh
cargo add --dev ewe_specs
```

The crate needs Rust 1.85 or newer.

## Protocol driver and business interface

The business interface is the production contract. It defines the behaviours of the system.
The protocol driver is the test adapter. It drives the system under test for the executable spec.

They can be the same type:

```rust
struct InProcessCounter {
    value: u32,
}

impl Counter for InProcessCounter {
    // ...
}

// The business implementation is the protocol driver.
counter_spec_tests!(in_process, InProcessCounter, InProcessCounter::new());
```

They can be different types:

```rust
struct HttpCounterDriver {
    client: HttpClient,
}

impl Counter for HttpCounterDriver {
    fn value(&self) -> u32 {
        self.client.get("/value")
    }

    fn increment(&mut self) {
        self.client.post("/increment");
    }
}

// The protocol driver maps HTTP to the business interface.
counter_spec_tests!(http, HttpCounterDriver, HttpCounterDriver::new(BASE_URL));
```

The spec needs the behaviours, not the type identity. The business interface stays the production contract.
Do not put test-only operations in the business interface. Database inspection and failure injection are
protocol or fixture concerns, not production behaviours.

## Where the code lives

The service trait, the domain types, and the production implementation live in `src/`.
The spec, the protocol trait, the protocol driver, the DSL, and the test values live in `tests/`.

```text
src/
└── counter.rs          # Counter, MemoryCounter, domain types
tests/
└── counter_spec.rs     # CounterSpec, CounterProtocol, HttpCounterDriver, DSL
```

`src/` never holds `#[scenario]`, `#[specification]`, a protocol driver, a protocol trait, a DSL, or test values for the system under test.
`tests/` uses the service trait from `src/`.

## Test values

### Migrate from version 0.4.2

Replace `Alias::new("owner")` with `aliases.identity("owner")`. Only a cache can create an identity.
The public `Alias` type lets callers keep, clone and use the identity.
Use `aliases.alias("owner")` when you only need the name string.
The default configuration now requires an explicit random number generator.
Use [a caller-supplied source](#choose-an-alias-generator) to avoid the optional `getrandom` dependency.

### Choose an alias generator

`AliasGenerator` owns its random number generator and counter. Clones share one sequence.
Independent generators have independent counters. No test changes a global counter.
`AliasGenerator::with_rng` accepts any `rand_core` 0.10 `TryRng` source.
An allocation fails explicitly if the source fails or the counter reaches its limit.

The default configuration has no `getrandom` dependency. Supply a generator instance directly.
For example, a project that already uses `foundation_compact` can supply its own source.

```rust
use ewe_specs::{AliasGenerator, CachedAlias};
use foundation_compact::rng::SysRng;

let generator = AliasGenerator::with_rng(SysRng);
let aliases = CachedAlias::with_generator(generator);
let owner = aliases.identity("owner");
assert_eq!(owner.email("example.test"), aliases.email("owner", "example.test"));
```

### Local generators

The same constructor accepts a seed that the caller supplies at runtime.
This example uses the seeded generator from `foundation_compact`.

```rust
use ewe_specs::{AliasGenerator, CachedAlias};
use foundation_compact::rng::{SmallRng, SeedableRng};

fn local_cache(seed: u64) -> CachedAlias<SmallRng> {
    let generator = AliasGenerator::with_rng(SmallRng::seed_from_u64(seed));
    CachedAlias::with_generator(generator)
}

assert_eq!(local_cache(42).identity("owner"), local_cache(42).identity("owner"));
```

Replay requires the same generator algorithm, seed and call order.
Two tests with the same seed can produce identical identities. Isolate their external data.
Use independent generators for concurrent tests when the allocation order matters.

### Enable system randomness

Add `features = ["get_random_rng"]` to enable `AliasGenerator::new` and its default constructor.
In every configuration, replace `CachedAlias::new()` and `CachedAlias::default()` with `CachedAlias::with_generator(generator)`.
The following example uses this feature.

`Alias` gives each test case its own values. Create one alias for each role in the DSL.
The alias gives a name, an email address, the correct secret, and an incorrect secret.
With `get_random_rng`, each new role uses 128 fresh random bits from the system.
Independent processes can still produce the same suffix, although this outcome is very unlikely.
Keep role names short enough for the email address. The suffix uses at most 50 characters.
Use the derived secrets only as test data.

The DSL makes the alias once. The scenario names the role. The DSL maps the role to the value.

```rust
use ewe_specs::{AliasGenerator, CachedAlias};

pub trait SignUp {
    fn register(&mut self, address: String, secret: String);
}

pub struct SignUpDsl<'a, D> {
    protocol_driver: &'a mut D,
    aliases: CachedAlias,
}

impl<'a, D: SignUp> SignUpDsl<'a, D> {
    pub fn new(protocol_driver: &'a mut D) -> Self {
        Self {
            protocol_driver,
            aliases: CachedAlias::with_generator(AliasGenerator::new()),
        }
    }

    pub fn given_i_register(&mut self) {
        self.protocol_driver.register(
            self.aliases.email("person", "example.test"),
            self.aliases.secret("person"),
        );
    }

    pub fn when_i_register_with_an_incorrect_secret(&mut self) {
        self.protocol_driver.register(
            self.aliases.email("person", "second.example.test"),
            self.aliases.wrong_secret("person"),
        );
    }
}
```

Use a fresh alias for each role. Clean up any external resources that the test owns.

### Cached alias

This example supplies a system generator through `get_random_rng`.

`CachedAlias` returns the same value for the same role name. Use one cache for each test case.
The first call creates the alias. Later calls reuse it. Clone the cache to use it in several places.
Clones share the same map.

```rust
use ewe_specs::{AliasGenerator, CachedAlias};

let aliases = CachedAlias::with_generator(AliasGenerator::new());
let other = aliases.clone();
let owner = aliases.alias("owner");
let address = aliases.email("owner", "example.test");
let secret = aliases.secret("owner");

assert_eq!(owner, aliases.alias("owner"));
assert_eq!(owner, other.alias("owner"));
assert_eq!(address, other.email("owner", "example.test"));
assert_eq!(secret, other.secret("owner"));
assert_ne!(owner, aliases.alias("other"));
```

### Static generators

Use a static generator when its source supports constant initialization.
The first clone or allocation initializes the shared sequence. Each scenario creates its own cache.

```rust
use ewe_specs::{AliasGenerator, CachedAlias};
use foundation_compact::rng::SysRng;

static GENERATOR: AliasGenerator<SysRng> = AliasGenerator::with_rng(SysRng);

let aliases = CachedAlias::with_generator(GENERATOR.clone());
let owner = aliases.identity("owner");
```

With `get_random_rng`, you can also declare `static GENERATOR: AliasGenerator = AliasGenerator::new();`.
A `const` binding can create a separate value at each use. Use `static` for shared state.

## Plain protocol driver

A plain specification owns its protocol driver. The generated test builds a fresh protocol driver
for each case.

```rust
use ewe_specs::{specification, scenario};

pub trait Counter {
    fn value(&self) -> u32;
    fn increment(&mut self);
}

pub struct MemoryCounter {
    value: u32,
}

impl MemoryCounter {
    pub fn new() -> Self {
        Self { value: 0 }
    }
}

impl Counter for MemoryCounter {
    fn value(&self) -> u32 {
        self.value
    }

    fn increment(&mut self) {
        self.value += 1;
    }
}

pub struct CounterSpec<D> {
    protocol_driver: D,
}

#[specification(tests = counter_spec_tests)]
impl<D> CounterSpec<D>
where
    D: Counter,
{
    pub fn new(protocol_driver: D) -> Self {
        Self { protocol_driver }
    }

    #[scenario]
    pub fn starts_at_zero(&mut self) {
        assert_eq!(self.protocol_driver.value(), 0);
    }

    #[scenario]
    pub fn increments_by_one(&mut self) {
        self.protocol_driver.increment();
        assert_eq!(self.protocol_driver.value(), 1);
    }
}

counter_spec_tests!(memory, MemoryCounter, MemoryCounter::new());
```

Use the same specification with another protocol driver:

```rust
counter_spec_tests!(http, HttpCounter, HttpCounter::new("http://localhost:8080"));
```

`cargo test` then runs four cases: two scenarios for each protocol driver.

## Concrete protocol driver

A plain spec can be concrete. It then holds a concrete protocol driver and has no generic
parameter. The test macro takes `(module, make)`.

```rust
struct OwnershipSpec {
    protocol_driver: AcmeDriver,
}

#[specification(tests = ownership_spec_tests)]
impl OwnershipSpec {
    pub fn new(protocol_driver: AcmeDriver) -> Self {
        Self { protocol_driver }
    }

    #[scenario]
    pub fn starts_at_zero(&mut self) {
        assert_eq!(self.protocol_driver.value(), 0);
    }
}

ownership_spec_tests!(acme, AcmeDriver::new());
```

Use a concrete spec when the protocol driver is the feature's test double and the spec
does not need to run against several protocol drivers.

## Scenario DSL

A scenario reads as the Gherkin. Put the business words in a DSL. The DSL holds
the service (the production trait) and the state that the steps produce. The
scenario calls the DSL, and the DSL calls the service.

```rust
pub struct CounterSpec<S> {
    service: S,
}

#[specification(tests = counter_spec_tests)]
impl<S> CounterSpec<S>
where
    S: Counter,
{
    pub fn new(service: S) -> Self {
        Self { service }
    }

    #[scenario]
    pub fn increments_by_one(&mut self) {
        let mut dsl = CounterDsl {
            service: &mut self.service,
            before: 0,
        };
        dsl.given_the_counter_starts_at_zero();
        dsl.when_i_increment_it_once();
        dsl.then_the_counter_reads_one();

        struct CounterDsl<'a, S> {
            service: &'a mut S,
            before: u32,
        }

        impl<'a, S: Counter> CounterDsl<'a, S> {
            fn given_the_counter_starts_at_zero(&mut self) {
                self.before = self.service.value();
                assert_eq!(self.before, 0);
            }

            fn when_i_increment_it_once(&mut self) {
                self.service.increment();
            }

            fn then_the_counter_reads_one(&mut self) {
                assert_eq!(self.service.value(), self.before + 1);
            }
        }
    }
}

counter_spec_tests!(acme, MemoryCounter, MemoryCounter::new());
```

The DSL is local to the scenario. Rust items are visible in the whole block, so
the struct and its `impl` can sit below the calls. Move the same struct to the
module level when several scenarios share the steps.

The service is the production trait (`S: Counter`). The DSL does not know about
the test double. The test macro supplies the concrete implementation.

## Fixture

A `Fixture` owns the protocol driver. Add `fixture` to the specification attribute.
The generated test calls synchronous `setup`, then `prepare`, before it creates the specification.
It runs the sync or async scenario and calls synchronous `shutdown`.
`prepare` returns `Result<(), Box<dyn std::error::Error + Send + Sync>>` and defaults to `Ok(())`.
Override `prepare` to set up the existing fixture for the scenario.

If `prepare` returns an error, the test skips specification construction and the scenario.
It calls `shutdown` once and reports the preparation error.
After a preparation or scenario panic, the test calls `shutdown` before resuming the panic.

For setup, preparation, or shutdown that needs to await work, use [Async fixture](#async-fixture).

This example uses both kinds of scenario. Add Tokio with `cargo add --dev tokio --features macros,rt`.

```rust
use ewe_specs::{Fixture, scenario, specification};

struct CounterFixture(u32);

impl Fixture for CounterFixture {
    type ProtocolDriver = u32;

    fn setup() -> Self {
        Self(0)
    }

    fn prepare(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.0 = 1;
        Ok(())
    }

    fn protocol_driver(&mut self) -> &mut u32 {
        &mut self.0
    }

    fn shutdown(self) {}
}

struct CounterSpec<'a, F>(&'a mut F);

#[specification(tests = fixture_counter_tests, fixture)]
impl<'a, F: Fixture<ProtocolDriver = u32>> CounterSpec<'a, F> {
    fn new(fixture: &'a mut F) -> Self {
        Self(fixture)
    }

    #[scenario]
    fn starts_at_one(&mut self) {
        assert_eq!(*self.0.protocol_driver(), 1);
    }

    #[scenario]
    #[tokio::test]
    async fn reads_prepared_value_after_yield(&mut self) {
        tokio::task::yield_now().await;
        assert_eq!(*self.0.protocol_driver(), 1);
    }
}

fixture_counter_tests!(memory, CounterFixture);
```

## Async scenarios

A scenario can be `async`. It then needs a runtime test attribute from the
macro's supported list. The macro moves the attribute to the generated test and
does not add `#[test]`. The runtime of the attribute runs the test.

```rust
use ewe_specs::{specification, scenario};

pub struct CounterSpec<D> {
    protocol_driver: D,
}

#[specification(tests = counter_spec_tests)]
impl<D> CounterSpec<D>
where
    D: AsyncCounter,
{
    pub fn new(protocol_driver: D) -> Self {
        Self { protocol_driver }
    }

    #[scenario]
    #[tokio::test]
    pub async fn increments_when_asked(&mut self) {
        self.protocol_driver.increment().await;
        assert_eq!(self.protocol_driver.value().await, 1);
    }
}

counter_spec_tests!(memory, MemoryCounter, MemoryCounter::new());
```

The [macro parser](ewe_specs_macros/src/specification.rs) accepts `tokio::test`,
`valtron::test`, `async_std::test`, `actix_rt::test`, `actix_web::test`,
`monoio::test`, `glommio::test`, and `smol_potat::test`.

When at least one scenario is `async`, the generated `run` method is `async` as
well.

### Use Smol

Add Smol's test attribute to your project's development dependencies.

```sh
cargo add --dev smol-potat@1.1.2
```

The test attribute needs no additional feature. If a test calls Smol's API,
also run `cargo add --dev smol@2.0.2`.

Choose Smol explicitly for each asynchronous scenario. For example, use this
method in the counter specification above.

```rust
#[scenario]
#[smol_potat::test]
pub async fn increments_when_asked(&mut self) {
    self.protocol_driver.increment().await;
    assert_eq!(self.protocol_driver.value().await, 1);
}
```

The generated test uses the runtime selected by that attribute.
The attribute also works with synchronous fixtures and `async_fixture` specifications.

## Async fixture

Use `#[specification(tests = async_counter_tests, async_fixture)]` to define
`async_counter_tests!` for an `AsyncFixture`. Mark each async method with `#[scenario]`
and exactly one [runtime test attribute](#async-scenarios), such as `#[tokio::test]`.
The macro moves the runtime attribute to the generated test. The test uses that
runtime and one fixture for `setup`, `prepare`, the scenario, and `shutdown`.

`prepare` defaults to success. If it returns an error, the test skips the
scenario, awaits `shutdown`, and reports the error. If preparation or the
scenario panics, the test awaits `shutdown` before resuming the panic.

For this example, add Tokio with `cargo add --dev tokio --features macros,rt`.

```rust
use ewe_specs::{AsyncFixture, scenario, specification};

struct CounterFixture(u32);

impl AsyncFixture for CounterFixture {
    type ProtocolDriver = u32;

    async fn setup() -> Self {
        Self(0)
    }

    async fn prepare(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        tokio::task::yield_now().await;
        self.0 = 1;
        Ok(())
    }

    fn protocol_driver(&mut self) -> &mut u32 {
        &mut self.0
    }

    async fn shutdown(self) {}
}

struct CounterSpec<'a, F>(&'a mut F);

#[specification(tests = async_counter_tests, async_fixture)]
impl<'a, F: AsyncFixture<ProtocolDriver = u32>> CounterSpec<'a, F> {
    fn new(fixture: &'a mut F) -> Self {
        Self(fixture)
    }

    #[scenario]
    #[tokio::test]
    async fn starts_at_one(&mut self) {
        assert_eq!(*self.0.protocol_driver(), 1);
    }
}

async_counter_tests!(counter, CounterFixture);
```

Call `async_counter_tests!(counter, CounterFixture)` after the implementation in the same module.
`counter` names the generated test module and `CounterFixture` is the fixture type.
Run the generated test with `cargo test counter::starts_at_one`.

## How it works

For a plain specification, `#[specification(tests = counter_spec_tests)]` adds:

```rust
impl<D> CounterSpec<D>
where
    D: Counter,
{
    /// Runs every scenario in the order it is declared.
    pub fn run(&mut self) {
        self.starts_at_zero();
        self.increments_by_one();
    }
}
```

It also defines `counter_spec_tests!`. Each invocation creates a module. For the
synchronous scenarios shown here, the module contains a `#[test]` for each method.
Each test builds a fresh protocol driver and calls its scenario.

`#[scenario]` marks a scenario. It has no effect on its own. `#[specification]`
reads it to find the scenarios.

### Test macro names

Choose a Rust identifier for `tests = ...`. Names such as `counter_spec_tests`
use the optional `_tests` suffix. The name selects the macro you call.
The first argument names the generated test module. Each test keeps its scenario method name.

| Specification mode | Example call |
| --- | --- |
| Plain, generic protocol driver | `counter_spec_tests!(memory, MemoryCounter, MemoryCounter::new());` |
| Plain, concrete protocol driver | `ownership_spec_tests!(acme, AcmeDriver::new());` |
| `fixture` | `fixture_counter_tests!(memory, CounterFixture);` |
| `async_fixture` | `async_counter_tests!(counter, CounterFixture);` |

Call the same macro with a different module name for each additional protocol driver or fixture.

## Rules and limits

- The specification is an inherent impl for a named type. Trait impls are not
  supported.
- A scenario takes `&self` or `&mut self` and nothing else. It cannot take
  arguments, be generic, be `unsafe`, or use an ABI. It cannot be named `run`.
- An async scenario needs exactly one runtime test attribute from the supported
  list. A sync scenario cannot have one. The macro does not add `#[test]` to an
  async test.
- `run` is `async` when at least one scenario is `async`.
- Plain mode accepts a concrete type or one type parameter for the protocol driver.
  Choose `fixture` or `async_fixture` for a specification that borrows its fixture.
- Choose one fixture mode per specification. `async_fixture` requires every scenario to be async.
- Invoke the generated test macro in the same module as the specification and
  after the impl. The macro is defined where `#[specification]` expands.
- In plain mode, the constructor argument is an expression such as `ProtocolDriver::new()`.
  The generic call also takes a protocol driver type. Fixture calls take a fixture type.
- A `#[cfg]` on a scenario follows the scenario into the generated test and
  `run`. Put a `#[cfg]` that covers the whole specification above
  `#[specification]`.
- Fixture `shutdown` does not run under `panic = "abort"`, because the test
  cannot catch the panic.
- Rust runs tests in parallel by default. Each case has its own fixture or
  protocol driver, but a fixture that uses a fixed port or path must avoid collisions.

## Releasing

The repository publishes with
[release-plz](https://release-plz.dev/). A push to `master` runs the checks
workflow. When the checks pass, the release workflow publishes every crate whose
version is not on crates.io yet, then opens the next release pull request.

The repository needs these secrets:

| Secret | Use |
| --- | --- |
| `CARGO_REGISTRY_TOKEN` | A crates.io API token with publish rights. Required. |
| `RELEASE_PLZ_TOKEN` | Optional personal access token. Without it, the release pull request gets no CI run. |

## License

Licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE).
