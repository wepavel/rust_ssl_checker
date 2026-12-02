use proc_macro::TokenStream;

use quote::quote;
use syn::{DeriveInput, parse_macro_input};

/// Generates a `Service::dcl` constant with the service name.
#[proc_macro_derive(Service)]
pub fn derive_service(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let ident = input.ident;
    let name = ident.to_string();

    quote! {
        impl #ident {
            #[allow(non_upper_case_globals)]
            pub const dcl: &'static str = #name;
        }
    }
    .into()
}
