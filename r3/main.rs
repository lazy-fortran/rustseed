// R3: translates Rust to assembly
mod assembly;
mod builtin;
mod calls;
mod captures;
mod check;
mod code;
mod collect;
mod convention;
mod drops;
mod emit;
mod generators;
mod host;
mod infer;
mod interpret;
mod intrinsics;
mod items;
mod layout;
mod lexer;
mod lower;
mod macros;
mod memory;
mod parse;
mod patterns;
mod probe;
mod programs;
mod reals;
mod registers;
mod resolve;
mod shorten;
mod steps;
mod text;
mod traits;
mod tree;
mod types;
use assembly::*;
use builtin::*;
use calls::*;
use captures::*;
use check::*;
use code::*;
use collect::*;
use convention::*;
use drops::*;
use emit::*;
use generators::*;
use host::*;
use infer::*;
use interpret::*;
use intrinsics::*;
use items::*;
use layout::*;
use lexer::*;
use lower::*;
use macros::*;
use memory::*;
use parse::*;
use patterns::*;
use probe::*;
use programs::*;
use reals::*;
use registers::*;
use resolve::*;
use shorten::*;
use steps::*;
use text::*;
use traits::*;
use tree::*;
use types::*;

static AT_LINE: Number = Number::new();

fn line_end(at: usize) -> bool {
    at >= F_END.at(1) || SOURCE.at(at) == 10
}

fn read_word() -> usize {
    let mut at = AT_LINE.get();
    while !line_end(at) && SOURCE.at(at) != 32 {
        name_byte(SOURCE.at(at));
        at += 1;
    }
    if !line_end(at) {
        at += 1;
    }
    AT_LINE.set(at);
    name_done()
}

fn read_rest() -> usize {
    let mut at = AT_LINE.get();
    while !line_end(at) {
        name_byte(SOURCE.at(at));
        at += 1;
    }
    AT_LINE.set(at);
    name_done()
}

fn number_in(name: usize) -> usize {
    let mut n = 0;
    for i in 0..NAME_LENGTH.at(name) {
        n = n * 10 + NAME_BYTES.at(NAME_START.at(name) + i) as usize - 48;
    }
    n
}

// The first file names the crates in their order, each one behind those that it uses:
//   crate ID NAME EDITION FILE      followed by its settings, those before the first crate hold for all
//   cfg NAME[=VALUE]                extern NAME ID                env NAME VALUE
// A crate of procedural macros has no file, but these settings, WAY is call, derive or attribute:
//   macro WAY NAME FUNCTION
// answers FILE says what these macros made, see programs.rs
fn read_plan() {
    AT_LINE.set(F_START.at(1));
    while AT_LINE.get() < F_END.at(1) {
        let word = read_word();
        if is_name(word, b"crate") {
            let c = CRATES.next() + 1;
            limit(c, MAX_CRATES);
            C_ID.put(c, read_word());
            C_NAME.put(c, read_word());
            C_EDITION.put(c, number_in(read_word()));
            C_FILE.put(c, read_rest());
            if is_name(C_NAME.at(c), b"core") {
                CORE.set(c);
            }
            if is_name(C_NAME.at(c), b"std") {
                STD.set(c);
            }
        } else if is_name(word, b"cfg") {
            let name = read_rest();
            new_setting(CRATES.get(), b'c' as usize, name, 0);
        } else if is_name(word, b"extern") {
            let name = read_word();
            new_setting(CRATES.get(), b'e' as usize, name, read_rest());
        } else if is_name(word, b"env") {
            let name = read_word();
            new_setting(CRATES.get(), b'v' as usize, name, read_rest());
        } else if is_name(word, b"macro") {
            let way = read_word();
            let mut kind = OF_CALL;
            if is_name(way, b"derive") {
                kind = OF_DERIVE;
            } else if is_name(way, b"attribute") {
                kind = OF_ATTRIBUTE;
            }
            let name = read_word();
            new_setting(CRATES.get(), kind, name, read_rest());
        } else if is_name(word, b"answers") {
            read_answers(find_file(read_rest()));
        } else if word != W_NOTHING {
            fail_name(b"unknown word in the plan", word);
        }
        AT_LINE.next();
    }
}

// The function main of the last crate
fn main_function() -> usize {
    let root = C_ROOT.at(CRATES.get());
    let d = lookup(root, intern(b"main"), VALUES, root);
    if d == 0 {
        fail(b"no function main");
    }
    d
}

fn main() {
    TOKENS.set(1);
    NODES.set(1);
    DEFINITIONS.set(1);
    start_words();
    start_primitives();
    start_types();
    read_archive();
    read_plan();
    for c in 1..CRATES.get() + 1 {
        read_crate(c);
        say_name(C_ID.at(c));
        say(b" ");
        say_number(TOKENS.get());
        say(b" tokens, ");
        say_number(NODES.get());
        say(b" nodes, ");
        say_number(DEFINITIONS.get());
        say(b" definitions\n");
    }
    if WANTED.get() > 0 {
        write_wanted(); // without what the macros make, names are unknown
    }
    ALL_READ.set(1);
    enter_language_items();
    start_traits();
    enter_impls();
    enter_symbols();
    read_early_bodies();
    if WANTED.get() > 0 {
        write_wanted();
    }
    emit_program(main_function());
    stop(0);
}
