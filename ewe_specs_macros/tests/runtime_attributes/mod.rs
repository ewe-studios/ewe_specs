use super::expand;
use quote::quote;

#[test]
fn async_scenario_requires_a_runtime_marker() {
    let error = expand(
        quote!(tests = cases),
        quote! {
            impl Spec {
                #[scenario]
                async fn reads_driver(&mut self) {}
            }
        },
    )
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        "an async scenario needs a runtime test attribute such as `#[tokio::test]`"
    );
}

#[test]
fn duplicate_smol_markers_are_rejected() {
    let error = expand(
        quote!(tests = cases),
        quote! {
            impl Spec {
                #[scenario]
                #[smol_potat::test]
                #[smol_potat::test]
                async fn reads_driver(&mut self) {}
            }
        },
    )
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        "an async scenario can have only one runtime test attribute"
    );
}

#[test]
fn different_runtime_markers_are_rejected() {
    let error = expand(
        quote!(tests = cases),
        quote! {
            impl Spec {
                #[scenario]
                #[smol_potat::test]
                #[valtron::test]
                async fn reads_driver(&mut self) {}
            }
        },
    )
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        "an async scenario can have only one runtime test attribute"
    );
}

#[test]
fn smol_marker_on_a_sync_scenario_is_rejected() {
    let error = expand(
        quote!(tests = cases),
        quote! {
            impl Spec {
                #[scenario]
                #[smol_potat::test]
                fn reads_driver(&mut self) {}
            }
        },
    )
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        "a runtime test attribute is only supported on an async scenario"
    );
}

#[test]
fn async_fixture_requires_an_async_scenario() {
    let error = expand(
        quote!(tests = cases, async_fixture),
        quote! {
            impl Spec {
                #[scenario]
                #[smol_potat::test]
                fn reads_driver(&mut self) {}
            }
        },
    )
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        "`async_fixture` requires an async scenario with a runtime test attribute"
    );
}
