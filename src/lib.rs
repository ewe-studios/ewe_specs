//! Specification-by-example testing for Rust.
//!
//! Write each scenario as a method on a specification struct. The
//! [`specification`] attribute gives the struct a `run` method and defines a
//! macro. That macro turns each scenario into one Rust test. Run the tests with
//! `cargo test`.
//!
//! # Plain driver
//!
//! A plain specification owns its driver. The generated test builds a fresh
//! driver for each case.
//!
//! ```rust
//! use ewe_specs::{specification, when};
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
//!     driver: D,
//! }
//!
//! #[specification(tests = counter_spec_tests)]
//! impl<D> CounterSpec<D>
//! where
//!     D: Counter,
//! {
//!     pub fn new(driver: D) -> Self {
//!         Self { driver }
//!     }
//!
//!     #[when]
//!     pub fn starts_at_zero(&mut self) {
//!         assert_eq!(self.driver.value(), 0);
//!     }
//! }
//!
//! counter_spec_tests!(memory, MemoryCounter, MemoryCounter);
//!
//! fn main() {}
//! ```
//!
//! # Fixture
//!
//! A fixture owns the driver and adds setup and shutdown. Add the `fixture`
//! option and implement [`Fixture`]. The generated test calls `setup` before
//! the scenario and `shutdown` after it. `shutdown` also runs when the
//! scenario panics.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub use ewe_specs_macros::{specification, when};

/// A test fixture that owns a driver.
///
/// The generated fixture test calls [`Fixture::setup`] before the scenario and
/// [`Fixture::shutdown`] after it. `shutdown` also runs when the scenario
/// panics.
pub trait Fixture {
    /// The driver that the scenarios use.
    type Driver;

    /// Builds the fixture and its driver.
    fn setup() -> Self;

    /// Returns the driver for a scenario.
    fn driver(&mut self) -> &mut Self::Driver;

    /// Releases the fixture.
    ///
    /// The generated test calls this method after the scenario, also when the
    /// scenario panics.
    fn shutdown(self);
}

/// The imports that a specification needs.
pub mod prelude {
    pub use crate::{Fixture, specification, when};
}
