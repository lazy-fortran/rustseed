// The memory in which the compiler computes constants. What stays in it becomes the data of the program
use crate::*;

// Addresses are numbers from BASE on. First the data that stays, then the variables of the functions at work
pub const BASE: usize = 1 << 44;
const DATA_END: usize = 4000000000;
const MEMORY_END: usize = 4200000000;
const MEMORY_WORDS: usize = 525000000;
static WORD: Wide<MEMORY_WORDS> = Wide::new();
static MARK: Bytes<MEMORY_WORDS> = Bytes::new(); // for each word
const IS_ADDRESS: u8 = 1; // the word is an address in this memory or a function
const IS_WAITING: u8 = 2; // it belongs to a static whose value nobody asked for yet

pub const FUNCTION_BASE: usize = 1 << 60; // function f has the address FUNCTION_BASE + 16 f

pub fn is_function_address(n: usize) -> bool {
    n >= FUNCTION_BASE
}

pub fn function_at(n: usize) -> usize {
    let f = (n - FUNCTION_BASE) / 16;
    if n < FUNCTION_BASE || n % 16 != 0 || f == 0 || f >= FUNCTIONS.get() {
        fail(b"constant: call of something that is no function");
    }
    f
}

// ------ Pieces of data that stay

const MAX_DATA: usize = 50000000;
static DATA_TOP: Number = Number::new(); // distance from BASE
pub static PIECES: Number = Number::new();
pub static AL_START: Wide<MAX_DATA> = Wide::new();
pub static AL_SIZE: Table<MAX_DATA> = Table::new();
pub static AL_ALIGN: Table<MAX_DATA> = Table::new();
pub static AL_STATIC: Table<MAX_DATA> = Table::new(); // its definition, or 0
pub static AL_STATE: Bytes<MAX_DATA> = Bytes::new(); // used when the data is written

// Address of a new piece full of zeros. A byte behind each one keeps the address of its end apart
pub fn new_data(size: usize, align: usize) -> usize {
    let start = round_up(DATA_TOP.get(), align);
    limit(start + size + 1, DATA_END);
    DATA_TOP.set(start + size + 1);
    let a = PIECES.next() + 1;
    limit(a, MAX_DATA);
    AL_START.put(a, BASE + start);
    AL_SIZE.put(a, size);
    AL_ALIGN.put(a, align);
    BASE + start
}

// The piece to which an address belongs
pub fn piece_at(address: usize) -> usize {
    let mut low = 1;
    let mut high = PIECES.get() + 1;
    if address < BASE || address >= BASE + DATA_TOP.get() {
        fail(b"constant: an address that belongs to nothing that stays");
    }
    while high - low > 1 {
        let middle = (low + high) / 2;
        if AL_START.at(middle) <= address {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

// ------ Variables of functions at work

static STACK_TOP: Number = Number::new();

pub fn new_frame(size: usize) -> usize {
    if STACK_TOP.get() == 0 {
        STACK_TOP.set(DATA_END + 128);
    }
    let frame = STACK_TOP.get();
    let end = round_up(frame + size, 128);
    if end >= MEMORY_END {
        fail(b"constant: too much memory for variables");
    }
    for i in frame / 8..end / 8 {
        WORD.put(i, 0);
        MARK.put(i, 0);
    }
    STACK_TOP.set(end);
    BASE + frame
}

pub fn leave_frame(frame: usize) {
    STACK_TOP.set(frame - BASE);
}

// ------ Reading and writing. The high half of 16 bytes is in HIGH

pub static MARKED: Number = Number::new(); // 1: the number read last is an address

fn place_in(address: usize, width: usize) -> usize {
    if address < BASE || address + width > BASE + MEMORY_END {
        fail(b"constant: access to an address without memory");
    }
    address - BASE
}

fn mask(width: usize) -> usize {
    !0 >> (64 - 8 * width)
}

pub fn load(address: usize, width: usize) -> usize {
    let i = place_in(address, width);
    let w = i / 8;
    let m = MARK.at(w);
    if m & IS_WAITING != 0 {
        finish_static(piece_at(address));
        return load(address, width);
    }
    MARKED.set(0);
    if width > 8 {
        let high = load(address + 8, 8);
        let low = load(address, 8);
        HIGH.set(high);
        return low;
    }
    HIGH.set(0);
    let shift = i % 8;
    if shift == 0 && width == 8 {
        MARKED.set((m & IS_ADDRESS) as usize);
        return WORD.at(w);
    }
    if shift + width <= 8 {
        return WORD.at(w) >> (8 * shift) & mask(width);
    }
    let first = 8 - shift;
    WORD.at(w) >> (8 * shift) | (WORD.at(w + 1) & mask(width - first)) << (8 * first)
}

pub fn store(address: usize, n: usize, width: usize) {
    let i = place_in(address, width);
    let w = i / 8;
    if MARK.at(w) & IS_WAITING != 0 {
        fail(b"constant: writes to a static");
    }
    MARK.put(w, 0);
    let shift = i % 8;
    if shift + width <= 8 {
        let m = mask(width) << (8 * shift);
        WORD.put(w, WORD.at(w) & !m | n << (8 * shift) & m);
        return;
    }
    let first = 8 - shift;
    store(address, n, first);
    store(address + first, n >> (8 * first), width - first);
}

pub fn store_address(at: usize, n: usize) {
    store(at, n, 8);
    if at % 8 != 0 {
        fail(b"constant: an address at an odd place");
    }
    MARK.put((at - BASE) / 8, IS_ADDRESS);
}

pub fn copy_data(to: usize, from: usize, size: usize) {
    if size == 0 || to == from {
        return;
    }
    // whole words where both sides allow it, from the end that is not overwritten too early
    let back = to > from && to < from + size;
    let mut done = 0;
    while done < size {
        let rest = size - done;
        let mut at = done;
        let mut width = 1;
        if back {
            at = rest - 1;
            if rest >= 8 && (from + rest) % 8 == 0 && (to + rest) % 8 == 0 {
                width = 8;
                at = rest - 8;
            }
        } else if rest >= 8 && (from + at) % 8 == 0 && (to + at) % 8 == 0 {
            width = 8;
        }
        let n = load(from + at, width);
        if MARKED.get() == 1 {
            store_address(to + at, n);
        } else {
            store(to + at, n, width);
        }
        done += width;
    }
}

// ------ For the parts of the compiler that make data

pub fn put_number(address: usize, n: usize, width: usize) {
    store(address, n, width);
}

pub fn put_address(address: usize, to: usize) {
    store_address(address, to);
}

pub fn put_function(address: usize, f: usize) {
    store_address(address, FUNCTION_BASE + 16 * f);
}

pub fn is_address_at(address: usize) -> bool {
    address % 8 == 0 && load(address, 8) != 0 && MARKED.get() == 1
}

pub fn data_number(address: usize, form: usize) -> usize {
    load(address, width_of_form(form))
}

pub fn data_high(address: usize, form: usize) -> usize {
    load(address, width_of_form(form));
    HIGH.get()
}

// Data that is made once for each key
const DATA_HASHES: usize = 1048576;
static KD_HASH: Table<DATA_HASHES> = Table::new();
static KD_KEY: Wide<5000000> = Wide::new();
static KD_PLACE: Wide<5000000> = Wide::new();
static KD_NEXT: Table<5000000> = Table::new();
static KD: Number = Number::new();

pub fn kept_data(key: usize) -> usize {
    let mut k = KD_HASH.at(key % DATA_HASHES);
    while k != 0 && KD_KEY.at(k) != key {
        k = KD_NEXT.at(k);
    }
    KD_PLACE.at(k)
}

pub fn keep_data(key: usize, place: usize) {
    let k = KD.next() + 1;
    limit(k, 5000000);
    KD_KEY.put(k, key);
    KD_PLACE.put(k, place);
    KD_NEXT.put(k, KD_HASH.at(key % DATA_HASHES));
    KD_HASH.put(key % DATA_HASHES, k);
}

// ------ Statics

static STATIC_PLACE: Wide<MAX_DEFINITIONS> = Wide::new();

// Address of a static. Its value is computed when something reads it
pub fn static_place(d: usize) -> usize {
    if STATIC_PLACE.at(d) != 0 {
        return STATIC_PLACE.at(d);
    }
    if has(d, FOREIGN) && !is_weak(d) {
        let own = find_symbol(symbol_name(d));
        if own != 0 {
            return static_place(own);
        }
    }
    let t = exact(type_of(d));
    let size = size_of(t);
    // the marks belong to whole words
    let place = new_data(size, round_up(align_of(t), 8));
    DATA_TOP.set(round_up(DATA_TOP.get(), 8));
    let piece = PIECES.get();
    AL_STATIC.put(piece, d);
    STATIC_PLACE.put(d, place);
    let first = (place - BASE) / 8;
    for w in first..first + (size + 7) / 8 {
        MARK.put(w, IS_WAITING);
    }
    place
}

// Computes the value of a static, if that was not done yet
pub fn is_weak(d: usize) -> bool {
    let linkage = attribute_text(d, b"linkage");
    linkage != 0 && is_name(linkage, b"extern_weak")
}

pub fn finish_static(piece: usize) {
    let d = AL_STATIC.at(piece);
    if d == 0 || AL_SIZE.at(piece) == 0 {
        return;
    }
    if is_weak(d) {
        // the function of this name if there is one, else 0
        let own = find_symbol(symbol_name(d));
        MARK.put((AL_START.at(piece) - BASE) / 8, 0);
        if own != 0 {
            put_function(AL_START.at(piece), function(F_BODY, own, 0));
        }
        return;
    }
    if has(d, FOREIGN) {
        say_definition(d);
        fail(b": constant: the value of a foreign static");
    }
    let place = AL_START.at(piece);
    let first = (place - BASE) / 8;
    if MARK.at(first) & IS_WAITING == 0 {
        return;
    }
    let own = constant_place(function(F_CONSTANT, d, 0));
    for w in first..first + (AL_SIZE.at(piece) + 7) / 8 {
        MARK.put(w, 0);
    }
    copy_data(place, own, AL_SIZE.at(piece));
}
