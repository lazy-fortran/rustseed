// The assembly of a program: all functions that its main function needs, then their data
use crate::*;

// ------ Functions that are still to be written

static QUEUE: Table<20000000> = Table::new();
static QUEUED: Number = Number::new();
static FUN_WANTED: Bytes<20000000> = Bytes::new();

pub fn want_function(f: usize) {
    if FUN_WANTED.at(f) == 0 {
        FUN_WANTED.put(f, 1);
        QUEUE.put(QUEUED.next(), f);
    }
}

// A foreign function: it stands in the runtime of the processor, in assembly
fn is_foreign(f: usize) -> bool {
    FUN_KIND.at(f) as usize == F_EXTERN || FUN_KIND.at(f) as usize == F_NAMED
}

pub fn put_target(f: usize) {
    if FUN_KIND.at(f) as usize == F_NAMED {
        let own = find_symbol(FUN_OF.at(f));
        if own == 0 {
            put_name(FUN_OF.at(f));
        } else {
            put_target(function(F_BODY, own, 0));
        }
        return;
    }
    if is_foreign(f) {
        put_name(symbol_name(FUN_OF.at(f)));
        return;
    }
    want_function(f);
    put_byte(b'f' as usize);
    put_digits(f);
}

fn comment_name(f: usize) {
    let k = FUN_KIND.at(f) as usize;
    if k == F_BODY || k == F_CONSTANT || k == F_BUILD {
        put_text(b"! ");
        put_name(D_NAME.at(FUN_OF.at(f)));
    } else if k == F_CLOSURE {
        put_text(b"! closure in ");
        put_name(D_NAME.at(body_owner(FUN_OF.at(f))));
    } else if k == F_DROP {
        put_text(b"! drop");
    }
    put_byte(10);
}

fn emit_function(f: usize) {
    build(f);
    put_text(b":f");
    put_digits(f);
    put_byte(32);
    comment_name(f);
    write_function(f);
}

// ------ Data. A piece gets its place when something needs it. t6 is the address of the first one with other numbers than 0. Large
// pieces of zeros are in front of it and not in the program

static DATA_QUEUE: Table<50000000> = Table::new();
static DATA_QUEUED: Number = Number::new();
static DATA_AT: Wide<50000000> = Wide::new(); // distance from t6
static DATA_SIZE: Number = Number::new();
static ZERO_SIZE: Number = Number::new();
const LARGE: usize = 4096;
const GREATEST_ALIGN: usize = 4096; // that of the memory for the data

fn is_zero(piece: usize) -> bool {
    let start = AL_START.at(piece);
    for i in 0..AL_SIZE.at(piece) / 8 {
        if load(start + 8 * i, 8) != 0 {
            return false;
        }
    }
    load(start + AL_SIZE.at(piece) / 8 * 8, 8) << 8 >> 8 == 0 || AL_SIZE.at(piece) % 8 == 0
}

fn want_data(piece: usize) {
    if AL_STATE.at(piece) != 0 {
        return;
    }
    AL_STATE.put(piece, 1);
    let d = AL_STATIC.at(piece);
    if d != 0 && has(d, FOREIGN) && !is_weak(d) {
        fail_name(b"the program needs the static", symbol_name(d));
    }
    let size = AL_SIZE.at(piece);
    let mut align = AL_ALIGN.at(piece);
    if align < 8 {
        align = 8;
    }
    if align > GREATEST_ALIGN {
        fail(b"compiler: alignment too large");
    }
    if size >= LARGE {
        finish_static(piece);
        if is_zero(piece) {
            ZERO_SIZE.set(round_up(ZERO_SIZE.get() + size, align));
            let distance: usize = 0;
            DATA_AT.put(piece, distance.wrapping_sub(ZERO_SIZE.get()));
            return;
        }
    }
    let start = round_up(DATA_SIZE.get(), align);
    DATA_AT.put(piece, start);
    DATA_SIZE.set(start + round_up(size, 8));
    DATA_QUEUE.put(DATA_QUEUED.next(), piece);
}

// Distance of an address in the memory of constants from t6
pub fn data_distance(address: usize) -> usize {
    let piece = piece_at(address);
    want_data(piece);
    DATA_AT.at(piece).wrapping_add(address - AL_START.at(piece))
}

// The numbers of 8 bytes that are addresses: the distance of each one from the one before it, and 1 for functions
const MAX_ADDRESSES: usize = 100000000;
static ADDRESS_GAP: Table<MAX_ADDRESSES> = Table::new();
static ADDRESSES: Number = Number::new();
static LAST_ADDRESS: Number = Number::new(); // the place behind it
static WRITTEN: Number = Number::new(); // bytes of data so far
static ZEROS: Number = Number::new(); // of them zeros that are not written yet

// All data is kept until the last function was written
fn out_zeros() {
    if ZEROS.get() != 0 {
        out(b"zeros ");
        out_digits(ZEROS.get());
        out_byte(10);
        ZEROS.set(0);
    }
}

fn out_digits(n: usize) {
    if n > 15 {
        out_digits(n >> 4);
    }
    out_digit(n & 15);
}

fn out_digit(n: usize) {
    if n < 10 {
        out_byte(48 + n as u8);
    } else {
        out_byte(87 + n as u8);
    }
}

fn out_word(n: usize) {
    if n == 0 {
        ZEROS.set(ZEROS.get() + 8);
        return;
    }
    out_zeros();
    for i in 0..8 {
        out_digit(n >> (8 * i + 4) & 15);
        out_digit(n >> (8 * i) & 15);
        out_byte(32);
    }
    out_byte(10);
}

fn mark_address(is_function: bool) {
    let gap = (WRITTEN.get() - LAST_ADDRESS.get()) / 8;
    LAST_ADDRESS.set(WRITTEN.get());
    let i = ADDRESSES.next();
    limit(i, MAX_ADDRESSES);
    ADDRESS_GAP.put(i, 2 * gap + is_function as usize);
}

fn emit_data(piece: usize) {
    finish_static(piece);
    while WRITTEN.get() < DATA_AT.at(piece) {
        out_word(0);
        WRITTEN.set(WRITTEN.get() + 8);
    }
    let start = AL_START.at(piece);
    let size = AL_SIZE.at(piece);
    for i in 0..(size + 7) / 8 {
        let n = word_of(start, size, i);
        if MARKED.get() == 0 {
            out_word(n);
        } else if is_function_address(n) {
            mark_address(true);
            out_zeros();
            let f = function_at(n);
            out_function(f);
        } else {
            let own = piece_at(n);
            if AL_SIZE.at(own) == 0 {
                out_word(AL_ALIGN.at(own));
            } else {
                mark_address(false);
                out_word(data_distance(n));
            }
        }
        WRITTEN.set(WRITTEN.get() + 8);
    }
}

// The distance of a function from the place behind these 4 bytes
fn out_function(f: usize) {
    out_byte(b'>');
    let entry = entry_for(f);
    if entry != 0 {
        out_byte(b'c');
        out_digits(entry);
    } else if is_foreign(f) {
        out_name(symbol_name(FUN_OF.at(f)));
    } else {
        want_function(f);
        out_byte(b'f');
        out_digits(f);
    }
    out(b"\n00 00 00 00\n");
}

fn word_of(start: usize, size: usize, i: usize) -> usize {
    let rest = size - 8 * i;
    if rest >= 8 {
        return load(start + 8 * i, 8);
    }
    // the bytes behind the piece are not its own
    let mut n = 0;
    let mut j = rest;
    while j > 0 {
        j -= 1;
        n = n << 8 | load(start + 8 * i + j, 1);
    }
    n
}

fn number_line(name: &[u8], n: usize, bytes: usize) {
    put_text(name);
    for i in 0..bytes {
        put_byte(32);
        put_digits(n >> (8 * i + 4) & 15);
        put_digits(n >> (8 * i) & 15);
    }
    put_byte(10);
}

// ------ The program

// Calls the functions that a program names in the section .init_array, with the arguments of main and the environment
fn emit_initializers() {
    // a block for x_call_c with three arguments
    put_text(b":run_initializers\npush t7\nstack_to t7\nload64 t2 t7 10\nreserve 58\npush t2\npush t1\npush t0\n");
    for d in 1..DEFINITIONS.get() {
        if definition(d) == STATIC && attribute(d, b"used") != 0 {
            let place = static_place(d);
            want_data(piece_at(place));
            let section = attribute_text(d, b"link_section");
            if section != 0 && starts_with(section, b".init_array") {
                put_text(b"load64 t2 t6 ");
                put_digits(data_distance(place));
                put_text(b"\nstack_to t0\nset t1 0\ncall x_call_c\n");
            }
        }
    }
    put_text(b"stack_from t7\npop t7\nreturn\n");
    forget_last();
}

fn name_root(name: &[u8]) {
    put_byte(b':' as usize);
    put_text(name);
    put_text(b"\njump ");
    let d = find_symbol(intern(name));
    if d == 0 {
        fail_name(b"the program needs the function", intern(name));
    }
    put_target(function(F_BODY, d, 0));
    put_byte(10);
}

// Writes the program that begins with this main function
pub fn emit_program(main: usize) {
    let result = list_at(exact_list(signature_of(main)), 0);
    let start = function(F_BODY, language(b"start"), list_of(result));
    // main(count, arguments) calls start(own main, count, arguments, 0: the usual way with closed pipes)
    put_text(b":main\nreserve 10\nstack_to t2\nstore64 t1 t2 0\nset t1 0\nstore64 t1 t2 8\ncopy t1 t0\n");
    function_into(function(F_BODY, main, 0), 0);
    put_text(b"call ");
    put_target(start);
    put_text(b"\ndrop 10\nreturn\n");
    name_root(b"start_program");
    emit_initializers();
    let mut i = 0;
    let mut j = 0;
    while i < QUEUED.get() || j < DATA_QUEUED.get() || write_entries() {
        if i < QUEUED.get() {
            emit_function(QUEUE.at(i));
            i += 1;
        } else if j < DATA_QUEUED.get() {
            emit_data(DATA_QUEUE.at(j));
            j += 1;
        }
    }
    out_zeros();
    number_line(b":size_of_zeros", ZERO_SIZE.get(), 8);
    number_line(b":size_of_data", WRITTEN.get(), 8);
    number_line(b":count_of_addresses", ADDRESSES.get(), 8);
    put_text(b":addresses\n");
    for k in 0..ADDRESSES.get() {
        number_line(b"", ADDRESS_GAP.at(k), 4);
    }
    put_text(b":data\n");
    put_out();
    // the header of the file gives its length as the distance of a name, which is shorter by up to 6c
    put_text(b"zeros 80\n:end_of_file\nzeros 8\n:end_of_memory\n");
}
