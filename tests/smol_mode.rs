//! Smol tests cover plain drivers and both fixture lifecycles.

use ewe_specs::{AsyncFixture, Fixture, scenario, specification};
use smol::future::yield_now;
use smol_potat as potat_runner;
use std::error::Error;

struct PlainDriver {
    value: u32,
}

impl PlainDriver {
    fn new() -> Self {
        Self { value: 0 }
    }

    async fn increment(&mut self) {
        self.value += smol::spawn(async {
            yield_now().await;
            1
        })
        .await;
    }
}

struct PlainSpec(PlainDriver);

#[specification(tests = plain_cases)]
impl PlainSpec {
    fn new(driver: PlainDriver) -> Self {
        Self(driver)
    }

    #[scenario]
    #[smol_potat::test]
    async fn starts_at_zero(&mut self) {
        yield_now().await;
        assert_eq!(self.0.value, 0);
    }

    #[scenario]
    #[smol_potat::test(crate = "crate::potat_runner")]
    async fn increments_by_one(&mut self) {
        self.0.increment().await;
        assert_eq!(self.0.value, 1);
    }
}

plain_cases!(plain, PlainDriver::new());

struct Lifecycle {
    events: Vec<&'static str>,
    shut_down: bool,
}

impl Lifecycle {
    fn setup() -> Self {
        Self {
            events: vec!["setup"],
            shut_down: false,
        }
    }

    fn prepare(&mut self) {
        self.events.push("prepare");
    }

    fn construct(&mut self) {
        self.events.push("construct");
    }

    fn scenario(&mut self) {
        assert_eq!(self.events, ["setup", "prepare", "construct"]);
        self.events.push("scenario");
    }

    fn shutdown(mut self) {
        self.events.push("shutdown");
        assert_eq!(
            self.events,
            ["setup", "prepare", "construct", "scenario", "shutdown"]
        );
        self.shut_down = true;
    }
}

impl Drop for Lifecycle {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert!(self.shut_down, "fixture shutdown must run");
        }
    }
}

struct SyncFixture(Lifecycle);

impl Fixture for SyncFixture {
    type ProtocolDriver = Lifecycle;

    fn setup() -> Self {
        Self(Lifecycle::setup())
    }

    fn prepare(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.0.prepare();
        Ok(())
    }

    fn protocol_driver(&mut self) -> &mut Self::ProtocolDriver {
        &mut self.0
    }

    fn shutdown(self) {
        self.0.shutdown();
    }
}

struct SyncFixtureSpec<'a, F>(&'a mut F);

#[specification(tests = sync_fixture_cases, fixture)]
impl<'a, F: Fixture<ProtocolDriver = Lifecycle>> SyncFixtureSpec<'a, F> {
    fn new(fixture: &'a mut F) -> Self {
        fixture.protocol_driver().construct();
        Self(fixture)
    }

    #[scenario]
    #[smol_potat::test]
    async fn reads_prepared_driver(&mut self) {
        yield_now().await;
        self.0.protocol_driver().scenario();
    }
}

sync_fixture_cases!(sync_fixture, SyncFixture);

struct SmolFixture(Lifecycle);

impl AsyncFixture for SmolFixture {
    type ProtocolDriver = Lifecycle;

    async fn setup() -> Self {
        yield_now().await;
        Self(Lifecycle::setup())
    }

    async fn prepare(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        yield_now().await;
        self.0.prepare();
        Ok(())
    }

    fn protocol_driver(&mut self) -> &mut Self::ProtocolDriver {
        &mut self.0
    }

    async fn shutdown(self) {
        yield_now().await;
        self.0.shutdown();
    }
}

struct AsyncFixtureSpec<'a, F>(&'a mut F);

#[specification(tests = async_fixture_cases, async_fixture)]
impl<'a, F: AsyncFixture<ProtocolDriver = Lifecycle>> AsyncFixtureSpec<'a, F> {
    fn new(fixture: &'a mut F) -> Self {
        fixture.protocol_driver().construct();
        Self(fixture)
    }

    #[scenario]
    #[smol_potat::test]
    async fn reads_prepared_driver(&mut self) {
        yield_now().await;
        self.0.protocol_driver().scenario();
    }
}

async_fixture_cases!(async_fixture, SmolFixture);
