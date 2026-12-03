use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::Parser as _;
use syn::spanned::Spanned;
use syn::{
    Attribute, Error, FnArg, Generics, ImplItem, ImplItemFn, ItemImpl, ReceiverKind, Result,
    Safety, Type,
};

pub(crate) fn expand(attr: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let options = Options::parse(attr)?;
    let impl_block: ItemImpl = syn::parse2(item)?;

    if impl_block.trait_.is_some() {
        return Err(Error::new_spanned(
            &*impl_block.self_ty,
            "`specification` applies to an inherent impl, not a trait impl",
        ));
    }

    let spec_ident = self_type_ident(&impl_block)?;
    let mut scenarios = Vec::new();
    let mut existing_run = None;

    for item in &impl_block.items {
        let attrs = match item {
            ImplItem::Const(item) => &item.attrs,
            ImplItem::Fn(item) => &item.attrs,
            ImplItem::Type(item) => &item.attrs,
            ImplItem::Macro(item) => &item.attrs,
            _ => continue,
        };
        let marked = has_when(attrs);

        match item {
            ImplItem::Fn(method) if marked => {
                validate_scenario(method)?;
                scenarios.push(Scenario::new(method));
            }
            ImplItem::Fn(method) => {
                if method.sig.ident == "run" {
                    existing_run = Some(method.sig.ident.span());
                }
            }
            _ if marked => {
                return Err(Error::new_spanned(
                    item,
                    "`#[when]` applies to methods only",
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

    if !options.fixture {
        validate_plain_generics(&impl_block.generics)?;
    }

    let attrs = &impl_block.attrs;
    let (impl_generics, _, where_clause) = impl_block.generics.split_for_impl();
    let self_ty = &*impl_block.self_ty;
    let items = &impl_block.items;

    let run_calls = scenarios.iter().map(|scenario| {
        let ident = &scenario.ident;
        let cfgs = &scenario.cfgs;

        quote! {
            #(#cfgs)*
            self.#ident();
        }
    });

    let test_fns = scenarios.iter().map(|scenario| {
        let ident = &scenario.ident;
        let docs = &scenario.docs;
        let cfgs = &scenario.cfgs;

        if options.fixture {
            quote! {
                #(#docs)*
                #(#cfgs)*
                #[test]
                pub(crate) fn #ident() {
                    let mut fixture = <$fixture as Fixture>::setup();

                    let outcome = {
                        let mut spec = #spec_ident::new(&mut fixture);
                        catch_unwind(AssertUnwindSafe(|| {
                            spec.#ident();
                        }))
                    };

                    fixture.shutdown();

                    if let Err(payload) = outcome {
                        resume_unwind(payload);
                    }
                }
            }
        } else {
            quote! {
                #(#docs)*
                #(#cfgs)*
                #[test]
                pub(crate) fn #ident() {
                    let mut spec = #spec_ident::<$driver>::new($make);
                    spec.#ident();
                }
            }
        }
    });

    let macro_body = if options.fixture {
        quote! {
            ($module:ident, $fixture:ty $(,)?) => {
                mod $module {
                    #[allow(unused_imports)]
                    use super::*;
                    use ::std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

                    #(#test_fns)*
                }
            };
        }
    } else {
        quote! {
            ($module:ident, $driver:ty, $make:expr $(,)?) => {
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

            #[doc = "Runs every scenario in the order it is declared."]
            #[allow(dead_code)]
            pub fn run(&mut self) {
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
    fixture: bool,
}

impl Options {
    fn parse(attr: TokenStream) -> Result<Self> {
        let mut tests: Option<syn::Ident> = None;
        let mut fixture = false;

        let parser = syn::meta::parser(|meta: syn::meta::ParseNestedMeta| {
            if meta.path.is_ident("tests") {
                if tests.is_some() {
                    return Err(meta.error("`tests` is given more than once"));
                }

                tests = Some(meta.value()?.parse()?);
                Ok(())
            } else if meta.path.is_ident("fixture") {
                if fixture {
                    return Err(meta.error("`fixture` is given more than once"));
                }

                fixture = true;
                Ok(())
            } else {
                Err(meta.error("unknown option; expected `tests = <name>` and optional `fixture`"))
            }
        });

        parser.parse2(attr)?;

        let tests = tests.ok_or_else(|| {
            Error::new(
                Span::call_site(),
                "missing `tests = <name>`; name the generated test macro",
            )
        })?;

        Ok(Self { tests, fixture })
    }
}

struct Scenario {
    ident: syn::Ident,
    docs: Vec<Attribute>,
    cfgs: Vec<Attribute>,
}

impl Scenario {
    fn new(method: &ImplItemFn) -> Self {
        Self {
            ident: method.sig.ident.clone(),
            docs: attrs_named(&method.attrs, "doc"),
            cfgs: attrs_named(&method.attrs, "cfg"),
        }
    }
}

fn has_when(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "when")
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

    if let Some(asyncness) = &sig.asyncness {
        return Err(Error::new(
            asyncness.span,
            "a scenario cannot be `async`; the generated test does not await it",
        ));
    }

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

    if generics.type_params().count() != 1 {
        return Err(Error::new(
            generics.span(),
            "plain mode needs exactly one generic type parameter: the driver type",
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
