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
    driver: D,
}

#[specification(tests = async_counter_spec_tests)]
impl<D> CounterSpec<D>
where
    D: AsyncCounter,
{
    pub fn new(driver: D) -> Self {
        Self { driver }
    }

    #[scenario]
    #[tokio::test]
    pub async fn starts_at_zero(&mut self) {
        tokio::task::yield_now().await;
        assert_eq!(self.driver.value(), 0);
    }

    #[scenario]
    #[tokio::test]
    pub async fn increments_by_one(&mut self) {
        self.driver.increment();
        tokio::task::yield_now().await;
        assert_eq!(self.driver.value(), 1);
    }
}

async_counter_spec_tests!(memory, Counter, Counter::new());

#[tokio::test]
async fn run_calls_every_async_scenario() {
    let mut spec = CounterSpec::new(Counter::new());
    spec.run().await;
}

struct MixedSpec<D> {
    driver: D,
}

#[specification(tests = mixed_spec_tests)]
impl<D> MixedSpec<D>
where
    D: AsyncCounter,
{
    pub fn new(driver: D) -> Self {
        Self { driver }
    }

    #[scenario]
    pub fn starts_at_zero(&mut self) {
        assert_eq!(self.driver.value(), 0);
    }

    #[scenario]
    #[tokio::test]
    pub async fn increments_by_one(&mut self) {
        self.driver.increment();
        tokio::task::yield_now().await;
        assert_eq!(self.driver.value(), 1);
    }
}

mixed_spec_tests!(mixed, Counter, Counter::new());

#[tokio::test]
async fn run_calls_sync_and_async_scenarios() {
    let mut spec = MixedSpec::new(Counter::new());
    spec.run().await;
}

struct RecordingFixture {
    driver: Counter,
    shutdown_called: bool,
}

impl Fixture for RecordingFixture {
    type Driver = Counter;

    fn setup() -> Self {
        Self {
            driver: Counter::new(),
            shutdown_called: false,
        }
    }

    fn driver(&mut self) -> &mut Self::Driver {
        &mut self.driver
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
    F::Driver: AsyncCounter,
{
    pub fn new(fixture: &'a mut F) -> Self {
        Self { fixture }
    }

    fn driver(&mut self) -> &mut F::Driver {
        self.fixture.driver()
    }

    #[scenario]
    #[tokio::test]
    pub async fn panics_when_asked(&mut self) {
        let should_panic = SHOULD_PANIC.with(Cell::get);
        self.driver().increment();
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
