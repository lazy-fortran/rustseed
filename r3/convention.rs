// The convention of C for extern "C": what Linux and code of other compilers get as the address of such a function is an entry of its
// own, which takes the arguments from where C puts them, and a call through such a pointer puts them there. Everything else between two
// functions of a program goes the short way of steps.rs.
//
// The first arguments of C are in registers, here together in a block of the memory: 6 or 8 whole numbers, then 8 real ones. Behind it
// are those that found no register. A result of more than 16 bytes goes to an address, which x86-64 gets as the first whole number. ARM64
// gets it in a register of its own, whose place is behind the real numbers. On ARM64 an argument of more than 16 bytes is the address of a
// copy
use crate::*;

const REALS: usize = 8;

fn on_arm() -> bool {
    setting(0, b'c', intern(b"target_arch=aarch64")) != 0
}

fn wholes() -> usize {
    if on_arm() { 8 } else { 6 }
}

fn result_address() -> usize {
    if on_arm() { 128 } else { 0 }
}

// The distance in the block to those without a register
fn stacked_from() -> usize {
    if on_arm() { 136 } else { 112 }
}

static WHOLE_USED: Number = Number::new(); // used so far
static REAL_USED: Number = Number::new();
static STACKED: Number = Number::new(); // bytes
static COPIED: Number = Number::new(); // bytes of arguments that are addresses

fn is_address(t: usize) -> bool {
    on_arm() && form_of(t) == PIECE && size_of(t) > 16
}

fn begin_block(result: usize) {
    WHOLE_USED.set((is_large_result(result) && !on_arm()) as usize);
    REAL_USED.set(0);
    STACKED.set(0);
    COPIED.set(0);
}

fn has_real(t: usize) -> bool {
    let k = kind_of(t);
    if k == Y_ARRAY {
        return has_real(first_of(t));
    }
    if k != Y_TUPLE && (k != Y_DEFINED || definition(first_of(t)) == ENUM) {
        return is_real(t);
    }
    let l = field_types(t, 0);
    for i in 0..list_count(l) {
        if has_real(list_at(l, i)) {
            return true;
        }
    }
    false
}

// The place of the next argument in the block
fn next_in_block(t: usize) -> usize {
    let mut size = round_up(size_of(t), 8);
    if is_address(t) {
        COPIED.set(COPIED.get() + size);
        size = 8;
    }
    if is_real(t) {
        if REAL_USED.get() < REALS {
            return 8 * (wholes() + REAL_USED.next());
        }
    } else if size <= 16 {
        if has_real(t) && !is_address(t) {
            fail(b"not possible yet: a small struct with real numbers for a function of C");
        }
        if WHOLE_USED.get() + size / 8 <= wholes() {
            let place = 8 * WHOLE_USED.get();
            WHOLE_USED.set(WHOLE_USED.get() + size / 8);
            return place;
        }
    }
    if align_of(t) > 8 {
        fail(b"not possible yet: an argument at a multiple of 16 for a function of C");
    }
    let place = stacked_from() + STACKED.get();
    STACKED.set(STACKED.get() + size);
    place
}

// Bytes at the lower end of the frame for a call through a pointer
pub fn room_of_c_call(r: usize) -> usize {
    begin_block(R_C.at(r));
    let mut a = R_B.at(r);
    while a != 0 {
        if form_of(ARG_TYPE.at(a)) != EMPTY {
            next_in_block(ARG_TYPE.at(a));
        }
        a = ARG_NEXT.at(a);
    }
    stacked_from() + STACKED.get() + COPIED.get()
}

pub fn write_c_call(r: usize, bottom: usize) {
    let t = R_C.at(r);
    let room = room_of_c_call(r);
    let mut copies = bottom.wrapping_add(room - COPIED.get());
    begin_block(t);
    if is_large_result(t) {
        if R_TO.at(r) == 0 {
            fail(b"compiler: result without place");
        }
        address_into(R_TO.at(r), 0);
        store_at(0, M_8, OWN_FRAME, bottom.wrapping_add(result_address()));
    }
    let mut a = R_B.at(r);
    while a != 0 {
        let own = ARG_TYPE.at(a);
        if form_of(own) != EMPTY {
            let place = bottom.wrapping_add(next_in_block(own));
            if is_address(own) {
                move_to_frame(copies, ARG_OPERAND.at(a), own);
                copy(0, OWN_FRAME);
                add_number(0, copies);
                store_at(0, M_8, OWN_FRAME, place);
                copies = copies.wrapping_add(round_up(size_of(own), 8));
            } else {
                move_to_frame(place, ARG_OPERAND.at(a), own);
            }
        }
        a = ARG_NEXT.at(a);
    }
    value_into(R_A.at(r), M_8, 2);
    copy(0, OWN_FRAME);
    add_number(0, bottom);
    set_number(1, STACKED.get());
    helper(b"call_c", 0);
    if is_real(t) {
        helper(b"real_result", 0);
    }
    clean(form_of(t), 0);
}

// ------ Entries

static ENTRIES: Table<1000000> = Table::new(); // functions
static ENTRY_COUNT: Number = Number::new();
static ENTRY_WRITTEN: Number = Number::new();
static HAS_ENTRY: Bytes<20000000> = Bytes::new();

// The function in the convention of C that f is, or 0
fn function_of_c(f: usize) -> usize {
    let mut own = f;
    if FUN_KIND.at(f) as usize == F_NAMED {
        let d = find_symbol(FUN_OF.at(f));
        if d == 0 {
            return 0;
        }
        own = function(F_BODY, d, 0);
    }
    if FUN_KIND.at(own) as usize != F_BODY || lower_form(D_NODE.at(FUN_OF.at(own))) & 1 == 0 {
        return 0;
    }
    own
}

// The function whose entry is the address of f, 0 if f has none
pub fn entry_for(f: usize) -> usize {
    let own = function_of_c(f);
    if own != 0 && HAS_ENTRY.at(own) == 0 {
        HAS_ENTRY.put(own, 1);
        ENTRIES.put(ENTRY_COUNT.next(), own);
    }
    own
}

// So far below t7 x_enter_c puts the block, behind the registers that it saves
fn block() -> usize {
    if on_arm() { 192 } else { 136 }
}

// And so far above it are the arguments without a register
fn stacked_above() -> usize {
    if on_arm() { 24 } else { 16 }
}

fn from_block(place: usize) -> usize {
    if place < stacked_from() {
        return minus(block()).wrapping_add(place);
    }
    place - stacked_from() + stacked_above()
}

fn write_entry(f: usize) {
    let l = signature_types(f);
    let count = list_count(l) - 1;
    let t = list_at(l, count);
    let large = is_large_result(t);
    let mut size = 0;
    for i in 0..count {
        size += round_up(size_of(list_at(l, i)), 8);
    }
    put_text(b":c");
    put_digits(f);
    if on_arm() {
        put_text(b"\nfc 7b bf a9 fc 03 00 91"); // stp x28, x30, [sp, -16]!. mov x28, sp
    }
    put_text(b"\ncall x_enter_c\nreserve ");
    put_digits(size);
    put_byte(10);
    forget_last();
    begin_block(t);
    let mut distance = minus(block() + size);
    let mut next = large as usize;
    let mut places: [usize; 2] = [0; 2]; // of the arguments for t0 and t1
    let mut forms: [usize; 2] = [0; 2];
    if large {
        places[0] = from_block(result_address());
        forms[0] = M_8;
    }
    for i in 0..count {
        let own = list_at(l, i);
        let form = form_of(own);
        if form != EMPTY {
            let place = from_block(next_in_block(own));
            if in_register(own) && next < 2 {
                places[next] = place;
                forms[next] = form;
                next += 1;
            } else {
                if in_register(own) {
                    load_at(0, form, OWN_FRAME, place);
                    store_at(0, M_8, OWN_FRAME, distance);
                } else if is_address(own) {
                    load_at(1, M_8, OWN_FRAME, place);
                    copy_words(OWN_FRAME, distance, 1, 0, round_up(size_of(own), 8));
                } else {
                    copy_words(OWN_FRAME, distance, OWN_FRAME, place, round_up(size_of(own), 8));
                }
                distance = distance.wrapping_add(round_up(size_of(own), 8));
            }
        }
    }
    for i in 0..next {
        load_at(i, forms[i], OWN_FRAME, places[i]);
    }
    put_text(b"call ");
    put_target(f);
    put_byte(10);
    forget_last();
    if large {
        load_at(0, M_8, OWN_FRAME, from_block(result_address()));
    }
    put_text(b"jump x_leave_c\n");
    forget_last();
}

// Writes those that are wanted, true if there was one
pub fn write_entries() -> bool {
    let first = ENTRY_WRITTEN.get();
    while ENTRY_WRITTEN.get() < ENTRY_COUNT.get() {
        write_entry(ENTRIES.at(ENTRY_WRITTEN.next()));
    }
    ENTRY_WRITTEN.get() > first
}
