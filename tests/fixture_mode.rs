//! Fixture-mode tests: setup, shutdown, and shutdown after a scenario panic.

use std::cell::Cell;

use ewe_specs::{Fixture, scenario, specification};

thread_local! {
    static SHUTDOWNS: Cell<usize> = const { Cell::new(0) };
    static SHOULD_PANIC: Cell<bool> = const { Cell::new(false) };
}

trait Counter {
    fn value(&self) -> i32;
    fn increment(&mut self);
    fn record(&mut self, event: &'static str);
    fn events(&self) -> Vec<&'static str>;
}

struct RecordingProtocolDriver {
    value: i32,
    events: Vec<&'static str>,
}

impl RecordingProtocolDriver {
    fn new() -> Self {
        Self {
            value: 0,
            events: vec!["new"],
        }
    }
}

impl Counter for RecordingProtocolDriver {
    fn value(&self) -> i32 {
        self.value
    }

    fn increment(&mut self) {
        self.value += 1;
    }

    fn record(&mut self, event: &'static str) {
        self.events.push(event);
    }

    fn events(&self) -> Vec<&'static str> {
        self.events.clone()
    }
}

struct RecordingFixture {
    protocol_driver: RecordingProtocolDriver,
    events: Vec<&'static str>,
    shutdown_called: bool,
}

impl Fixture for RecordingFixture {
    type ProtocolDriver = RecordingProtocolDriver;

    fn setup() -> Self {
        Self {
            protocol_driver: RecordingProtocolDriver::new(),
            events: vec!["setup"],
            shutdown_called: false,
        }
    }

    fn protocol_driver(&mut self) -> &mut Self::ProtocolDriver {
        &mut self.protocol_driver
    }

    fn shutdown(mut self) {
        self.shutdown_called = true;
        self.events.push("shutdown");
        SHUTDOWNS.with(|count| count.set(count.get() + 1));

        assert!(
            self.protocol_driver.events().contains(&"scenario"),
            "the scenario did not run before shutdown: {:?}",
            self.events
        );
        assert_eq!(self.events, vec!["setup", "shutdown"]);
    }
}

impl Drop for RecordingFixture {
    fn drop(&mut self) {
        assert!(self.shutdown_called, "the fixture was not shut down");
    }
}

struct CounterSpec<'a, F: Fixture> {
    fixture: &'a mut F,
}

#[specification(tests = fixture_spec_tests, fixture)]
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
        let driver = self.protocol_driver();
        assert_eq!(driver.events(), vec!["new"]);
        driver.record("scenario");
        assert_eq!(driver.value(), 0);
    }

    #[scenario]
    pub fn increments_by_one(&mut self) {
        let driver = self.protocol_driver();
        driver.record("scenario");
        driver.increment();
        assert_eq!(driver.value(), 1);
    }

    #[scenario]
    pub fn panics_when_asked(&mut self) {
        let should_panic = SHOULD_PANIC.with(Cell::get);
        self.protocol_driver().record("scenario");

        if should_panic {
            panic!("the test asked this scenario to panic");
        }
    }
}

fixture_spec_tests!(recording, RecordingFixture);

#[test]
fn shutdown_runs_when_a_scenario_panics() {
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
