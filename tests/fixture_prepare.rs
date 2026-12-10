//! Synchronous fixture preparation runs before sync and async scenarios.

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::panic::{catch_unwind, panic_any};

use ewe_specs::{Fixture, scenario, specification};

#[derive(Clone, Copy)]
enum Preparation {
    Succeed,
    Fail,
    Panic,
}

#[derive(Debug, PartialEq, Eq)]
struct PreparationPanic;

thread_local! {
    static PREPARATION: Cell<Preparation> = const { Cell::new(Preparation::Succeed) };
    static EVENTS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn record(event: &'static str) {
    EVENTS.with_borrow_mut(|events| events.push(event));
}

struct CounterFixture(u32);

impl Fixture for CounterFixture {
    type ProtocolDriver = u32;

    fn setup() -> Self {
        record("setup");
        Self(0)
    }

    fn prepare(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        record("prepare");
        self.0 += 1;
        match PREPARATION.get() {
            Preparation::Succeed => Ok(()),
            Preparation::Fail => Err("the driver could not prepare".into()),
            Preparation::Panic => panic_any(PreparationPanic),
        }
    }

    fn protocol_driver(&mut self) -> &mut u32 {
        &mut self.0
    }

    fn shutdown(self) {
        record("shutdown");
        assert_eq!(self.0, 1);
    }
}

struct CounterSpec<'a, F>(&'a mut F);

#[specification(tests = counter_tests, fixture)]
impl<'a, F: Fixture<ProtocolDriver = u32>> CounterSpec<'a, F> {
    fn new(fixture: &'a mut F) -> Self {
        record("construct");
        assert_eq!(*fixture.protocol_driver(), 1);
        Self(fixture)
    }

    #[scenario]
    fn reads_prepared_value(&mut self) {
        record("scenario");
        assert_eq!(*self.0.protocol_driver(), 1);
    }

    #[scenario]
    #[tokio::test]
    async fn reads_prepared_value_after_yield(&mut self) {
        tokio::task::yield_now().await;
        record("scenario");
        assert_eq!(*self.0.protocol_driver(), 1);
    }
}

counter_tests!(prepared, CounterFixture);

const GENERATED_TESTS: [fn(); 2] = [
    prepared::reads_prepared_value,
    prepared::reads_prepared_value_after_yield,
];

#[test]
fn each_fixture_prepares_once_before_construction() {
    for test in GENERATED_TESTS {
        test();
        assert_eq!(
            EVENTS.take(),
            ["setup", "prepare", "construct", "scenario", "shutdown"]
        );
    }
}

#[test]
fn preparation_error_reports_failure_after_shutdown() {
    PREPARATION.set(Preparation::Fail);
    for test in GENERATED_TESTS {
        let payload = catch_unwind(test).unwrap_err();

        assert_eq!(EVENTS.take(), ["setup", "prepare", "shutdown"]);
        assert_eq!(
            payload.downcast_ref::<String>().map(String::as_str),
            Some("fixture preparation failed: the driver could not prepare")
        );
    }
}

#[test]
fn preparation_panic_resumes_after_shutdown() {
    PREPARATION.set(Preparation::Panic);
    for test in GENERATED_TESTS {
        let payload = catch_unwind(test).unwrap_err();

        assert_eq!(EVENTS.take(), ["setup", "prepare", "shutdown"]);
        assert_eq!(payload.downcast_ref(), Some(&PreparationPanic));
    }
}
