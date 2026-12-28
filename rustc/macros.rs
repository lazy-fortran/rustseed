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
    // Some crates of macros use macros themselves. A smaller first program answers for these
    #[cfg(first)]
    let made = find! {
        displaydoc: derive_error,;
        thiserror_impl: derive_error,;
        proc_macro_hack:, proc_macro_hack;
        darling_macro: derive_field derive_from_input derive_from_meta,;
    };
    #[cfg(not(first))]
    let made = find! {
        rustc_index_macros: newtype_index,;
        rustc_macros: current_rustc_version rustc_queries symbols msg StableHash StableHash_NoContext Decodable_NoContext Encodable_NoContext
            Decodable Encodable TyDecodable TyEncodable LazyDecodable BlobDecodable MetadataEncodable TypeFoldable TypeVisitable Walkable Lift
            Diagnostic Subdiagnostic PrintAttribute, extension;
        tracing_attributes:, instrument;
        displaydoc: derive_error,;
        yoke_derive: yokeable_derive,;
        zerofrom_derive: zf_derive,;
        zerovec_derive: ule_derive varule_derive, make_ule make_varule;
        thiserror_impl: derive_error,;
        derive_where: derive_where_actual, derive_where derive_where_visited;
        derive_setters: derive_setters,;
        serde_derive: derive_serialize derive_deserialize,;
        ref_cast_impl: derive_ref_cast derive_ref_cast_custom, ref_cast_custom;
        proc_macro_hack: enum_hack, proc_macro_hack fake_call_site;
        unic_langid_macros_impl: _proc_macro_hack_lang _proc_macro_hack_script _proc_macro_hack_region _proc_macro_hack_variant_fn
            _proc_macro_hack_langid,;
        schemars_derive: derive_json_schema_wrapper derive_json_schema_repr_wrapper,;
        rustc_type_ir_macros: TypeVisitable_Generic TypeFoldable_Generic Lift_Generic GenericTypeVisitable,;
    };
    made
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
