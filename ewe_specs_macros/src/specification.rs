use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::Parser as _;
use syn::spanned::Spanned;
use syn::{
    Attribute, Error, FnArg, Generics, ImplItem, ImplItemFn, ItemImpl, ReceiverKind, Result,
    Safety, Type,
};

/// Attribute paths that turn an `async fn` into a test.
///
/// An async scenario must carry one of these attributes. The macro moves the
/// attribute to the generated test and does not add `#[test]`. Add the path of
/// a new runtime here.
const RUNTIME_TEST_ATTRIBUTES: &[&str] = &[
    "tokio::test",
    "valtron::test",
    "smol_potat::test",
    "async_std::test",
    "actix_rt::test",
    "actix_web::test",
    "monoio::test",
    "glommio::test",
];

pub(crate) fn expand(attr: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let options = Options::parse(attr)?;
    let mut impl_block: ItemImpl = syn::parse2(item)?;

    if impl_block.trait_.is_some() {
        return Err(Error::new_spanned(
            &*impl_block.self_ty,
            "`specification` applies to an inherent impl, not a trait impl",
        ));
    }

    let spec_ident = self_type_ident(&impl_block)?;
    let mut scenarios = Vec::new();
    let mut existing_run = None;

    for item in &mut impl_block.items {
        let marked = match item {
            ImplItem::Const(item) => has_scenario(&item.attrs),
            ImplItem::Fn(item) => has_scenario(&item.attrs),
            ImplItem::Type(item) => has_scenario(&item.attrs),
            ImplItem::Macro(item) => has_scenario(&item.attrs),
            _ => continue,
        };

        match item {
            ImplItem::Fn(method) if marked => {
                if options.mode == Mode::AsyncFixture && method.sig.asyncness.is_none() {
                    return Err(Error::new(
                        method.sig.ident.span(),
                        "`async_fixture` requires an async scenario with a runtime test attribute",
                    ));
                }
                let runtime = take_runtime_test_attribute(method)?;
                validate_scenario(method)?;
                scenarios.push(Scenario::new(method, runtime));
            }
            ImplItem::Fn(method) => {
                if method.sig.ident == "run" {
                    existing_run = Some(method.sig.ident.span());
                }
            }
            _ if marked => {
                return Err(Error::new_spanned(
                    item,
                    "`#[scenario]` applies to methods only",
                ));
            }
            _ => {}
        }
    }

    if let Some(span) = existing_run {
        return Err(Error::new(
            span,
            "the impl already defines `run`; `specification` generates it",
        ));
    }

    if options.mode == Mode::Plain {
        validate_plain_generics(&impl_block.generics)?;
    }

    let attrs = &impl_block.attrs;
    let (impl_generics, _, where_clause) = impl_block.generics.split_for_impl();
    let self_ty = &*impl_block.self_ty;
    let items = &impl_block.items;

    let any_async = scenarios.iter().any(|scenario| scenario.is_async);
    let run_asyncness = if any_async {
        quote! { async }
    } else {
        quote! {}
    };
    let run_doc = if any_async {
        "Runs every scenario in the order it is declared. This method is `async` because at least one scenario is `async`."
    } else {
        "Runs every scenario in the order it is declared."
    };

    let run_calls = scenarios.iter().map(|scenario| {
        let ident = &scenario.ident;
        let cfgs = &scenario.cfgs;

        if scenario.is_async {
            quote! {
                #(#cfgs)*
                self.#ident().await;
            }
        } else {
            quote! {
                #(#cfgs)*
                self.#ident();
            }
        }
    });

    let has_protocol_driver_generic = impl_block.generics.type_params().count() == 1;
    let new_spec = if has_protocol_driver_generic {
        quote! { #spec_ident::<$protocol_driver>::new($make) }
    } else {
        quote! { #spec_ident::new($make) }
    };

    let test_fns = scenarios.iter().map(|scenario| {
        let ident = &scenario.ident;
        let docs = &scenario.docs;
        let cfgs = &scenario.cfgs;

        if scenario.is_async {
            let runtime = scenario
                .runtime
                .as_ref()
                .expect("an async scenario has a runtime attribute");

            if options.mode == Mode::AsyncFixture {
                quote! {
                    #(#docs)*
                    #(#cfgs)*
                    #runtime
                    pub(crate) async fn #ident() {
                        let mut fixture = <$fixture as AsyncFixture>::setup().await;

                        let outcome = <$fixture as AsyncFixture>::__catch_unwind(async {
                            let preparation = <$fixture as AsyncFixture>::prepare(&mut fixture).await;
                            if preparation.is_ok() {
                                let mut spec = #spec_ident::new(&mut fixture);
                                spec.#ident().await;
                            }
                            preparation
                        }).await;

                        <$fixture as AsyncFixture>::shutdown(fixture).await;

                        match outcome {
                            Ok(Ok(())) => {}
                            Ok(Err(error)) => panic!("fixture preparation failed: {error}"),
                            Err(payload) => ::std::panic::resume_unwind(payload),
                        }
                    }
                }
            } else if options.mode == Mode::Fixture {
                quote! {
                    #(#docs)*
                    #(#cfgs)*
                    #runtime
                    pub(crate) async fn #ident() {
                        let mut fixture = <$fixture as Fixture>::setup();

                        let outcome = <$fixture as Fixture>::__catch_unwind(async {
                            let preparation = <$fixture as Fixture>::prepare(&mut fixture);
                            if preparation.is_ok() {
                                let mut spec = #spec_ident::new(&mut fixture);
                                spec.#ident().await;
                            }
                            preparation
                        }).await;

                        fixture.shutdown();

                        match outcome {
                            Ok(Ok(())) => {}
                            Ok(Err(error)) => panic!("fixture preparation failed: {error}"),
                            Err(payload) => resume_unwind(payload),
                        }
                    }
                }
            } else {
                quote! {
                    #(#docs)*
                    #(#cfgs)*
                    #runtime
                    pub(crate) async fn #ident() {
                        let mut spec = #new_spec;
                        spec.#ident().await;
                    }
                }
            }
        } else if options.mode == Mode::Fixture {
            quote! {
                #(#docs)*
                #(#cfgs)*
                #[test]
                pub(crate) fn #ident() {
                    let mut fixture = <$fixture as Fixture>::setup();

                    let outcome = catch_unwind(AssertUnwindSafe(|| {
                        let preparation = <$fixture as Fixture>::prepare(&mut fixture);
                        if preparation.is_ok() {
                            let mut spec = #spec_ident::new(&mut fixture);
                            spec.#ident();
                        }
                        preparation
                    }));

                    fixture.shutdown();

                    match outcome {
                        Ok(Ok(())) => {}
                        Ok(Err(error)) => panic!("fixture preparation failed: {error}"),
                        Err(payload) => resume_unwind(payload),
                    }
                }
            }
        } else {
            quote! {
                #(#docs)*
                #(#cfgs)*
                #[test]
                pub(crate) fn #ident() {
                    let mut spec = #new_spec;
                    spec.#ident();
                }
            }
        }
    });

    let macro_body = if options.mode != Mode::Plain {
        quote! {
            ($module:ident, $fixture:ty $(,)?) => {
                mod $module {
                    #[allow(unused_imports)]
                    use super::*;
                    #[allow(unused_imports)]
                    use ::std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

                    #(#test_fns)*
                }
            };
        }
    } else if has_protocol_driver_generic {
        quote! {
            ($module:ident, $protocol_driver:ty, $make:expr $(,)?) => {
                mod $module {
                    #[allow(unused_imports)]
                    use super::*;

                    #(#test_fns)*
                }
            };
        }
    } else {
        quote! {
            ($module:ident, $make:expr $(,)?) => {
                mod $module {
                    #[allow(unused_imports)]
                    use super::*;

                    #(#test_fns)*
                }
            };
        }
    };

    let tests_macro = &options.tests;
    let macro_doc = format!(
        "Generates one test for each scenario of `{spec_ident}`. Invoke it in the module that holds the specification."
    );

    Ok(quote! {
        #(#attrs)*
        impl #impl_generics #self_ty #where_clause {
            #(#items)*

            #[doc = #run_doc]
            #[allow(dead_code)]
            pub #run_asyncness fn run(&mut self) {
                #(#run_calls)*
            }
        }

        #[doc = #macro_doc]
        #[allow(unused_macros)]
        macro_rules! #tests_macro {
            #macro_body
        }
    })
}

struct Options {
    tests: syn::Ident,
    mode: Mode,
}

#[derive(PartialEq, Eq)]
enum Mode {
    Plain,
    Fixture,
    AsyncFixture,
}

impl Options {
    fn parse(attr: TokenStream) -> Result<Self> {
        let mut tests: Option<syn::Ident> = None;
        let mut mode = Mode::Plain;

        let parser = syn::meta::parser(|meta: syn::meta::ParseNestedMeta| {
            if meta.path.is_ident("tests") {
                if tests.is_some() {
                    return Err(meta.error("`tests` is given more than once"));
                }

                tests = Some(meta.value()?.parse()?);
                Ok(())
            } else if meta.path.is_ident("fixture") || meta.path.is_ident("async_fixture") {
                let requested = if meta.path.is_ident("fixture") {
                    Mode::Fixture
                } else {
                    Mode::AsyncFixture
                };

                if mode == requested {
                    return Err(meta.error(if requested == Mode::Fixture {
                        "`fixture` is given more than once"
                    } else {
                        "`async_fixture` is given more than once"
                    }));
                }
                if mode != Mode::Plain {
                    return Err(meta.error("`fixture` and `async_fixture` are mutually exclusive"));
                }

                mode = requested;
                Ok(())
            } else {
                Err(meta.error(
                    "unknown option; expected `tests = <name>` and optional `fixture` or `async_fixture`",
                ))
            }
        });

        parser.parse2(attr)?;

        let tests = tests.ok_or_else(|| {
            Error::new(
                Span::call_site(),
                "missing `tests = <name>`; name the generated test macro",
            )
        })?;

        Ok(Self { tests, mode })
    }
}

struct Scenario {
    ident: syn::Ident,
    docs: Vec<Attribute>,
    cfgs: Vec<Attribute>,
    runtime: Option<Attribute>,
    is_async: bool,
}

impl Scenario {
    fn new(method: &ImplItemFn, runtime: Option<Attribute>) -> Self {
        Self {
            ident: method.sig.ident.clone(),
            docs: attrs_named(&method.attrs, "doc"),
            cfgs: attrs_named(&method.attrs, "cfg"),
            runtime,
            is_async: method.sig.asyncness.is_some(),
        }
    }
}

/// Removes the runtime test attribute from the method and returns it.
///
/// The attribute belongs on the generated test, not on the method. An async
/// scenario needs exactly one such attribute. A sync scenario cannot have one.
fn take_runtime_test_attribute(method: &mut ImplItemFn) -> Result<Option<Attribute>> {
    let found = method
        .attrs
        .iter()
        .enumerate()
        .filter(|(_, attr)| is_runtime_test_attribute(attr))
        .map(|(index, _)| index)
        .collect::<Vec<_>>();

    if method.sig.asyncness.is_some() {
        match found.as_slice() {
            [] => Err(Error::new(
                method.sig.ident.span(),
                "an async scenario needs a runtime test attribute such as `#[tokio::test]`",
            )),
            [index] => Ok(Some(method.attrs.remove(*index))),
            _ => Err(Error::new(
                method.sig.ident.span(),
                "an async scenario can have only one runtime test attribute",
            )),
        }
    } else if found.is_empty() {
        Ok(None)
    } else {
        Err(Error::new(
            method.sig.ident.span(),
            "a runtime test attribute is only supported on an async scenario",
        ))
    }
}

fn is_runtime_test_attribute(attr: &Attribute) -> bool {
    let path = attr
        .path()
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect::<Vec<_>>()
        .join("::");

    RUNTIME_TEST_ATTRIBUTES.contains(&path.as_str())
}

fn has_scenario(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "scenario")
    })
}

fn attrs_named(attrs: &[Attribute], name: &str) -> Vec<Attribute> {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident(name))
        .cloned()
        .collect()
}

fn validate_scenario(method: &ImplItemFn) -> Result<()> {
    let sig = &method.sig;

    if let Some(abi) = &sig.abi {
        return Err(Error::new_spanned(
            abi,
            "a scenario cannot have an ABI; use a normal Rust function",
        ));
    }

    if matches!(&sig.safety, Safety::Unsafe(_)) {
        return Err(Error::new(
            sig.ident.span(),
            "a scenario cannot be `unsafe`; the generated test cannot call it",
        ));
    }

    if !sig.generics.params.is_empty() || sig.generics.where_clause.is_some() {
        return Err(Error::new(
            sig.generics.span(),
            "a scenario cannot be generic",
        ));
    }

    method.modifiers.require_empty()?;

    if sig.ident == "run" {
        return Err(Error::new(
            sig.ident.span(),
            "a scenario cannot be named `run`; `specification` generates `run`",
        ));
    }

    let mut inputs = sig.inputs.iter();

    match inputs.next() {
        Some(FnArg::Receiver(receiver)) => {
            if !matches!(receiver.kind, ReceiverKind::Reference(..)) {
                return Err(Error::new(
                    receiver.span(),
                    "a scenario must take `&self` or `&mut self`",
                ));
            }
        }
        Some(arg) => {
            return Err(Error::new_spanned(
                arg,
                "a scenario must take `&self` or `&mut self` as its only argument",
            ));
        }
        None => {
            return Err(Error::new(
                sig.ident.span(),
                "a scenario must take `&self` or `&mut self`",
            ));
        }
    }

    if inputs.next().is_some() {
        return Err(Error::new(
            sig.ident.span(),
            "a scenario takes no arguments besides `self`",
        ));
    }

    Ok(())
}

fn validate_plain_generics(generics: &Generics) -> Result<()> {
    if generics.lifetimes().next().is_some() {
        return Err(Error::new(
            generics.span(),
            "plain mode does not support lifetime parameters; use fixture mode",
        ));
    }

    if generics.const_params().next().is_some() {
        return Err(Error::new(
            generics.span(),
            "plain mode does not support const parameters",
        ));
    }

    if generics.type_params().count() > 1 {
        return Err(Error::new(
            generics.span(),
            "plain mode accepts at most one generic type parameter: the protocol driver type",
        ));
    }

    Ok(())
}

fn self_type_ident(impl_block: &ItemImpl) -> Result<syn::Ident> {
    match &*impl_block.self_ty {
        Type::Path(type_path) => type_path
            .path
            .segments
            .last()
            .map(|segment| segment.ident.clone())
            .ok_or_else(|| Error::new_spanned(&*impl_block.self_ty, "expected a named type")),
        other => Err(Error::new_spanned(
            other,
            "`specification` needs an impl for a named type",
        )),
    }
}

#[cfg(test)]
#[path = "../tests/runtime_attributes/mod.rs"]
mod runtime_attributes;
