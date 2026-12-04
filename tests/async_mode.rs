//! Async scenarios use the runtime test attribute on the scenario.

use std::cell::Cell;

use ewe_specs::{Fixture, specification, scenario};

thread_local! {
    static SHUTDOWNS: Cell<usize> = const { Cell::new(0) };
    static SHOULD_PANIC: Cell<bool> = const { Cell::new(false) };
}

trait AsyncCounter {
    fn value(&self) -> u32;
    fn increment(&mut self);
}

struct Counter {
    value: u32,
}

impl Counter {
    fn new() -> Self {
        Self { value: 0 }
    }
}

impl AsyncCounter for Counter {
    fn value(&self) -> u32 {
        self.value
    }

    fn increment(&mut self) {
        self.value += 1;
    }
}

struct CounterSpec<D> {
    protocol_driver: D,
}

#[specification(tests = async_counter_spec_tests)]
impl<D> CounterSpec<D>
where
    D: AsyncCounter,
{
    pub fn new(protocol_driver: D) -> Self {
        Self { protocol_driver }
    }

    #[scenario]
    #[tokio::test]
    pub async fn starts_at_zero(&mut self) {
        tokio::task::yield_now().await;
        assert_eq!(self.protocol_driver.value(), 0);
    }

    #[scenario]
    #[tokio::test]
    pub async fn increments_by_one(&mut self) {
        self.protocol_driver.increment();
        tokio::task::yield_now().await;
        assert_eq!(self.protocol_driver.value(), 1);
    }
}

async_counter_spec_tests!(memory, Counter, Counter::new());

#[tokio::test]
async fn run_calls_every_async_scenario() {
    let mut spec = CounterSpec::new(Counter::new());
    spec.run().await;
}

struct MixedSpec<D> {
    protocol_driver: D,
}

#[specification(tests = mixed_spec_tests)]
impl<D> MixedSpec<D>
where
    D: AsyncCounter,
{
    pub fn new(protocol_driver: D) -> Self {
        Self { protocol_driver }
    }

    #[scenario]
    pub fn starts_at_zero(&mut self) {
        assert_eq!(self.protocol_driver.value(), 0);
    }

    #[scenario]
    #[tokio::test]
    pub async fn increments_by_one(&mut self) {
        self.protocol_driver.increment();
        tokio::task::yield_now().await;
        assert_eq!(self.protocol_driver.value(), 1);
    }
}

mixed_spec_tests!(mixed, Counter, Counter::new());

#[tokio::test]
async fn run_calls_sync_and_async_scenarios() {
    let mut spec = MixedSpec::new(Counter::new());
    spec.run().await;
}

struct RecordingFixture {
    protocol_driver: Counter,
    shutdown_called: bool,
}

impl Fixture for RecordingFixture {
    type ProtocolDriver = Counter;

    fn setup() -> Self {
        Self {
            protocol_driver: Counter::new(),
            shutdown_called: false,
        }
    }

    fn protocol_driver(&mut self) -> &mut Self::ProtocolDriver {
        &mut self.protocol_driver
    }

    fn shutdown(mut self) {
        self.shutdown_called = true;
        SHUTDOWNS.with(|count| count.set(count.get() + 1));
    }
}

impl Drop for RecordingFixture {
    fn drop(&mut self) {
        assert!(self.shutdown_called, "the fixture was not shut down");
    }
}

struct FixtureSpec<'a, F: Fixture> {
    fixture: &'a mut F,
}

#[specification(tests = async_fixture_spec_tests, fixture)]
impl<'a, F> FixtureSpec<'a, F>
where
    F: Fixture,
    F::ProtocolDriver: AsyncCounter,
{
    pub fn new(fixture: &'a mut F) -> Self {
        Self { fixture }
    }

    fn protocol_driver(&mut self) -> &mut F::ProtocolDriver {
        self.fixture.protocol_driver()
    }

    #[scenario]
    #[tokio::test]
    pub async fn panics_when_asked(&mut self) {
        let should_panic = SHOULD_PANIC.with(Cell::get);
        self.protocol_driver().increment();
        tokio::task::yield_now().await;

        if should_panic {
            panic!("the test asked this scenario to panic");
        }
    }
}

async_fixture_spec_tests!(recording, RecordingFixture);

#[test]
fn shutdown_runs_when_an_async_scenario_panics() {
    SHUTDOWNS.with(|count| count.set(0));
    SHOULD_PANIC.with(|flag| flag.set(true));

    let outcome = std::panic::catch_unwind(recording::panics_when_asked);

    SHOULD_PANIC.with(|flag| flag.set(false));

    assert!(outcome.is_err(), "the scenario panic must reach the test");
    assert_eq!(
        SHUTDOWNS.with(Cell::get),
        1,
        "shutdown must run after a panic"
    );
}
