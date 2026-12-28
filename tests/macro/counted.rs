// A procedural macro. rustc loads it as a library: it adds the number of fields to a struct, and fails for anything else
extern crate proc_macro;
use proc_macro::{Delimiter, TokenStream, TokenTree};

thread_local!(static USES: std::cell::Cell<usize> = std::cell::Cell::new(0)); // of this library, in a thread of rustc

#[proc_macro_derive(Counted, attributes(skipped))]
pub fn counted(input: TokenStream) -> TokenStream {
    let uses = USES.with(|n| {
        n.set(n.get() + 1);
        n.get()
    });
    let mut name = None;
    let mut last = String::new();
    for token in input {
        match token {
            TokenTree::Ident(word) => {
                if last == "struct" {
                    name = Some(word.to_string());
                }
                last = word.to_string();
            }
            TokenTree::Group(group) if group.delimiter() == Delimiter::Brace && name.is_some() => {
                let text: Vec<String> = group.stream().into_iter().map(|t| t.to_string()).collect();
                let fields = text.iter().filter(|t| *t == ":").count() - text.iter().filter(|t| t.contains("skipped")).count();
                return format!("impl {} {{ pub const FIELDS: usize = {}; pub const USE: usize = {}; }}", name.unwrap(), fields, uses).parse().unwrap();
            }
            _ => {}
        }
    }
    "compile_error!(\"Counted is for structs with names of fields\");".parse().unwrap()
}
