//! Specification-by-example testing for Rust.
//!
//! Write each scenario as a method on a specification struct. The
//! [`specification`] attribute gives the struct a `run` method and defines a
//! macro. That macro turns each scenario into one Rust test. Run the tests with
//! `cargo test`.
//!
//! # Protocol driver
//!
//! The protocol driver is the test adapter. It drives the system under test:
//! in process, over HTTP, over RPC, or through a page. The business interface
//! is the production contract. The two can be the same type, and they can be
//! different types.
//!
//! - When the spec runs in process, the business implementation can be the
//!   protocol driver.
//! - When the spec drives a remote system, the protocol driver implements the
//!   business interface (or a protocol trait that extends it) by calling the
//!   remote system.
//!
//! The crate names the adapter `ProtocolDriver` in a fixture and `D` in a plain
//! spec. It does not require the adapter to be the business interface. The spec
//! needs the behaviours, not the type identity.
//!
//! Do not put test-only operations in the business interface. Database
//! inspection and failure injection are protocol or fixture concerns, not
//! production behaviours.
//!
//! # Plain protocol driver
//!
//! A plain specification owns its protocol driver. The generated test builds a fresh
//! protocol driver for each case.
//!
//! ```rust
//! use ewe_specs::{specification, scenario};
//!
//! trait Counter {
//!     fn value(&self) -> u32;
//! }
//!
//! struct MemoryCounter;
//!
//! impl Counter for MemoryCounter {
//!     fn value(&self) -> u32 {
//!         0
//!     }
//! }
//!
//! struct CounterSpec<D> {
//!     protocol_driver: D,
//! }
//!
//! #[specification(tests = counter_spec_tests)]
//! impl<D> CounterSpec<D>
//! where
//!     D: Counter,
//! {
//!     pub fn new(protocol_driver: D) -> Self {
//!         Self { protocol_driver }
//!     }
//!
//!     #[scenario]
//!     pub fn starts_at_zero(&mut self) {
//!         assert_eq!(self.protocol_driver.value(), 0);
//!     }
//! }
//!
//! counter_spec_tests!(memory, MemoryCounter, MemoryCounter);
//!
//! fn main() {}
//! ```
//!
//! A plain spec can be concrete. It then has no generic protocol driver parameter, and
//! the test macro takes `(module, make)` instead of `(module, protocol_driver, make)`.
//!
//! # Fixture
//!
//! A fixture owns the protocol driver and adds setup and shutdown. Add the `fixture`
//! option and implement [`Fixture`]. The generated test calls `setup` and
//! `prepare` before the scenario. It calls `shutdown` after a preparation
//! error, a panic in preparation or the scenario, or a completed scenario.
//!
//! # Test values
//!
//! [`Alias`] gives each test case its own values. Create one alias for each
//! role in the scenario DSL. The alias gives a stable name, an email address,
//! the correct secret, and an incorrect secret. Use [`CachedAlias`] to reuse
//! the same alias for the same role name. Do not share writable data
//! between tests. Use [`AliasGenerator`] to supply a seeded source for replay.
//!
//! # Async scenarios
//!
//! A scenario can be `async`. It then needs a runtime test attribute from the
//! macro's supported list, such as `#[valtron::test]` or `#[smol_potat::test]`.
//! Add the runtime test attribute crate to your development dependencies.
//! For Smol, run `cargo add --dev smol-potat@1.1.2`.
//! The macro moves the attribute to the generated test and does not add `#[test]`.
//! The runtime of the attribute runs the test. When any scenario is `async`,
//! `run` is `async` too.
//!
//! Add `async_fixture` and implement [`AsyncFixture`] to run fixture setup,
//! preparation, the scenario, and shutdown on the same runtime.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::any::Any;
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::task::{Context, Poll};

mod alias;

pub use alias::{Alias, AliasGenerator, CachedAlias};
pub use ewe_specs_macros::{scenario, specification};

/// A test fixture that owns a protocol driver.
///
/// The protocol driver is the adapter that drives the system under test. It is
/// not necessarily the business interface.
///
/// The generated fixture test calls [`Fixture::setup`] and [`Fixture::prepare`]
/// before it creates the specification. This applies to sync and async scenarios.
pub trait Fixture {
    /// The protocol driver that the scenarios use.
    type ProtocolDriver;

    /// Builds the fixture and its protocol driver.
    fn setup() -> Self;

    /// Prepares the fixture before the scenario. The default succeeds.
    ///
    /// If preparation fails, the test shuts down the fixture and reports the
    /// error without running the scenario.
    fn prepare(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Ok(())
    }

    /// Returns the protocol driver for a scenario.
    fn protocol_driver(&mut self) -> &mut Self::ProtocolDriver;

    /// Releases the fixture.
    ///
    /// The generated test calls this method after preparation fails or the scenario finishes.
    /// It also calls this method if preparation or the scenario panics.
    fn shutdown(self);

    /// Runs `future` and catches a panic raised while it is polled.
    ///
    /// The generated fixture tests use this method to run `shutdown` when
    /// preparation or an async scenario panics.
    #[doc(hidden)]
    fn __catch_unwind<Fut>(future: Fut) -> CatchUnwind<Fut>
    where
        Self: Sized,
        Fut: Future,
    {
        CatchUnwind::new(future)
    }
}

/// A test fixture with an async lifecycle and a protocol driver.
///
/// Use `async_fixture` in `#[specification]`. Each scenario must be async and
/// have a runtime test attribute. The test uses one fixture on that runtime.
#[allow(async_fn_in_trait)]
pub trait AsyncFixture {
    /// The protocol driver that the scenarios use.
    type ProtocolDriver;

    /// Builds the fixture and its protocol driver.
    async fn setup() -> Self;

    /// Prepares the fixture before the scenario. The default succeeds.
    ///
    /// If preparation fails, the test shuts down the fixture and reports the
    /// error without running the scenario.
    async fn prepare(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Ok(())
    }

    /// Returns the protocol driver for a scenario.
    fn protocol_driver(&mut self) -> &mut Self::ProtocolDriver;

    /// Releases the fixture after preparation fails or the scenario finishes.
    ///
    /// The test also calls this method if preparation or the scenario panics.
    async fn shutdown(self);

    /// Wraps the future so a generated test can shut down after a panic.
    #[doc(hidden)]
    fn __catch_unwind<Fut: Future>(future: Fut) -> CatchUnwind<Fut>
    where
        Self: Sized,
    {
        CatchUnwind::new(future)
    }
}

/// A future that catches a panic raised while the inner future is polled.
///
/// Generated fixture tests use this type to run `shutdown` after a panic.
#[doc(hidden)]
pub struct CatchUnwind<Fut> {
    future: Pin<Box<Fut>>,
}

impl<Fut> CatchUnwind<Fut> {
    fn new(future: Fut) -> Self {
        Self {
            future: Box::pin(future),
        }
    }
}

impl<Fut: Future> Future for CatchUnwind<Fut> {
    type Output = Result<Fut::Output, Box<dyn Any + Send>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let future = this.future.as_mut();

        match catch_unwind(AssertUnwindSafe(|| future.poll(cx))) {
            Ok(Poll::Ready(value)) => Poll::Ready(Ok(value)),
            Ok(Poll::Pending) => Poll::Pending,
            Err(payload) => Poll::Ready(Err(payload)),
        }
    }
}

/// The imports that a specification needs.
pub mod prelude {
    pub use crate::{
        Alias, AliasGenerator, AsyncFixture, CachedAlias, Fixture, scenario, specification,
    };
}
