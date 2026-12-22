//! Attribute macros for Cordforge's command and event router.
use proc_macro::TokenStream;
use quote::quote;
use syn::{ItemFn, LitStr, parse_macro_input};
fn expand(attr: TokenStream, item: TokenStream, command: bool) -> TokenStream {
    let label = parse_macro_input!(attr as LitStr);
    let mut function = parse_macro_input!(item as ItemFn);
    if function.sig.asyncness.is_none() || function.sig.inputs.len() != 1 {
        return syn::Error::new_spanned(
            function.sig,
            "expected async fn handler(ctx: Context) -> Result<()>",
        )
        .into_compile_error()
        .into();
    }
    let ident = function.sig.ident.clone();
    let visibility = function.vis.clone();
    function.vis = syn::Visibility::Inherited;
    let handler = if command {
        quote! {bot.command(stringify!(#ident),#label,#ident)}
    } else {
        quote! {bot.on(#label,#ident)}
    };
    quote! {#visibility fn #ident(bot: ::cordforge::bot::Bot)->::cordforge::bot::Bot{
    #function
    #handler
    }}
    .into()
}
/// Register a slash command using the function name and a description.
#[proc_macro_attribute]
pub fn command(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand(attr, item, true)
}
/// Register an event name or a routing key such as component:help.
#[proc_macro_attribute]
pub fn event(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand(attr, item, false)
}
