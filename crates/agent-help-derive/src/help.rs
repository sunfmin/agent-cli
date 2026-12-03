//! `#[derive(Help)]`: an enum whose variants, each with its help, are made
//! into an `agent_help::Table`.

use heck::ToSnakeCase;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Meta, Variant};

use crate::docs;

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream> {
    let Data::Enum(data) = &input.data else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "#[derive(Help)] is for an enum: its variants are the table's entries",
        ));
    };

    // Every variant is read before any error is returned, so one build names
    // every variant that lacks help.
    let mut entries = Vec::new();
    let mut errors: Option<syn::Error> = None;
    for variant in &data.variants {
        match help(variant) {
            Ok(markdown) => entries.push((variant, markdown)),
            Err(e) => match &mut errors {
                Some(all) => all.combine(e),
                None => errors = Some(e),
            },
        }
    }
    if let Some(errors) = errors {
        return Err(errors);
    }

    let enum_name = &input.ident;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    // Each entry is a `const` of its own, which `ENTRIES` lists and `entry`
    // borrows (promoted to `'static`): no index, so a crate checked by Flux
    // can derive this and have nothing to prove. The anonymous `const _`
    // keeps those names out of the deriving crate.
    let consts: Vec<_> = (0..entries.len())
        .map(|i| quote::format_ident!("__AGENT_HELP_ENTRY_{i}"))
        .collect();
    let definitions = entries.iter().zip(&consts).map(|((variant, markdown), c)| {
        let name = variant.ident.to_string().to_snake_case();
        quote!(const #c: ::agent_help::Entry = ::agent_help::Entry { name: #name, markdown: #markdown };)
    });
    let arms = entries.iter().zip(&consts).map(|((variant, _), c)| {
        let ident = &variant.ident;
        quote!(Self::#ident { .. } => &#c)
    });
    Ok(quote! {
        const _: () = {
            #(#definitions)*

            impl #impl_generics ::agent_help::Table for #enum_name #type_generics #where_clause {
                const ENTRIES: &'static [::agent_help::Entry] = &[#(#consts),*];

                fn entry(&self) -> &'static ::agent_help::Entry {
                    match *self {
                        #(#arms,)*
                    }
                }
            }
        };
    })
}

/// A variant's help, as an expression of type `&'static str`.
fn help(variant: &Variant) -> syn::Result<TokenStream> {
    let mut overrides = variant.attrs.iter().filter(|a| a.path().is_ident("help"));
    if let Some(attr) = overrides.next() {
        if let Some(second) = overrides.next() {
            return Err(syn::Error::new_spanned(
                second,
                format!("variant `{}` has two #[help]: keep one", variant.ident),
            ));
        }
        let Meta::NameValue(pair) = &attr.meta else {
            return Err(syn::Error::new_spanned(
                attr,
                "write #[help = \"...\"] or #[help = include_str!(\"...\")]",
            ));
        };
        let value = &pair.value;
        return Ok(quote!(#value));
    }

    docs::markdown(&variant.attrs).ok_or_else(|| {
        syn::Error::new_spanned(
            &variant.ident,
            format!(
                "variant `{}` has no help: write a doc comment (`///`) on it, \
                 or #[help = \"...\"]",
                variant.ident
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    fn error_of(input: DeriveInput) -> String {
        expand(&input)
            .expect_err("the derive accepted it")
            .into_iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The expansion, as `quote` prints it: token text joined by spaces.
    fn expansion_of(input: DeriveInput) -> String {
        expand(&input).expect("the derive refused it").to_string()
    }

    #[test]
    fn a_struct_is_refused() {
        let error = error_of(parse_quote! {
            /// Sign in.
            struct Command;
        });
        assert_eq!(
            error,
            "#[derive(Help)] is for an enum: its variants are the table's entries"
        );
    }

    #[test]
    fn every_variant_without_help_is_named_in_one_error() {
        let error = error_of(parse_quote! {
            enum Command {
                /// Signs in.
                SignIn,
                SignOut,
                Status { verbose: bool },
            }
        });
        assert_eq!(
            error,
            "variant `SignOut` has no help: write a doc comment (`///`) on it, \
             or #[help = \"...\"]\n\
             variant `Status` has no help: write a doc comment (`///`) on it, \
             or #[help = \"...\"]"
        );
    }

    #[test]
    fn a_second_help_is_refused() {
        let error = error_of(parse_quote! {
            enum Command {
                #[help = "Signs in."]
                #[help = "Logs in."]
                SignIn,
            }
        });
        assert_eq!(error, "variant `SignIn` has two #[help]: keep one");
    }

    #[test]
    fn a_help_that_is_not_name_value_is_refused() {
        let error = error_of(parse_quote! {
            enum Command {
                #[help("Signs in.")]
                SignIn,
            }
        });
        assert_eq!(
            error,
            "write #[help = \"...\"] or #[help = include_str!(\"...\")]"
        );
    }

    #[test]
    fn each_variant_is_an_entry_named_in_snake_case_in_order() {
        let expansion = expansion_of(parse_quote! {
            enum Command {
                /// Signs in.
                SignIn,
                /// Shows the status.
                Status { verbose: bool },
            }
        });
        let first = expansion
            .find("name : \"sign_in\"")
            .unwrap_or_else(|| panic!("{expansion}"));
        let second = expansion
            .find("name : \"status\"")
            .unwrap_or_else(|| panic!("{expansion}"));
        assert!(first < second, "{expansion}");
        assert!(
            expansion.contains(
                "const ENTRIES : & 'static [:: agent_help :: Entry] = & \
                 [__AGENT_HELP_ENTRY_0 , __AGENT_HELP_ENTRY_1]"
            ),
            "{expansion}"
        );
        assert!(
            expansion.contains("Self :: SignIn { .. } => & __AGENT_HELP_ENTRY_0"),
            "{expansion}"
        );
        assert!(
            expansion.contains("Self :: Status { .. } => & __AGENT_HELP_ENTRY_1"),
            "{expansion}"
        );
    }

    #[test]
    fn a_help_attribute_is_the_markdown_in_place_of_the_doc_comment() {
        let expansion = expansion_of(parse_quote! {
            enum Command {
                /// Signs in.
                #[help = include_str!("sign-in.md")]
                SignIn,
            }
        });
        assert!(
            expansion.contains("markdown : include_str ! (\"sign-in.md\")"),
            "{expansion}"
        );
        assert!(!expansion.contains("Signs in."), "{expansion}");
    }

    #[test]
    fn a_doc_comment_is_the_markdown_without_a_help_attribute() {
        let expansion = expansion_of(parse_quote! {
            enum Command {
                /// Signs in.
                SignIn,
            }
        });
        assert!(
            expansion.contains("markdown : :: core :: concat ! (\"Signs in.\" ,)"),
            "{expansion}"
        );
    }
}
