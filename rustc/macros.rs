//! Runs the procedural macros of rustc and of the crates that it uses. For each use the input has a line "macro CRATE NAME LENGTH" and its
//! tokens in so many bytes, see proc_macro.rs. The output has the same again, followed by a line with a length and the tokens that the macro makes.

use proc_macro::{Input, TokenStream};
use std::io::{Read, Write};

fn run(name: &str, input: &mut Input) -> TokenStream {
    macro_rules! find {
        ($($library:ident: $($of_input:ident)*, $($of_item:ident)*;)*) => {
            match name {
                $(
                    $(concat!(stringify!($library), " ", stringify!($of_input)) => $library::$of_input(input.stream()),)*
                    $(concat!(stringify!($library), " ", stringify!($of_item)) => {
                        let arguments = input.stream();
                        $library::$of_item(arguments, input.stream())
                    })*
                )*
                _ => panic!("unknown macro {}", name),
            }
        };
    }
    find! {
        rustc_macros: rustc_queries symbols HashStable HashStable_Generic Decodable Encodable TyDecodable TyEncodable MetadataDecodable MetadataEncodable
            TypeFoldable Lift SessionDiagnostic,;
        chalk_derive: HasInterner Visit SuperVisit Fold Zip,;
        serde_derive: derive_serialize derive_deserialize,;
        tracing_attributes:, instrument;
    }
}

fn main() {
    let mut text = Vec::new();
    std::io::stdin().read_to_end(&mut text).expect("input");
    let mut input = Input::new(&text);
    let mut out = Vec::new();
    while !input.is_empty() {
        let head = input.word(b'\n');
        let end = head.rfind(' ').expect("length");
        let mut part = input.part(head[end + 1..].parse().expect("length"));
        let same = part.bytes();
        let name = head[..end].strip_prefix("macro ").expect("name of a macro");
        let mut made = Vec::new();
        run(name, &mut part).write(&mut made);
        out.extend(format!("{}\n", head).as_bytes());
        out.extend(same);
        out.extend(format!("{}\n", made.len()).as_bytes());
        out.extend(made);
    }
    std::io::stdout().write_all(&out).expect("output");
}
