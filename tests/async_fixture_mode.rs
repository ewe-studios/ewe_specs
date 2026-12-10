//! Async fixture tests run the full lifecycle on the scenario runtime.

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::panic::{catch_unwind, panic_any};

use ewe_specs::prelude::*;
use tokio::runtime::{Handle, Id};
use tokio::task::yield_now;

#[derive(Clone, Copy)]
enum Failure {
    None,
    PrepareError,
    PreparePanic,
    ScenarioPanic,
}

#[derive(Debug, PartialEq, Eq)]
enum FixturePanic {
    Prepare,
    Scenario,
}

thread_local! {
    static FAILURE: Cell<Failure> = const { Cell::new(Failure::None) };
    static EVENTS: RefCell<Vec<(&'static str, Id)>> = const { RefCell::new(Vec::new()) };
}

fn record(event: &'static str) {
    EVENTS.with_borrow_mut(|events| events.push((event, Handle::current().id())));
}

struct DefaultFixture(u32);

impl AsyncFixture for DefaultFixture {
    type ProtocolDriver = u32;

    async fn setup() -> Self {
        yield_now().await;
        record("setup");
        Self(0)
    }

    fn protocol_driver(&mut self) -> &mut u32 {
        &mut self.0
    }

    async fn shutdown(self) {
        yield_now().await;
        record("shutdown");
    }
}

struct PreparingFixture(DefaultFixture);

impl AsyncFixture for PreparingFixture {
    type ProtocolDriver = u32;

    async fn setup() -> Self {
        Self(DefaultFixture::setup().await)
    }

    async fn prepare(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        yield_now().await;
        record("prepare");
        *self.protocol_driver() += 1;

        match FAILURE.get() {
            Failure::PrepareError => Err("the fixture could not prepare".into()),
            Failure::PreparePanic => panic_any(FixturePanic::Prepare),
            _ => Ok(()),
        }
    }

    fn protocol_driver(&mut self) -> &mut u32 {
        self.0.protocol_driver()
    }

    async fn shutdown(mut self) {
        assert_eq!(*self.protocol_driver(), 1);
        self.0.shutdown().await;
    }
}

struct FixtureSpec<'a, F>(&'a mut F);

#[specification(tests = register_cases, async_fixture)]
impl<'a, F: AsyncFixture<ProtocolDriver = u32>> FixtureSpec<'a, F> {
    fn new(fixture: &'a mut F) -> Self {
        record("construct");
        Self(fixture)
    }

    #[scenario]
    #[tokio::test(flavor = "current_thread")]
    async fn reads_driver(&mut self) {
        yield_now().await;
        record("scenario");
        let value = *self.0.protocol_driver();
        EVENTS.with_borrow(|events| {
            let prepared = events.iter().any(|(event, _)| *event == "prepare");
            assert_eq!(value, u32::from(prepared));
        });

        if matches!(FAILURE.get(), Failure::ScenarioPanic) {
            panic_any(FixturePanic::Scenario);
        }
    }
}

register_cases!(defaults, DefaultFixture);
register_cases!(prepares, PreparingFixture);

fn assert_lifecycle(expected: &[&str]) {
    let events = EVENTS.take();
    let names: Vec<_> = events.iter().map(|(name, _)| *name).collect();

    assert_eq!(names, expected);
    let runtime = events[0].1;
    assert!(events.iter().all(|&(_, id)| id == runtime));
}

#[test]
fn awaits_each_step_in_order() {
    prepares::reads_driver();
    assert_lifecycle(&["setup", "prepare", "construct", "scenario", "shutdown"]);
}

#[test]
fn default_prepare_succeeds() {
    defaults::reads_driver();
    assert_lifecycle(&["setup", "construct", "scenario", "shutdown"]);
}

#[test]
fn reports_prepare_error_after_shutdown() {
    FAILURE.set(Failure::PrepareError);
    let payload = catch_unwind(prepares::reads_driver).unwrap_err();

    assert_lifecycle(&["setup", "prepare", "shutdown"]);
    assert_eq!(
        payload.downcast_ref::<String>().map(String::as_str),
        Some("fixture preparation failed: the fixture could not prepare")
    );
}

#[test]
fn resumes_prepare_panic_after_shutdown() {
    FAILURE.set(Failure::PreparePanic);
    let payload = catch_unwind(prepares::reads_driver).unwrap_err();

    assert_lifecycle(&["setup", "prepare", "shutdown"]);
    assert_eq!(payload.downcast_ref(), Some(&FixturePanic::Prepare));
}

#[test]
fn resumes_scenario_panic_after_shutdown() {
    FAILURE.set(Failure::ScenarioPanic);
    let payload = catch_unwind(prepares::reads_driver).unwrap_err();

    assert_lifecycle(&["setup", "prepare", "construct", "scenario", "shutdown"]);
    assert_eq!(payload.downcast_ref(), Some(&FixturePanic::Scenario));
}
