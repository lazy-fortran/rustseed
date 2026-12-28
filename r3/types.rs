// Types. Equal types have the same number
use crate::*;

const MAX_TYPES: usize = 50000000;
const TYPE_HASHES: usize = 16777216;
const MAX_LISTS: usize = 20000000;
const MAX_LIST_PARTS: usize = 100000000;

// Kinds. The simple ones are types with the same number
pub const Y_BOOL: usize = 1; // in the order of the primitive types in resolve
pub const Y_CHAR: usize = 2;
pub const Y_STR: usize = 3;
pub const Y_U8: usize = 4;
pub const Y_U16: usize = 5;
pub const Y_U32: usize = 6;
pub const Y_U64: usize = 7;
pub const Y_U128: usize = 8;
pub const Y_USIZE: usize = 9;
pub const Y_I8: usize = 10;
pub const Y_I16: usize = 11;
pub const Y_I32: usize = 12;
pub const Y_I64: usize = 13;
pub const Y_I128: usize = 14;
pub const Y_ISIZE: usize = 15;
pub const Y_F16: usize = 16; // no calculation with it and with f128
pub const Y_F32: usize = 17;
pub const Y_F64: usize = 18;
pub const Y_F128: usize = 19;
pub const Y_NEVER: usize = 20;
pub const LAST_SIMPLE: usize = 20;
pub const Y_OPEN: usize = 22; // to be found: number of the variable
pub const Y_DEFINED: usize = 23; // struct, enum, union or foreign type: definition, arguments
pub const Y_REFER: usize = 24; // type, mutable
pub const Y_POINTER: usize = 25; // type, mutable
pub const Y_SLICE: usize = 26; // type
pub const Y_ARRAY: usize = 27; // type, count
pub const Y_TUPLE: usize = 28; // -, parts
pub const Y_FUNCTION: usize = 29; // form (1 C, 2 variable arguments), inputs and result
pub const Y_ITEM: usize = 30; // one function: definition, arguments
pub const Y_CLOSURE: usize = 31; // definition, arguments of the function around it
pub const Y_OBJECT: usize = 32; // trait, arguments behind Self and then given associated types, their definitions behind auto traits and 0
pub const Y_PARAMETER: usize = 33; // index, definition
pub const Y_ASSOCIATED: usize = 34; // definition of the associated type, arguments: Self first
pub const Y_OPAQUE: usize = 35; // definition, arguments
pub const Y_VALUE: usize = 36; // a constant: low half, high half, type
pub const Y_CONSTANT: usize = 37; // a constant to be computed: definition, arguments
pub const Y_ERROR: usize = 38;
pub const Y_LIMITED: usize = 39; // type, which of its values, see layout

static TYPE_COUNT: Number = Number::new();
static Y_KIND: Bytes<MAX_TYPES> = Bytes::new();
static Y_A: Table<MAX_TYPES> = Table::new();
static Y_B: Table<MAX_TYPES> = Table::new();
static Y_C: Table<MAX_TYPES> = Table::new();
static Y_NEXT: Table<MAX_TYPES> = Table::new();
static Y_FLAGS: Bytes<MAX_TYPES> = Bytes::new();
static Y_HASH: Table<TYPE_HASHES> = Table::new();

// What a type contains
pub const HAS_OPEN: usize = 1;
pub const HAS_PARAMETER: usize = 2;
pub const HAS_ASSOCIATED: usize = 4; // or opaque types or constants to compute

// Lists of types. Equal lists have the same number, 0 is the empty one
static LISTS: Number = Number::new();
static I_START: Table<MAX_LISTS> = Table::new();
static I_COUNT: Table<MAX_LISTS> = Table::new();
static I_NEXT: Table<MAX_LISTS> = Table::new();
static I_FLAGS: Bytes<MAX_LISTS> = Bytes::new();
static I_HASH: Table<TYPE_HASHES> = Table::new();
static I_PART: Table<MAX_LIST_PARTS> = Table::new();
static PARTS: Number = Number::new();

pub fn kind_of(t: usize) -> usize {
    Y_KIND.at(t) as usize
}

pub fn first_of(t: usize) -> usize {
    Y_A.at(t)
}

pub fn second_of(t: usize) -> usize {
    Y_B.at(t)
}

pub fn third_of(t: usize) -> usize {
    Y_C.at(t)
}

pub fn has_open(t: usize) -> bool {
    Y_FLAGS.at(t) as usize & HAS_OPEN != 0
}

pub fn has_parameter(t: usize) -> bool {
    Y_FLAGS.at(t) as usize & HAS_PARAMETER != 0
}

pub fn has_associated(t: usize) -> bool {
    Y_FLAGS.at(t) as usize & HAS_ASSOCIATED != 0
}

pub fn list_has(l: usize, flag: usize) -> bool {
    I_FLAGS.at(l) as usize & flag != 0
}

pub fn list_count(l: usize) -> usize {
    I_COUNT.at(l)
}

pub fn list_at(l: usize, i: usize) -> usize {
    if i >= I_COUNT.at(l) {
        fail(b"compiler: list of types too short");
    }
    I_PART.at(I_START.at(l) + i)
}

fn flags_of(kind: usize, a: usize, b: usize) -> usize {
    if kind <= LAST_SIMPLE || kind == Y_VALUE || kind == Y_ERROR {
        return 0;
    }
    if kind == Y_OPEN {
        return HAS_OPEN;
    }
    if kind == Y_PARAMETER {
        return HAS_PARAMETER;
    }
    if kind == Y_REFER || kind == Y_POINTER || kind == Y_SLICE || kind == Y_LIMITED {
        return Y_FLAGS.at(a) as usize;
    }
    if kind == Y_ARRAY {
        return Y_FLAGS.at(a) as usize | Y_FLAGS.at(b) as usize;
    }
    let flags = I_FLAGS.at(b) as usize;
    if kind == Y_ASSOCIATED || kind == Y_OPAQUE || kind == Y_CONSTANT {
        return flags | HAS_ASSOCIATED;
    }
    flags
}

pub fn new_type(kind: usize, a: usize, b: usize, c: usize) -> usize {
    let mixed = (kind * 31 + a) * 1000003 + b * 40503 + c * 777767;
    let h = (mixed ^ (mixed >> 23)) % TYPE_HASHES;
    let mut t = Y_HASH.at(h);
    while t != 0 {
        if Y_A.at(t) == a && Y_B.at(t) == b && Y_KIND.at(t) as usize == kind && Y_C.at(t) == c {
            return t;
        }
        t = Y_NEXT.at(t);
    }
    t = TYPE_COUNT.next();
    limit(t, MAX_TYPES);
    Y_KIND.put(t, kind as u8);
    Y_A.put(t, a);
    Y_B.put(t, b);
    Y_C.put(t, c);
    Y_FLAGS.put(t, flags_of(kind, a, b) as u8);
    Y_NEXT.put(t, Y_HASH.at(h));
    Y_HASH.put(h, t);
    t
}

// ------ Lists: their parts are put on a stack first

const MAX_STACK: usize = 10000000;
static STACK: Table<MAX_STACK> = Table::new();
static TOP: Number = Number::new();

pub fn mark_list() -> usize {
    TOP.get()
}

pub fn push(t: usize) {
    limit(TOP.get(), MAX_STACK);
    STACK.put(TOP.next(), t);
}

pub fn change_stack(i: usize, n: usize) {
    STACK.put(i, n);
}

pub fn push_list(l: usize) {
    for i in 0..list_count(l) {
        push(list_at(l, i));
    }
}

// The list of all parts put on the stack since the mark
pub fn new_list(mark: usize) -> usize {
    let count = TOP.get() - mark;
    TOP.set(mark);
    if count == 0 {
        return 0;
    }
    let mut mixed = count;
    for i in 0..count {
        mixed = mixed * 1000003 + STACK.at(mark + i);
    }
    let h = (mixed ^ (mixed >> 25)) % TYPE_HASHES;
    let mut l = I_HASH.at(h);
    while l != 0 {
        if I_COUNT.at(l) == count {
            let start = I_START.at(l);
            let mut i = 0;
            while i < count && I_PART.at(start + i) == STACK.at(mark + i) {
                i += 1;
            }
            if i == count {
                return l;
            }
        }
        l = I_NEXT.at(l);
    }
    l = LISTS.next();
    limit(l, MAX_LISTS);
    let start = PARTS.get();
    limit(start + count, MAX_LIST_PARTS);
    let mut flags = 0;
    for i in 0..count {
        let part = STACK.at(mark + i);
        I_PART.put(start + i, part);
        flags |= Y_FLAGS.at(part) as usize;
    }
    PARTS.set(start + count);
    I_START.put(l, start);
    I_COUNT.put(l, count);
    I_FLAGS.put(l, flags as u8);
    I_NEXT.put(l, I_HASH.at(h));
    I_HASH.put(h, l);
    l
}

pub fn list_of(a: usize) -> usize {
    let m = mark_list();
    push(a);
    new_list(m)
}

pub fn list_of_two(a: usize, b: usize) -> usize {
    let m = mark_list();
    push(a);
    push(b);
    new_list(m)
}

// The part of a list from start to the end
pub fn list_behind(l: usize, start: usize) -> usize {
    let m = mark_list();
    for i in start..list_count(l) {
        push(list_at(l, i));
    }
    new_list(m)
}

pub fn list_before(l: usize, end: usize) -> usize {
    if end >= list_count(l) {
        return l;
    }
    let m = mark_list();
    for i in 0..end {
        push(list_at(l, i));
    }
    new_list(m)
}

pub fn list_with(first: usize, l: usize) -> usize {
    let m = mark_list();
    push(first);
    push_list(l);
    new_list(m)
}

pub fn start_types() {
    TYPE_COUNT.set(1);
    LISTS.set(1);
    for i in 1..LAST_SIMPLE + 1 {
        new_type(i, 0, 0, 0);
    }
}

// ------ Building

pub fn unit() -> usize {
    new_type(Y_TUPLE, 0, 0, 0)
}

pub fn refer(t: usize, mutable: usize) -> usize {
    new_type(Y_REFER, t, mutable, 0)
}

pub fn pointer(t: usize, mutable: usize) -> usize {
    new_type(Y_POINTER, t, mutable, 0)
}

pub fn slice(t: usize) -> usize {
    new_type(Y_SLICE, t, 0, 0)
}

pub fn tuple(l: usize) -> usize {
    new_type(Y_TUPLE, 0, l, 0)
}

pub fn defined(d: usize, arguments: usize) -> usize {
    new_type(Y_DEFINED, d, arguments, 0)
}

pub fn value_constant(value: usize, of: usize) -> usize {
    new_type(Y_VALUE, value & 4294967295, value >> 32, of)
}

pub fn constant_value(t: usize) -> usize {
    Y_A.at(t) | Y_B.at(t) << 32
}

pub fn is_unit(t: usize) -> bool {
    kind_of(t) == Y_TUPLE && second_of(t) == 0
}

pub fn is_integer(t: usize) -> bool {
    t >= Y_U8 && t <= Y_ISIZE
}

pub fn is_signed(t: usize) -> bool {
    t >= Y_I8 && t <= Y_ISIZE
}

pub fn is_real(t: usize) -> bool {
    t >= Y_F16 && t <= Y_F128
}

pub fn is_number(t: usize) -> bool {
    t >= Y_U8 && t <= Y_F128
}

pub fn is_simple(t: usize) -> bool {
    t <= LAST_SIMPLE && t != Y_STR
}

// ------ Arguments put in for the parameters

pub fn put_in_list(l: usize, arguments: usize) -> usize {
    if I_FLAGS.at(l) as usize & HAS_PARAMETER == 0 {
        return l;
    }
    let m = mark_list();
    for i in 0..list_count(l) {
        let part = put_in(list_at(l, i), arguments);
        push(part);
    }
    new_list(m)
}

pub fn put_in(t: usize, arguments: usize) -> usize {
    if !has_parameter(t) {
        return t;
    }
    let k = kind_of(t);
    if k == Y_PARAMETER {
        if first_of(t) >= list_count(arguments) {
            say_type(t);
            say(b" in ");
            say_types(arguments);
            fail(b" compiler: argument for a parameter is missing");
        }
        return list_at(arguments, first_of(t));
    }
    rebuild(t, arguments, PUT_IN)
}

const PUT_IN: usize = 0;
pub const RESOLVE: usize = 1; // the open types that were found
pub const NORMAL: usize = 2; // associated types replaced

fn change(t: usize, arguments: usize, way: usize) -> usize {
    if way == PUT_IN {
        return put_in(t, arguments);
    }
    if way == RESOLVE {
        return resolved(t);
    }
    normal(t)
}

fn change_list(l: usize, arguments: usize, way: usize) -> usize {
    let m = mark_list();
    for i in 0..list_count(l) {
        let part = change(list_at(l, i), arguments, way);
        push(part);
    }
    new_list(m)
}

// The type with all its parts changed
pub fn rebuild(t: usize, arguments: usize, way: usize) -> usize {
    let k = kind_of(t);
    let a = first_of(t);
    let b = second_of(t);
    if k == Y_REFER || k == Y_POINTER || k == Y_SLICE || k == Y_LIMITED {
        return new_type(k, change(a, arguments, way), b, 0);
    }
    if k == Y_ARRAY {
        let of = change(a, arguments, way);
        return new_type(k, of, change(b, arguments, way), 0);
    }
    if k <= LAST_SIMPLE || k == Y_VALUE || k == Y_OPEN || k == Y_PARAMETER || k == Y_ERROR {
        return t;
    }
    new_type(k, a, change_list(b, arguments, way), third_of(t))
}

// ------ Messages

pub fn say_types(l: usize) {
    say(b"<");
    for i in 0..list_count(l) {
        if i > 0 {
            say(b", ");
        }
        say_type(list_at(l, i));
    }
    say(b">");
}

pub fn say_type(t: usize) {
    let k = kind_of(t);
    let a = first_of(t);
    let b = second_of(t);
    if k == Y_NEVER {
        say(b"!");
    } else if k <= LAST_SIMPLE && k > 0 {
        say_name(D_NAME.at(simple_definition(t)));
    } else if k == Y_OPEN {
        say(b"?");
        say_number(a);
    } else if k == Y_DEFINED || k == Y_ITEM || k == Y_ASSOCIATED || k == Y_OPAQUE || k == Y_CONSTANT || k == Y_CLOSURE {
        if k == Y_ITEM {
            say(b"fn ");
        }
        if k == Y_CLOSURE {
            say(b"closure ");
        }
        say_definition(a);
        if b != 0 {
            say_types(b);
        }
    } else if k == Y_REFER {
        say(b"&");
        if b != 0 {
            say(b"mut ");
        }
        say_type(a);
    } else if k == Y_POINTER {
        say(b"*");
        if b != 0 {
            say(b"mut ");
        } else {
            say(b"const ");
        }
        say_type(a);
    } else if k == Y_LIMITED {
        say(b"limited ");
        say_type(a);
    } else if k == Y_SLICE {
        say(b"[");
        say_type(a);
        say(b"]");
    } else if k == Y_ARRAY {
        say(b"[");
        say_type(a);
        say(b"; ");
        say_type(b);
        say(b"]");
    } else if k == Y_TUPLE {
        say(b"tuple");
        say_types(b);
    } else if k == Y_FUNCTION {
        say(b"function");
        say_types(b);
    } else if k == Y_OBJECT {
        say(b"dyn ");
        if a != 0 {
            say_definition(a);
        }
        say_types(b);
    } else if k == Y_PARAMETER {
        say_name(D_NAME.at(b));
    } else if k == Y_VALUE {
        say_number(constant_value(t));
    } else {
        say(b"unknown type");
    }
}

pub fn simple_definition(t: usize) -> usize {
    primitive_at(t - 1)
}

pub fn stack_at(i: usize) -> usize {
    STACK.at(i)
}

pub fn drop_last() {
    TOP.set(TOP.get() - 1);
}
