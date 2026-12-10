# ewe_specs

[![CI](https://github.com/ewe-studios/ewe_specs/actions/workflows/check.yaml/badge.svg?branch=master)](https://github.com/ewe-studios/ewe_specs/actions/workflows/check.yaml)
[![crates.io](https://img.shields.io/crates/v/ewe_specs.svg)](https://crates.io/crates/ewe_specs)
[![docs.rs](https://docs.rs/ewe_specs/badge.svg)](https://docs.rs/ewe_specs)
[![license](https://img.shields.io/crates/l/ewe_specs.svg)](LICENSE)

A small specification-by-example test framework for Rust.

Write each scenario as a method on a specification struct. The `#[specification]`
attribute gives the struct a `run` method and defines a macro. That macro turns
each scenario into one Rust test. `cargo test` runs one case for every scenario,
for every protocol driver or fixture.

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

`Alias` gives each test case its own values. Create one alias for each role in the DSL.
The alias gives a name, an email address, the correct secret, and an incorrect secret.
Each call to `Alias::new` returns a new suffix.

The DSL makes the alias once. The scenario names the role. The DSL maps the role to the value.

```rust
use ewe_specs::Alias;

pub trait SignUp {
    fn register(&mut self, address: String, secret: String);
}

pub struct SignUpDsl<'a, D> {
    protocol_driver: &'a mut D,
    alias: Alias,
    correct_secret: String,
    incorrect_secret: String,
}

impl<'a, D: SignUp> SignUpDsl<'a, D> {
    pub fn new(protocol_driver: &'a mut D) -> Self {
        let alias = Alias::new("person");
        Self {
            protocol_driver,
            correct_secret: alias.secret(),
            incorrect_secret: alias.wrong_secret(),
            alias,
        }
    }

    pub fn given_i_register(&mut self) {
        self.protocol_driver.register(
            self.alias.email("example.test"),
            self.correct_secret.clone(),
        );
    }

    pub fn when_i_register_with_an_incorrect_secret(&mut self) {
        self.protocol_driver.register(
            self.alias.email("second.example.test"),
            self.incorrect_secret.clone(),
        );
    }
}
```

Do not clean up after a test; use a fresh alias.
The suffix is unique inside the process. For separate worker processes, add the process identifier to the role name.

### Cached alias

`CachedAlias` returns the same value for the same role name. Use one cache for each test case.
The first call creates the alias. Later calls reuse it. Clone the cache to use it in several places.
Clones share the same map.

```rust
use ewe_specs::CachedAlias;

let aliases = CachedAlias::new();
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

Do not share a cache between test cases. A shared cache gives the same data to two tests.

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

A fixture owns the protocol driver and adds setup and shutdown. The generated test calls
`setup` before the scenario and `shutdown` after it. `shutdown` also runs when
the scenario panics, for sync and async scenarios.

```rust
use ewe_specs::{Fixture, specification, scenario};

pub struct HttpFixture {
    protocol_driver: HttpCounter,
}

impl Fixture for HttpFixture {
    type ProtocolDriver = HttpCounter;

    fn setup() -> Self {
        Self {
            protocol_driver: HttpCounter::new("http://localhost:8080"),
        }
    }

    fn protocol_driver(&mut self) -> &mut Self::ProtocolDriver {
        &mut self.protocol_driver
    }

    fn shutdown(self) {
        self.protocol_driver.close();
    }
}

pub struct CounterSpec<'a, F: Fixture> {
    fixture: &'a mut F,
}

#[specification(tests = fixture_counter_tests, fixture)]
impl<'a, F> CounterSpec<'a, F>
where
    F: Fixture,
    F::ProtocolDriver: Counter,
{
    pub fn new(fixture: &'a mut F) -> Self {
        Self { fixture }
    }

    fn protocol_driver(&mut self) -> &mut F::ProtocolDriver {
        self.fixture.protocol_driver()
    }

    #[scenario]
    pub fn starts_at_zero(&mut self) {
        assert_eq!(self.protocol_driver().value(), 0);
    }
}

fixture_counter_tests!(http, HttpFixture);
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

The supported attributes are in `RUNTIME_TEST_ATTRIBUTES` in
`ewe_specs_macros/src/specification.rs`. The list starts with `tokio::test`,
`valtron::test`, `async_std::test`, `actix_rt::test`, `actix_web::test`,
`monoio::test` and `glommio::test`. Add the path of another runtime there when
you need it.

When at least one scenario is `async`, the generated `run` method is `async` as
well.

## Async fixture

Add `async_fixture` to run `AsyncFixture::setup`, `prepare`, the scenario, and
`shutdown` on the scenario's runtime. Each scenario needs an async method and a
runtime test attribute. The generated test uses the same fixture for every step.

`prepare` defaults to success. If it returns an error, the test skips the
scenario, awaits `shutdown`, and reports the error. If preparation or the
scenario panics, the test awaits `shutdown` before resuming the panic.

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

It also defines `counter_spec_tests!`. Each invocation creates a module with one
`#[test]` for each scenario. The test builds a fresh protocol driver, then calls the
scenario.

`#[scenario]` marks a scenario. It has no effect on its own. `#[specification]`
reads it to find the scenarios.

## Rules and limits

- The specification is an inherent impl for a named type. Trait impls are not
  supported.
- A scenario takes `&self` or `&mut self` and nothing else. It cannot take
  arguments, be generic, be `unsafe`, or use an ABI. It cannot be named `run`.
- An async scenario needs exactly one runtime test attribute from the supported
  list. A sync scenario cannot have one. The macro does not add `#[test]` to an
  async test.
- `run` is `async` when at least one scenario is `async`.
- Plain mode needs exactly one generic type parameter: the protocol driver. It does not
  accept lifetime parameters. Use fixture mode when the specification borrows
  its state.
- Invoke the generated test macro in the same module as the specification and
  after the impl. The macro is defined where `#[specification]` expands.
- The protocol driver argument to the test macro must be a type. The constructor
  argument must be an expression that works at module scope, such as
  `ProtocolDriver::new()`.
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
