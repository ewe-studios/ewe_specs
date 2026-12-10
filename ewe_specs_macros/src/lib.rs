//! Procedural macros for the `ewe_specs` crate.
//!
//! Use these macros through `ewe_specs`, which re-exports them together with the
//! [`Fixture`] trait.
//!
//! [`Fixture`]: https://docs.rs/ewe_specs/latest/ewe_specs/trait.Fixture.html

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use proc_macro::TokenStream;

mod specification;

/// Marks an inherent impl as a specification.
///
/// The macro adds a `run` method to the impl and defines a test macro. The
/// `tests = <name>` option names the test macro. Add `fixture` for a fixture
/// with synchronous setup, preparation, and shutdown. Add `async_fixture` for
/// an async fixture. In `async_fixture` mode, each scenario must be async and
/// have a runtime test attribute.
///
/// Plain mode:
///
/// ```text
/// #[specification(tests = ownership_spec_tests)]
/// impl<D> OwnershipSpec<D>
/// where
///     D: OwnerService,
/// {
///     // ...
/// }
/// ```
///
/// Fixture mode:
///
/// ```text
/// #[specification(tests = fixture_ownership_spec_tests, fixture)]
/// impl<'a, F> OwnershipSpec<'a, F>
/// where
///     F: Fixture,
/// {
///     // ...
/// }
/// ```
///
/// A plain spec can be concrete. It then has no generic protocol driver parameter.
/// The test macro takes `(module, make)` instead of `(module, protocol_driver, make)`.
///
/// ```text
/// #[specification(tests = ownership_spec_tests)]
/// impl OwnershipSpec {
///     pub fn new(protocol_driver: AcmeDriver) -> Self { ... }
///     // ...
/// }
///
/// ownership_spec_tests!(acme, AcmeDriver::new());
/// ```
///
/// A scenario can be `async`. It then needs a runtime test attribute from the
/// supported list, such as `#[tokio::test]`. The macro moves the attribute to
/// the generated test and does not add `#[test]`.
///
/// ```text
/// #[scenario]
/// #[tokio::test]
/// pub async fn starts_at_zero(&mut self) {
///     // ...
/// }
/// ```
///
/// Select one fixture mode.
///
/// ```compile_fail
/// use ewe_specs_macros::specification;
///
/// struct Spec;
///
/// #[specification(tests = spec_tests, fixture, async_fixture)]
/// impl Spec {}
/// ```
///
/// Use an async method for each scenario in `async_fixture` mode.
///
/// ```compile_fail
/// use ewe_specs_macros::{scenario, specification};
///
/// struct Spec;
///
/// #[specification(tests = spec_tests, async_fixture)]
/// impl Spec {
///     #[scenario]
///     fn starts_at_zero(&mut self) {}
/// }
/// ```
#[proc_macro_attribute]
pub fn specification(attr: TokenStream, item: TokenStream) -> TokenStream {
    specification::expand(attr.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Marks a method as a scenario.
///
/// The attribute has no effect on its own. `#[specification]` reads it to find
/// the scenarios of the specification.
#[proc_macro_attribute]
pub fn scenario(attr: TokenStream, item: TokenStream) -> TokenStream {
    if !attr.is_empty() {
        return syn::Error::new(
            proc_macro2::Span::call_site(),
            "`scenario` takes no options",
        )
        .into_compile_error()
        .into();
    }

    item
}
