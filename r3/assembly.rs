// The lines of assembly. t6 is the address of the data, t7 that of the frame, t3 to t5 hold variables, t0 to t2 are free between steps.
// Numbers without sign fill a register with zeros and those of 4 bytes with their highest bit, so that equal numbers look equal.
// Real numbers are held as their bits. A text of 16 bytes and more is only in memory
use crate::*;

pub const DATA: usize = 6;
pub const OWN_FRAME: usize = 7;

pub fn put_text(s: &[u8]) {
    for i in 0..s.len() {
        put_byte(s[i] as usize);
    }
}

pub fn put_digits(n: usize) {
    if n > 15 {
        put_digits(n >> 4);
    }
    if n & 15 < 10 {
        put_byte(48 + (n & 15));
    } else {
        put_byte(87 + (n & 15));
    }
}

fn put_register(r: usize) {
    put_text(b" t");
    put_byte(48 + r);
}

pub fn put_name(name: usize) {
    for i in 0..NAME_LENGTH.at(name) {
        put_byte(NAME_BYTES.at(NAME_START.at(name) + i) as usize);
    }
}

// Whether a number of 32 bits with sign is enough
pub fn fits(n: usize) -> bool {
    n.wrapping_add(2147483648) < 4294967296
}

// The last line, if it moved a value: from register LAST_R to the frame or another register
static LAST_KIND: Number = Number::new();
const IN_FRAME: usize = 1; // in the frame at LAST_AT with LAST_FORM
const IN_REGISTER: usize = 2; // in register LAST_AT
static LAST_R: Number = Number::new();
static LAST_AT: Number = Number::new();
static LAST_FORM: Number = Number::new();

pub fn forget_last() {
    LAST_KIND.set(0);
}

pub fn one(name: &[u8], r: usize) {
    forget_last();
    put_text(name);
    put_register(r);
    put_byte(10);
}

pub fn two(name: &[u8], a: usize, b: usize) {
    forget_last();
    put_text(name);
    put_register(a);
    put_register(b);
    put_byte(10);
}

pub fn copy(a: usize, b: usize) {
    if a == b || LAST_KIND.get() == IN_REGISTER && LAST_R.get() == a && LAST_AT.get() == b {
        return;
    }
    two(b"copy", a, b);
    LAST_KIND.set(IN_REGISTER);
    LAST_R.set(b);
    LAST_AT.set(a);
}

pub fn set_number(r: usize, n: usize) {
    forget_last();
    put_text(b"set");
    put_register(r);
    put_byte(32);
    put_digits(n);
    put_byte(10);
}

pub fn with_number(name: &[u8], r: usize, n: usize) {
    forget_last();
    put_text(name);
    put_register(r);
    put_byte(32);
    put_digits(n & 4294967295);
    put_byte(10);
}

pub fn add_number(r: usize, n: usize) {
    if n != 0 {
        with_number(b"add_number", r, n);
    }
}

fn access(name: &[u8], r: usize, base: usize, distance: usize) {
    forget_last();
    put_text(name);
    put_register(r);
    put_register(base);
    put_byte(32);
    put_digits(distance & 4294967295);
    put_byte(10);
}

// ------ Names

pub fn put_label_name(l: usize) {
    put_byte(b'l' as usize);
    put_digits(l);
}

pub fn label_line(l: usize) {
    forget_last();
    put_byte(b':' as usize);
    put_label_name(l);
    put_byte(10);
}

pub fn jump_line(l: usize) {
    forget_last();
    put_text(b"jump ");
    put_label_name(l);
    put_byte(10);
}

// NAME a b LABEL
pub fn jump_two(name: &[u8], a: usize, b: usize, l: usize) {
    forget_last();
    put_text(name);
    put_register(a);
    put_register(b);
    put_byte(32);
    put_label_name(l);
    put_byte(10);
}

pub fn jump_number(name: &[u8], a: usize, n: usize, l: usize) {
    forget_last();
    put_text(name);
    put_register(a);
    put_byte(32);
    put_digits(n & 4294967295);
    put_byte(32);
    put_label_name(l);
    put_byte(10);
}

// A function of the runtime: the name and the number of bytes on which it works
pub fn helper(name: &[u8], width: usize) {
    forget_last();
    put_text(b"call x_");
    put_text(name);
    if width != 0 {
        put_digits(width);
    }
    put_byte(10);
}

// ------ Memory

pub fn load_at(r: usize, form: usize, base: usize, distance: usize) {
    if base == OWN_FRAME && LAST_KIND.get() == IN_FRAME && LAST_AT.get() == distance && LAST_FORM.get() == form {
        copy(r, LAST_R.get());
        return;
    }
    if form == M_1 {
        access(b"load8", r, base, distance);
    } else if form == M_4 || form == M_F4 {
        access(b"load32", r, base, distance);
    } else if form == M_2 {
        copy(r, base);
        add_number(r, distance);
        helper(b"load_", r);
    } else {
        access(b"load64", r, base, distance);
    }
}

// Changes t2 for numbers of two bytes
pub fn store_at(r: usize, form: usize, base: usize, distance: usize) {
    if form == M_1 {
        access(b"store8", r, base, distance);
    } else if form == M_4 || form == M_F4 {
        access(b"store32", r, base, distance);
    } else if form == M_2 {
        copy(2, base);
        add_number(2, distance);
        helper(b"store_", r);
        return;
    } else {
        access(b"store64", r, base, distance);
    }
    if base == OWN_FRAME {
        LAST_KIND.set(IN_FRAME);
        LAST_R.set(r);
        LAST_AT.set(distance);
        LAST_FORM.set(form);
    }
}

// ------ Operands

static DISTANCE: Number = Number::new();

// The register from which this place is DISTANCE bytes away. It may be r, which is loaded for that
fn base_of(x: usize, r: usize) -> usize {
    let k = operand(x);
    let v = X_OF.at(x);
    DISTANCE.set(X_LOW.at(x));
    if k == X_VARIABLE {
        if is_apart(v) {
            load_at(r, M_8, OWN_FRAME, frame_place(v));
            return r;
        }
        DISTANCE.set(frame_place(v).wrapping_add(X_LOW.at(x)));
        return OWN_FRAME;
    }
    if k == X_MEMORY {
        let mut base = register_of(v);
        if base == 0 {
            let own = X_LOW.at(x);
            load_variable(v, r);
            DISTANCE.set(own);
            base = r;
        }
        if !fits(DISTANCE.get()) {
            // a slice of nothing may be anywhere
            let mut other = 2;
            if r == 2 {
                other = 1;
            }
            copy(r, base);
            one(b"push", other);
            set_number(other, DISTANCE.get());
            two(b"add", r, other);
            one(b"pop", other);
            DISTANCE.set(0);
            return r;
        }
        return base;
    }
    if k != X_DATA {
        fail(b"compiler: place without address");
    }
    DISTANCE.set(data_distance(X_LOW.at(x)));
    if !fits(DISTANCE.get()) {
        set_number(r, DISTANCE.get());
        two(b"add", r, DATA);
        DISTANCE.set(0);
        return r;
    }
    DATA
}

// The first 8 bytes of a variable
fn load_variable(v: usize, r: usize) {
    if is_apart(v) {
        load_at(r, M_8, OWN_FRAME, frame_place(v));
        load_at(r, M_8, r, 0);
    } else {
        load_at(r, M_8, OWN_FRAME, frame_place(v));
    }
}

pub fn address_into(x: usize, r: usize) {
    let k = operand(x);
    if k == X_VARIABLE && form_of(VAR_TYPE.at(X_OF.at(x))) == EMPTY {
        set_number(r, align_of(VAR_TYPE.at(X_OF.at(x))));
        return;
    }
    if k == X_DATA {
        let address = X_LOW.at(x);
        if is_function_address(address) {
            function_into(function_at(address), r);
            return;
        }
        let piece = piece_at(address);
        if AL_SIZE.at(piece) == 0 {
            set_number(r, AL_ALIGN.at(piece));
            return;
        }
    }
    let base = base_of(x, r);
    copy(r, base);
    add_number(r, DISTANCE.get());
}

pub fn function_into(f: usize, r: usize) {
    forget_last();
    put_text(b"address");
    put_register(r);
    put_byte(32);
    let entry = entry_for(f);
    if entry != 0 {
        put_byte(b'c' as usize);
        put_digits(entry);
    } else {
        put_target(f);
    }
    put_byte(10);
}

// The number as a register holds it
fn whole(x: usize, form: usize) -> usize {
    let n = X_LOW.at(x) & greatest(width_of_form(form));
    if (form == M_4 || form == M_F4) && n >> 31 == 1 {
        return n | 18446744069414584320;
    }
    n
}

// Whether the operand is a number that a line can hold. It is in NUMBER
pub static NUMBER: Number = Number::new();

pub fn is_small_number(x: usize, form: usize) -> bool {
    if operand(x) != X_NUMBER || form == M_16 {
        return false;
    }
    NUMBER.set(whole(x, form));
    fits(NUMBER.get())
}

// The register that holds the value of an operand: that of the variable, otherwise r
pub fn register_with(x: usize, form: usize, r: usize) -> usize {
    let k = operand(x);
    if k == X_VARIABLE && register_of(X_OF.at(x)) != 0 {
        return register_of(X_OF.at(x));
    }
    value_into(x, form, r);
    r
}

pub fn value_into(x: usize, form: usize, r: usize) {
    let k = operand(x);
    if k == X_NUMBER {
        set_number(r, whole(x, form));
    } else if k == X_ADDRESS {
        address_into(X_OF.at(x), r);
    } else if k == X_FUNCTION {
        function_into(X_OF.at(x), r);
    } else if k == X_VARIABLE && register_of(X_OF.at(x)) != 0 {
        copy(r, register_of(X_OF.at(x)));
    } else {
        let base = base_of(x, r);
        load_at(r, form, base, DISTANCE.get());
    }
}

// The register in which the result of a step is made: that of the variable or t0
pub fn result_register(x: usize) -> usize {
    if operand(x) == X_VARIABLE && register_of(X_OF.at(x)) != 0 {
        return register_of(X_OF.at(x));
    }
    0
}

// Changes t2
pub fn keep_value(x: usize, form: usize, r: usize) {
    if operand(x) == X_VARIABLE && register_of(X_OF.at(x)) != 0 {
        copy(register_of(X_OF.at(x)), r);
        return;
    }
    let base = base_of(x, 2);
    store_at(r, form, base, DISTANCE.get());
}

// ------ Pieces of memory

// Copies size bytes with t0
pub fn copy_words(to: usize, to_distance: usize, from: usize, from_distance: usize, size: usize) {
    let mut done = 0;
    while done < size {
        let mut form = M_8;
        if size - done < 4 {
            form = M_1;
        } else if size - done < 8 {
            form = M_4;
        }
        load_at(0, form, from, from_distance.wrapping_add(done));
        store_at(0, form, to, to_distance.wrapping_add(done));
        done += width_of_form(form);
    }
}

const MANY: usize = 96; // bytes from which on a function copies them

// The form of a value of this size that is no piece of memory: a number or an address that was passed on
fn form_of_value(size: usize) -> usize {
    let mut form = M_8;
    if size == 1 {
        form = M_1;
    } else if size == 2 {
        form = M_2;
    } else if size == 4 {
        form = M_4;
    } else if size != 8 {
        fail(b"compiler: value of an unexpected size");
    }
    form
}

pub fn move_piece(to: usize, from: usize, size: usize) {
    let k = operand(from);
    if size != 16 && (k == X_NUMBER || k == X_ADDRESS || k == X_FUNCTION) {
        let form = form_of_value(size);
        value_into(from, form, 0);
        keep_value(to, form, 0);
        return;
    }
    if k == X_NUMBER {
        set_number(0, X_LOW.at(from));
        let base = base_of(to, 2);
        let at = DISTANCE.get();
        store_at(0, M_8, base, at);
        if X_HIGH.at(from) != X_LOW.at(from) {
            set_number(0, X_HIGH.at(from));
        }
        store_at(0, M_8, base, at.wrapping_add(8));
        return;
    }
    if size > MANY {
        address_into(from, 0);
        address_into(to, 1);
        set_number(2, size);
        helper(b"copy", 0);
        return;
    }
    let source = base_of(from, 1);
    let at = DISTANCE.get();
    let target = base_of(to, 2);
    copy_words(target, DISTANCE.get(), source, at, size);
}

// Copies an operand of this type into the frame, uses t0 and t1
pub fn move_to_frame(distance: usize, from: usize, t: usize) {
    let k = operand(from);
    let mut form = form_of(t);
    if form == PIECE && size_of(t) != 16 && (k == X_NUMBER || k == X_ADDRESS || k == X_FUNCTION) {
        form = form_of_value(size_of(t));
    }
    if form != PIECE && form != M_16 {
        let r = register_with(from, form, 0);
        store_at(r, M_8, OWN_FRAME, distance);
        return;
    }
    if k == X_NUMBER {
        set_number(0, X_LOW.at(from));
        store_at(0, M_8, OWN_FRAME, distance);
        set_number(0, X_HIGH.at(from));
        store_at(0, M_8, OWN_FRAME, distance.wrapping_add(8));
        return;
    }
    if size_of(t) > MANY {
        address_into(from, 0);
        copy(1, OWN_FRAME);
        add_number(1, distance);
        set_number(2, size_of(t));
        helper(b"copy", 0);
        return;
    }
    let source = base_of(from, 1);
    copy_words(OWN_FRAME, distance, source, DISTANCE.get(), size_of(t));
}

pub fn move_from_frame(to: usize, distance: usize, size: usize) {
    if size > MANY {
        copy(0, OWN_FRAME);
        add_number(0, distance);
        address_into(to, 1);
        set_number(2, size);
        helper(b"copy", 0);
        return;
    }
    let target = base_of(to, 2);
    copy_words(target, DISTANCE.get(), OWN_FRAME, distance, size);
}

// The address of an operand of 16 bytes, a number is put into the frame at this distance for that
pub fn wide_into(x: usize, r: usize, distance: usize) {
    if operand(x) == X_NUMBER {
        set_number(r, X_LOW.at(x));
        store_at(r, M_8, OWN_FRAME, distance);
        set_number(r, X_HIGH.at(x));
        store_at(r, M_8, OWN_FRAME, distance.wrapping_add(8));
        copy(r, OWN_FRAME);
        add_number(r, distance);
        return;
    }
    address_into(x, r);
}
