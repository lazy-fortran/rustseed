// Procedural macros run as programs of their own, see rustc/proc_macro.rs. R3 writes what they get, and reads what they made in its
// next run: "macro CRATE NAME LENGTH", so many bytes with one line for each token, a line with a length, and the tokens made from them
use crate::*;

const MAX_REQUESTS: usize = 1000000;
const REQUEST_HASHES: usize = 65536;
static REQUEST_HASH: Table<REQUEST_HASHES> = Table::new();
static REQUESTS: Number = Number::new();
static Q_NEXT_: Table<MAX_REQUESTS> = Table::new();
static Q_MACRO: Table<MAX_REQUESTS> = Table::new(); // the words "CRATE NAME" as a name
static Q_START: Table<MAX_REQUESTS> = Table::new(); // in SOURCE
static Q_LENGTH: Table<MAX_REQUESTS> = Table::new();
static Q_ANSWER: Table<MAX_REQUESTS> = Table::new(); // in SOURCE, 0 if there is none yet
pub static WANTED: Number = Number::new();

const MAX_REQUEST_LINES: usize = 10000000;
static LINES: Number = Number::new();
static LINE_TOKEN: Table<MAX_REQUEST_LINES> = Table::new(); // the origin of each line of the request

// ------ Which macros there are

pub const OF_CALL: usize = 1; // name!(...)
pub const OF_DERIVE: usize = 2; // #[derive(name)]
pub const OF_ATTRIBUTE: usize = 3; // #[name(...)]
static PROGRAM_OF: Table<2000000> = Table::new(); // by name

pub fn enter_program(name: usize, way: usize, function: usize) {
    let d = new_definition(MACRO, name, HERE.get());
    if PROGRAM_OF.at(name) != 0 {
        fail_name(b"two macros with this name", name);
    }
    PROGRAM_OF.put(name, d);
    D_INDEX.put(d, way);
    D_OTHER.put(d, function);
    D_MODULE.put(d, HERE.get());
    enter(d);
}

pub fn is_program(d: usize) -> bool {
    D_OTHER.at(d) != 0
}

// Names of macros by example that use such a macro
static USES_PROGRAM: Bytes<2000000> = Bytes::new();

pub fn is_program_name(name: usize) -> bool {
    PROGRAM_OF.at(name) != 0 || USES_PROGRAM.at(name) != 0
}

pub fn note_programs(name: usize, first: usize, end: usize) {
    for t in first..end {
        let k = K_KIND.at(t + 1) as usize;
        // name! or derive(name)
        if K_KIND.at(t) as usize == NAME && (k == NOT || k == CLOSE) && PROGRAM_OF.at(K_VALUE.at(t)) != 0 {
            USES_PROGRAM.put(name, 1);
            return;
        }
    }
}

pub fn program_named(name: usize, way: usize) -> usize {
    let d = PROGRAM_OF.at(name);
    if d != 0 && D_INDEX.at(d) == way {
        return d;
    }
    0
}

// Whether an attribute derives with a program of the same crate as the program d
fn derives_with(a: usize, d: usize) -> bool {
    if is_attribute(a, b"derive") {
        for t in N_A.at(a) + 2..N_B.at(a) {
            if K_KIND.at(t) as usize == NAME {
                let other = program_named(K_VALUE.at(t), OF_DERIVE);
                if other != 0 && D_PARENT.at(other) == D_PARENT.at(d) {
                    return true;
                }
            }
        }
    }
    false
}

// The macro among the attributes, as a node of the list. Behind #[derive] of its crate the attribute is only a mark for that
pub fn attribute_program(attributes: usize) -> usize {
    let mut a = attributes;
    while a != 0 {
        let mut t = N_A.at(a);
        while K_KIND.at(t + 1) as usize == COLONS {
            t += 2;
        }
        let mut d = 0;
        if K_KIND.at(t) as usize == NAME {
            d = program_named(K_VALUE.at(t), OF_ATTRIBUTE);
        }
        let mut other = attributes;
        while d != 0 && other != a {
            if derives_with(other, d) {
                d = 0;
            }
            other = N_NEXT.at(other);
        }
        if d != 0 {
            return a;
        }
        a = N_NEXT.at(a);
    }
    0
}

// ------ Requests

fn hash_part(start: usize, length: usize) -> usize {
    let mut h = 5381;
    for i in start..start + length {
        h = (h * 33 + SOURCE.at(i) as usize) & 4294967295;
    }
    (h + h / 65536) % REQUEST_HASHES
}

fn same_part(a: usize, b: usize, length: usize) -> bool {
    for i in 0..length {
        if SOURCE.at(a + i) != SOURCE.at(b + i) {
            return false;
        }
    }
    true
}

// The request with these contents, 0 if it is new
fn find_request(of: usize, start: usize, length: usize) -> usize {
    let mut q = REQUEST_HASH.at(hash_part(start, length));
    while q != 0 {
        if Q_MACRO.at(q) == of && Q_LENGTH.at(q) == length && same_part(Q_START.at(q), start, length) {
            return q;
        }
        q = Q_NEXT_.at(q);
    }
    0
}

fn new_request(of: usize, start: usize, length: usize, answer: usize) -> usize {
    let q = REQUESTS.next() + 1;
    limit(q, MAX_REQUESTS);
    let h = hash_part(start, length);
    Q_MACRO.put(q, of);
    Q_START.put(q, start);
    Q_LENGTH.put(q, length);
    Q_ANSWER.put(q, answer);
    Q_NEXT_.put(q, REQUEST_HASH.at(h));
    REQUEST_HASH.put(h, q);
    q
}

static READ_AT: Number = Number::new();

fn read_length() -> usize {
    let mut n = 0;
    loop {
        let c = SOURCE.at(READ_AT.next());
        if c < b'0' || c > b'9' {
            return n;
        }
        n = n * 10 + c as usize - 48;
    }
}

fn read_request_word() {
    while SOURCE.at(READ_AT.get()) != b' ' {
        name_byte(SOURCE.at(READ_AT.next()));
    }
    READ_AT.next();
}

pub fn read_answers(file: usize) {
    READ_AT.set(F_START.at(file));
    while READ_AT.get() < F_END.at(file) {
        read_request_word();
        if !is_name(name_done(), b"macro") {
            fail(b"request of a macro expected");
        }
        read_request_word();
        name_byte(b' ');
        read_request_word();
        let of = name_done();
        let length = read_length();
        let start = READ_AT.get();
        READ_AT.set(start + length);
        let made = read_length();
        new_request(of, start, length, READ_AT.get());
        READ_AT.set(READ_AT.get() + made);
    }
}

// All requests without an answer
pub fn write_wanted() {
    for q in 1..REQUESTS.get() + 1 {
        if Q_ANSWER.at(q) == 0 {
            out(b"macro ");
            out_name(Q_MACRO.at(q));
            out(b" ");
            out_number(Q_LENGTH.at(q));
            out(b"\n");
            for i in 0..Q_LENGTH.at(q) {
                out_byte(SOURCE.at(Q_START.at(q) + i));
            }
        }
    }
    put_text(b"wanted\n");
    put_out();
    say_number(WANTED.get());
    say(b" macros to run\n");
    stop(0);
}

// ------ From tokens to lines

fn token_text(t: usize) -> usize {
    let k = K_KIND.at(t) as usize;
    if k == NAME || k == LIFETIME || k == REAL {
        return K_VALUE.at(t);
    }
    if k == OPEN_GROUP {
        return intern(b"$(");
    }
    if k == CLOSE_GROUP {
        return intern(b"$)");
    }
    append_token(t);
    name_done()
}

fn write_byte(c: u8) {
    limit(SOURCE_END.get(), MAX_SOURCE);
    SOURCE.put(SOURCE_END.next(), c);
}

fn write_number(n: usize) {
    if n > 9 {
        write_number(n / 10);
    }
    write_byte((48 + n % 10) as u8);
}

fn write_line(text: usize, origin: usize) {
    limit(LINES.get(), MAX_REQUEST_LINES);
    LINE_TOKEN.put(LINES.next(), origin);
    write_byte(b'0');
    write_byte(b' ');
    write_number(NAME_LENGTH.at(text));
    write_byte(b' ');
    for i in 0..NAME_LENGTH.at(text) {
        write_byte(NAME_BYTES.at(NAME_START.at(text) + i));
    }
    write_byte(b'\n');
}

fn write_lines(first: usize, end: usize) {
    for t in first..end {
        write_line(token_text(t), t);
    }
}

fn write_attribute(a: usize) {
    let t = N_A.at(a);
    write_line(intern(b"#"), t);
    write_line(intern(b"["), t);
    write_lines(t, N_B.at(a));
    write_line(intern(b"]"), t);
}

fn is_attribute(a: usize, name: &[u8]) -> bool {
    let t = N_A.at(a);
    K_KIND.at(t) as usize == NAME && is_name(K_VALUE.at(t), name)
}

// Behind the field or variant at t, up to the comma or the end of the bracket
fn behind_part(first: usize) -> usize {
    let mut t = first;
    let mut depth = 0;
    loop {
        let k = K_KIND.at(t) as usize;
        if closes(k) || k == END || k == COMMA && depth == 0 {
            if k == COMMA {
                t += 1;
            }
            return t;
        }
        if k == LESS {
            depth += 1;
        } else if k == GREATER && depth > 0 {
            depth -= 1;
        } else if k == SHR && depth > 1 {
            depth -= 2;
        }
        t = behind(t);
    }
}

// The tokens of a struct, enum or union without the parts that a cfg switches off
fn write_item(first: usize, end: usize) {
    let at = P.get();
    let mut t = first;
    while t < end {
        if K_KIND.at(t) as usize == HASH && K_KIND.at(t + 1) as usize == OPEN_SQUARE {
            P.set(t);
            let list = read_attributes(0);
            t = P.get();
            if !attributes_allow(list) {
                t = behind_part(t);
                continue;
            }
            let mut a = list;
            while a != 0 {
                if !is_attribute(a, b"cfg") {
                    write_attribute(a);
                }
                a = N_NEXT.at(a);
            }
        } else {
            write_line(token_text(t), t);
            t += 1;
        }
    }
    P.set(at);
}

// ------ From lines to tokens

fn is_part(name: usize, start: usize, length: usize) -> bool {
    if NAME_LENGTH.at(name) != length {
        return false;
    }
    for i in 0..length {
        if NAME_BYTES.at(NAME_START.at(name) + i) != SOURCE.at(start + i) {
            return false;
        }
    }
    true
}

fn read_answer(q: usize, call: usize, d: usize) -> usize {
    let start = TOKENS.get();
    let own = new_context(K_CONTEXT.at(call), place_of(call), d);
    READ_AT.set(Q_ANSWER.at(q));
    loop {
        let from = read_length();
        let length = read_length();
        let at = READ_AT.get();
        READ_AT.set(at + length + 1);
        if is_part(intern(b"$."), at, length) {
            return finish_tokens(start);
        }
        let mut origin = call;
        let mut context = K_CONTEXT.at(call);
        if from == 1 {
            context = own;
        } else if from > 1 {
            origin = LINE_TOKEN.at(from - 2);
            if is_part(token_text(origin), at, length) {
                emit_copy(origin, origin + 1);
                continue;
            }
            context = K_CONTEXT.at(origin);
        }
        if is_part(intern(b"$("), at, length) {
            new_token(OPEN_GROUP, 0, 0, K_PLACE.at(origin));
        } else if is_part(intern(b"$)"), at, length) {
            new_token(CLOSE_GROUP, 0, 0, K_PLACE.at(origin));
        } else {
            read_text(at, at + length, context, K_PLACE.at(origin));
            join_crate(context);
        }
    }
}

// $ crate from a program: the crate of the macro in which the program is used
fn join_crate(from: usize) {
    let t = TOKENS.get() - 2;
    let mut context = from;
    while context != 0 && is_program(macro_of_context(context)) {
        context = parent_context(context);
    }
    if context != 0 && K_KIND.at(t) as usize == DOLLAR && K_KIND.at(t + 1) as usize == NAME && K_VALUE.at(t + 1) == W_CRATE {
        K_KIND.put(t, DOLLAR_CRATE as u8);
        K_VALUE.put(t, D_CRATE.at(macro_of_context(context)));
        TOKENS.set(t + 1);
    }
}

// The tokens that the macro d makes from the lines written since start
fn run_program(d: usize, start: usize, call: usize) -> usize {
    let length = SOURCE_END.get() - start;
    name_name(D_NAME.at(D_PARENT.at(d)));
    name_byte(b' ');
    name_name(D_OTHER.at(d));
    let of = name_done();
    let mut q = find_request(of, start, length);
    if q == 0 {
        q = new_request(of, start, length, 0);
        WANTED.next();
    } else {
        SOURCE_END.set(start);
    }
    if Q_ANSWER.at(q) == 0 {
        return finish_tokens(TOKENS.get());
    }
    read_answer(q, call, d)
}

fn begin_request() -> usize {
    LINES.set(0);
    SOURCE_END.get()
}

fn end_part() {
    write_line(intern(b"$."), 0);
}

pub fn expand_program(d: usize, open: usize, call: usize) -> usize {
    let start = begin_request();
    write_lines(open + 1, K_VALUE.at(open));
    end_part();
    run_program(d, start, call)
}

// Reads the items that begin at token first
fn read_made(first: usize, owner: usize) {
    let at = P.get();
    let split = SPLIT.get();
    SPLIT.set(0);
    P.set(first);
    while !is(END) {
        read_item(HERE.get(), owner);
    }
    P.set(at);
    SPLIT.set(split);
}

// The same with a macro by example, whose rules begin with derive(). It gets the item in brackets
fn derive_rules(first: usize, call: usize) {
    let end = P.get();
    let open = TOKENS.get();
    new_token(OPEN, 0, 0, K_PLACE.at(first));
    emit_copy(first, end);
    new_token(CLOSE, 0, 0, K_PLACE.at(first));
    finish_tokens(open);
    P.set(call);
    use_macro(read_path(true), open, 0);
    P.set(end);
}

// #[derive(name)] at token call of the item d, which reaches from first to P
pub fn derive_program(d: usize, first: usize, call: usize) {
    let of = program_named(K_VALUE.at(call), OF_DERIVE);
    if of == 0 {
        derive_rules(first, call);
        return;
    }
    let start = begin_request();
    let mut a = D_ATTRIBUTES.at(d);
    while a != 0 {
        if !is_attribute(a, b"derive") && !is_attribute(a, b"cfg") {
            write_attribute(a);
        }
        a = N_NEXT.at(a);
    }
    write_item(first, P.get());
    end_part();
    read_made(run_program(of, start, call), 0);
}

// The macro in the attribute a on the item at P
pub fn apply_attribute(a: usize, attributes: usize, owner: usize) {
    let mut call = N_A.at(a);
    while K_KIND.at(call + 1) as usize == COLONS {
        call += 2;
    }
    let start = begin_request();
    if call + 1 < N_B.at(a) {
        write_lines(call + 2, K_VALUE.at(call + 1));
    }
    end_part();
    let mut other = attributes;
    while other != 0 {
        if other != a && !is_attribute(other, b"cfg") {
            write_attribute(other);
        }
        other = N_NEXT.at(other);
    }
    let first = P.get();
    skip_item();
    write_lines(first, P.get());
    end_part();
    read_made(run_program(program_named(K_VALUE.at(call), OF_ATTRIBUTE), start, call), owner);
}
