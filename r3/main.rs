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

// Adds the bytes of a name from FROM on
fn name_part(name: usize, from: usize, end: usize) {
    for i in from..end {
        name_byte(NAME_BYTES.at(NAME_START.at(name) + i));
    }
}

// Where byte C is in a name, or its length
fn byte_place(name: usize, c: usize) -> usize {
    let mut i = 0;
    while i < NAME_LENGTH.at(name) && NAME_BYTES.at(NAME_START.at(name) + i) as usize != c {
        i += 1;
    }
    i
}

// NAME=ID is a crate that has another name where it is used. The function gives NAME or ID, which are the same without =
fn half(word: usize, second: bool) -> usize {
    let middle = byte_place(word, 61);
    if middle == NAME_LENGTH.at(word) {
        return word;
    }
    if second {
        name_part(word, middle + 1, NAME_LENGTH.at(word));
    } else {
        name_part(word, 0, middle);
    }
    name_done()
}

// A folder of a package stands for its file src/lib.rs
fn source_file(path: usize) -> usize {
    let length = NAME_LENGTH.at(path);
    if length == 0 || NAME_BYTES.at(NAME_START.at(path) + length - 1) == 115 && NAME_BYTES.at(NAME_START.at(path) + length - 3) == 46 {
        return path;
    }
    name_part(path, 0, length);
    name_text(b"/src/lib.rs");
    name_done()
}

fn new_extern(c: usize, word: usize) {
    new_setting(c, b'e' as usize, half(word, false), half(word, true));
}

// The version of a package from its folder, vendor/NAME-VERSION
fn package_version(path: usize) -> usize {
    let mut from = 0;
    let mut end = 0;
    let bytes = NAME_START.at(path);
    for i in 1..NAME_LENGTH.at(path) {
        let c = NAME_BYTES.at(bytes + i);
        if from == 0 && NAME_BYTES.at(bytes + i - 1) == 45 && c >= 48 && c <= 57 {
            from = i;
        }
        if c == 47 && end < from {
            end = i;
        }
    }
    if end < from {
        end = NAME_LENGTH.at(path);
    }
    name_part(path, from, end);
    name_done()
}

// Number I of a version: numbers between points, then perhaps - or + with a word
fn version_part(version: usize, i: usize) -> usize {
    let mut n = 0;
    for j in 0..NAME_LENGTH.at(version) {
        let c = NAME_BYTES.at(NAME_START.at(version) + j);
        if c < 48 || c > 57 {
            n += 1;
        } else if n == i {
            name_byte(c);
        }
    }
    name_done()
}

fn new_variable_of(c: usize, name: usize, value: usize) {
    new_setting(c, b'v' as usize, name, value);
}

fn new_crate(word: usize) {
    let c = CRATES.next() + 1;
    limit(c, MAX_CRATES);
    let name = half(word, false);
    C_NAME.put(c, name);
    C_ID.put(c, half(word, true));
    C_EDITION.put(c, number_in(read_word()));
    let path = read_rest();
    C_FILE.put(c, source_file(path));
    let version = package_version(path);
    if version != W_NOTHING {
        new_variable_of(c, intern(b"CARGO_PKG_VERSION"), version);
        new_variable_of(c, intern(b"CARGO_PKG_VERSION_MAJOR"), version_part(version, 0));
        new_variable_of(c, intern(b"CARGO_PKG_VERSION_MINOR"), version_part(version, 1));
        new_variable_of(c, intern(b"CARGO_PKG_VERSION_PATCH"), version_part(version, 2));
    }
    if is_name(name, b"core") {
        CORE.set(c);
    } else if STD.get() != 0 {
        new_extern(c, intern(b"core"));
        new_extern(c, intern(b"alloc"));
        new_extern(c, intern(b"std"));
    }
    if is_name(name, b"std") {
        STD.set(c);
    }
}

// The first file names the crates in their order, each one behind those that it uses:
//   crate NAME[=ID] EDITION PATH    followed by its settings, those before the first crate hold for all
//   uses NAME[=ID]...               other crates. Those behind std also use core, alloc and std
//   with FEATURE...                 cfg NAME[=VALUE]...           env NAME VALUE
// A crate of procedural macros has no path, but these settings, WAY is call, derive or attribute:
//   macro WAY NAME[=FUNCTION]...
// # begins a remark, and macros is a mark for the builder. answers FILE says what these macros made, see programs.rs
fn read_plan() {
    AT_LINE.set(F_START.at(1));
    while AT_LINE.get() < F_END.at(1) {
        let word = read_word();
        if is_name(word, b"crate") {
            new_crate(read_word());
        } else if is_name(word, b"cfg") {
            while !line_end(AT_LINE.get()) {
                new_setting(CRATES.get(), b'c' as usize, read_word(), 0);
            }
        } else if is_name(word, b"with") {
            while !line_end(AT_LINE.get()) {
                let feature = read_word();
                name_text(b"feature=");
                name_part(feature, 0, NAME_LENGTH.at(feature));
                new_setting(CRATES.get(), b'c' as usize, name_done(), 0);
            }
        } else if is_name(word, b"uses") {
            while !line_end(AT_LINE.get()) {
                new_extern(CRATES.get(), read_word());
            }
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
            while !line_end(AT_LINE.get()) {
                let made = read_word();
                new_setting(CRATES.get(), kind, half(made, false), half(made, true));
            }
        } else if is_name(word, b"answers") {
            read_answers(find_file(read_rest()));
        } else if is_name(word, b"#") {
            read_rest();
        } else if word != W_NOTHING && !is_name(word, b"macros") {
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
