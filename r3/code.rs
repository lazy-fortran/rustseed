// The code of functions in small steps, from which assembly is written and which the compiler can run itself.
// Every function here is made for exact types
use crate::*;

// ------ Operands: numbers, addresses and pieces of memory. They never change once they are made

const MAX_OPERANDS: usize = 100000000;
pub static OPERANDS: Number = Number::new();
pub static X_KIND: Bytes<MAX_OPERANDS> = Bytes::new();
pub static X_OF: Table<MAX_OPERANDS> = Table::new();
pub static X_LOW: Wide<MAX_OPERANDS> = Wide::new(); // the distance in bytes, or a number
pub static X_HIGH: Wide<MAX_OPERANDS> = Wide::new(); // of a place 1: inside of a packed struct, perhaps not aligned
pub static X_LENGTH: Table<MAX_OPERANDS> = Table::new(); // the second number of a pointer to this place, an operand or 0
pub static X_PATH: Table<MAX_OPERANDS> = Table::new(); // the Box through which this place is reached, see drops

pub const X_NUMBER: usize = 1; // X_LOW, X_HIGH
pub const X_VARIABLE: usize = 2; // variable + distance
pub const X_MEMORY: usize = 3; // the memory to which a variable points + distance
pub const X_DATA: usize = 4; // the memory of constants and statics, X_LOW is the address
pub const X_ADDRESS: usize = 6; // address of another operand
pub const X_FUNCTION: usize = 7; // address of a function

pub fn new_operand(kind: usize, of: usize, low: usize) -> usize {
    if OPERANDS.get() == 0 {
        OPERANDS.set(1);
    }
    let x = OPERANDS.next();
    limit(x, MAX_OPERANDS);
    X_KIND.put(x, kind as u8);
    X_OF.put(x, of);
    X_LOW.put(x, low);
    X_HIGH.put(x, 0);
    X_LENGTH.put(x, 0);
    X_PATH.put(x, 0);
    x
}

pub fn number(n: usize) -> usize {
    new_operand(X_NUMBER, 0, n)
}

pub fn wide_number(low: usize, high: usize) -> usize {
    let x = new_operand(X_NUMBER, 0, low);
    X_HIGH.put(x, high);
    x
}

pub fn variable(v: usize) -> usize {
    new_operand(X_VARIABLE, v, 0)
}

pub fn operand(x: usize) -> usize {
    X_KIND.at(x) as usize
}

// The piece of a place that begins n bytes behind it
pub fn behind_by(x: usize, n: usize) -> usize {
    if n == 0 && X_LENGTH.at(x) == 0 {
        return x;
    }
    let y = new_operand(operand(x), X_OF.at(x), X_LOW.at(x) + n);
    X_HIGH.put(y, X_HIGH.at(x));
    X_PATH.put(y, X_PATH.at(x));
    y
}

// The same for a field of type part in something of type t
pub fn field_at(x: usize, n: usize, part: usize, t: usize) -> usize {
    if align_of(part) <= align_of(t) {
        return behind_by(x, n);
    }
    let y = new_operand(operand(x), X_OF.at(x), X_LOW.at(x) + n);
    X_HIGH.put(y, 1);
    X_PATH.put(y, X_PATH.at(x));
    y
}

pub fn with_length(x: usize, length: usize) -> usize {
    let y = new_operand(operand(x), X_OF.at(x), X_LOW.at(x));
    X_HIGH.put(y, X_HIGH.at(x));
    X_LENGTH.put(y, length);
    X_PATH.put(y, X_PATH.at(x));
    y
}

pub fn address(x: usize) -> usize {
    // the address of what a pointer points to is the pointer
    if operand(x) == X_MEMORY && X_LOW.at(x) == 0 {
        return variable(X_OF.at(x));
    }
    new_operand(X_ADDRESS, x, 0)
}

// ------ Variables of a function

pub const MAX_VARIABLES: usize = 100000000;
pub static VARIABLES: Number = Number::new();
pub static VAR_TYPE: Table<MAX_VARIABLES> = Table::new();
pub static VAR_NEXT: Table<MAX_VARIABLES> = Table::new();
pub static VAR_PLACE: Table<MAX_VARIABLES> = Table::new(); // in the memory of a run

pub fn new_variable(t: usize) -> usize {
    if VARIABLES.get() == 0 {
        VARIABLES.set(1);
    }
    let v = VARIABLES.next();
    limit(v, MAX_VARIABLES);
    VAR_TYPE.put(v, t);
    let f = FUN.get();
    VAR_NEXT.put(v, FUN_VARIABLES.at(f));
    FUN_VARIABLES.put(f, v);
    v
}

// ------ Steps

const MAX_STEPS: usize = 200000000;
pub static STEPS: Number = Number::new();
pub static R_KIND: Bytes<MAX_STEPS> = Bytes::new();
pub static R_FORM: Bytes<MAX_STEPS> = Bytes::new(); // how the operands are held
pub static R_TO: Table<MAX_STEPS> = Table::new();
pub static R_A: Table<MAX_STEPS> = Table::new();
pub static R_B: Table<MAX_STEPS> = Table::new();
pub static R_C: Table<MAX_STEPS> = Table::new();
pub static R_NEXT: Table<MAX_STEPS> = Table::new();

pub const R_MOVE: usize = 1; // to, from, type
pub const R_ADD: usize = 2;
pub const R_SUB: usize = 3;
pub const R_MUL: usize = 4;
pub const R_DIV: usize = 5;
pub const R_REM: usize = 6;
pub const R_AND: usize = 7;
pub const R_OR: usize = 8;
pub const R_XOR: usize = 9;
pub const R_SHL: usize = 10;
pub const R_SHR: usize = 11;
pub const R_SIGNED: usize = 16; // added to a kind for signed numbers
pub const R_EQUAL: usize = 12; // these four give 0 or 1
pub const R_DIFFERENT: usize = 13;
pub const R_LESS: usize = 14;
pub const R_LESS_EQUAL: usize = 15;
pub const R_LAST_SIGNED: usize = 31;
pub const R_NEGATE: usize = 32;
pub const R_INVERT: usize = 33; // all bits
pub const R_CONVERT: usize = 34; // to, from, type of from, type of to
pub const R_COPY: usize = 35; // address to, address from, number of bytes
pub const R_LABEL: usize = 36; // label
pub const R_JUMP: usize = 37; // label
pub const R_IF: usize = 38; // -, condition, label
pub const R_UNLESS: usize = 39; // -, condition, label
pub const R_CALL: usize = 40; // to, function or address of one, first argument, type of the result. Form 1: through a pointer of C
pub const R_RETURN: usize = 41;
pub const R_NEVER: usize = 42; // here nothing ever comes
pub const R_HELP: usize = 43; // to, number of the helper, first argument, type
pub const R_FILL: usize = 44; // address, byte, number of bytes
pub const R_FRESH: usize = 45; // as R_MOVE, but the memory is really read or written now
pub const R_YIELD: usize = 46; // only until the variables have their places, see generators
// steps that become others when the whole function is known, see drops
pub const R_FULL: usize = 50; // the variable A has a value
pub const R_GONE: usize = 51; // the value of the path A was moved away
pub const R_AGAIN: usize = 52; // the path A has a value again
pub const R_DROP: usize = 53; // the value of the path A ends here, if it is still there

pub fn new_step(kind: usize, form: usize, to: usize, a: usize, b: usize, c: usize) -> usize {
    if STEPS.get() == 0 {
        STEPS.set(1);
    }
    let r = STEPS.next();
    limit(r, MAX_STEPS);
    R_KIND.put(r, kind as u8);
    R_FORM.put(r, form as u8);
    R_TO.put(r, to);
    R_A.put(r, a);
    R_B.put(r, b);
    R_C.put(r, c);
    R_NEXT.put(r, 0);
    r
}

pub fn step(kind: usize, form: usize, to: usize, a: usize, b: usize, c: usize) -> usize {
    let r = new_step(kind, form, to, a, b, c);
    let f = FUN.get();
    if FUN_LAST.at(f) == 0 {
        FUN_FIRST.put(f, r);
    } else {
        R_NEXT.put(FUN_LAST.at(f), r);
    }
    FUN_LAST.put(f, r);
    r
}

// A fresh variable with the result of two operands
pub fn compute_step(kind: usize, t: usize, a: usize, b: usize) -> usize {
    let mut of = t;
    if kind >= R_EQUAL && kind <= R_LESS_EQUAL || kind >= R_EQUAL + R_SIGNED && kind <= R_LAST_SIGNED {
        of = Y_BOOL;
    }
    let v = variable(new_variable(of));
    step(kind, form_of(t), v, a, b, 0);
    v
}

static LABELS: Number = Number::new();

pub fn new_label() -> usize {
    LABELS.next() + 1
}

pub fn put_label(l: usize) {
    step(R_LABEL, 0, 0, l, 0, 0);
}

pub fn jump(l: usize) {
    step(R_JUMP, 0, 0, l, 0, 0);
}

pub fn jump_if(x: usize, l: usize) {
    step(R_IF, M_1, 0, x, l, 0);
}

pub fn jump_unless(x: usize, l: usize) {
    step(R_UNLESS, M_1, 0, x, l, 0);
}

// Copies a value of this type. Nothing happens for an empty one
pub fn move_value(to: usize, from: usize, t: usize) {
    let form = form_of(t);
    if form != EMPTY {
        step(R_MOVE, form, to, from, t, 0);
    }
}

// A copy in a variable of its own
pub fn kept(from: usize, t: usize) -> usize {
    let v = variable(new_variable(t));
    move_value(v, from, t);
    v
}

// ------ Arguments of calls: a list of operands with their types

const MAX_ARGUMENTS: usize = 100000000;
pub static ARGUMENTS: Number = Number::new();
pub static ARG_OPERAND: Table<MAX_ARGUMENTS> = Table::new();
pub static ARG_TYPE: Table<MAX_ARGUMENTS> = Table::new();
pub static ARG_NEXT: Table<MAX_ARGUMENTS> = Table::new();

pub fn new_argument(x: usize, t: usize, next: usize) -> usize {
    if ARGUMENTS.get() == 0 {
        ARGUMENTS.set(1);
    }
    let a = ARGUMENTS.next();
    limit(a, MAX_ARGUMENTS);
    ARG_OPERAND.put(a, x);
    ARG_TYPE.put(a, t);
    ARG_NEXT.put(a, next);
    a
}

pub fn argument_behind(list: usize, x: usize, t: usize) -> usize {
    let one = new_argument(x, t, 0);
    if list == 0 {
        return one;
    }
    let mut a = list;
    while ARG_NEXT.at(a) != 0 {
        a = ARG_NEXT.at(a);
    }
    ARG_NEXT.put(a, one);
    list
}

pub fn call(to: usize, f: usize, arguments: usize, result: usize) {
    step(R_CALL, 0, to, f, arguments, result);
}

pub fn help(to: usize, what: usize, arguments: usize, t: usize) {
    step(R_HELP, form_of(t), to, what, arguments, t);
}

// ------ Functions

pub const MAX_FUNCTIONS: usize = 20000000;
const FUNCTION_HASHES: usize = 4194304;
pub static FUNCTIONS: Number = Number::new();
pub static FUN_KIND: Bytes<MAX_FUNCTIONS> = Bytes::new();
pub static FUN_OF: Table<MAX_FUNCTIONS> = Table::new(); // definition, type, function or node
pub static FUN_LIST: Table<MAX_FUNCTIONS> = Table::new(); // arguments for its parameters
pub static FUN_STATE: Bytes<MAX_FUNCTIONS> = Bytes::new(); // 1: its steps are there, 2: it was written
pub static FUN_FIRST: Table<MAX_FUNCTIONS> = Table::new();
pub static FUN_LAST: Table<MAX_FUNCTIONS> = Table::new();
pub static FUN_VARIABLES: Table<MAX_FUNCTIONS> = Table::new();
pub static FUN_INPUTS: Table<MAX_FUNCTIONS> = Table::new(); // variables with their types
pub static FUN_PLACE: Table<MAX_FUNCTIONS> = Table::new(); // variable with the place in the program from which it was called, or 0
pub static FUN_RESULT: Table<MAX_FUNCTIONS> = Table::new(); // variable of the result
static FUN_NEXT: Table<MAX_FUNCTIONS> = Table::new();
static FUN_HASH: Table<FUNCTION_HASHES> = Table::new();
pub static FUN: Number = Number::new(); // at work

pub const F_BODY: usize = 1; // function
pub const F_CLOSURE: usize = 2; // body of a closure: pointer to what it holds, or that itself, then the arguments
pub const F_EXTERN: usize = 3; // a function that is defined elsewhere
pub const F_DROP: usize = 4; // ends a value of a type: pointer to it
pub const F_CALL: usize = 5; // method of Fn (0), FnMut (1), FnOnce (2) for something that can be called: list Self, inputs
pub const F_CLONE: usize = 6; // clone for a type without an impl
pub const F_BY_POINTER: usize = 7; // another function whose first argument comes as a pointer
pub const F_POINTER: usize = 8; // a closure that holds nothing as function pointer
pub const F_BUILD: usize = 9; // builds a struct or variant
pub const F_CONSTANT: usize = 10; // the value of a constant or static
pub const F_EXPRESSION: usize = 11; // the value of an expression inside a function
pub const F_NAMED: usize = 13; // a function with real numbers: name, types of inputs and result
pub const F_PLACED: usize = 14; // a function that wants the place of its call, without that input
pub const F_THROUGH: usize = 15; // a call through a table of methods, or of a function that only the compiler knows
pub const F_RESUME: usize = 16; // resume of a closure that yields: list Self, what comes in
pub const F_NOTHING: usize = 12; // does nothing: drop of a value without need

pub fn function(kind: usize, of: usize, list: usize) -> usize {
    let h = ((of * 1000003 + list) * 31 + kind) % FUNCTION_HASHES;
    let mut f = FUN_HASH.at(h);
    while f != 0 {
        if FUN_OF.at(f) == of && FUN_LIST.at(f) == list && FUN_KIND.at(f) as usize == kind {
            return f;
        }
        f = FUN_NEXT.at(f);
    }
    if FUNCTIONS.get() == 0 {
        FUNCTIONS.set(1);
    }
    f = FUNCTIONS.next();
    limit(f, MAX_FUNCTIONS);
    FUN_KIND.put(f, kind as u8);
    FUN_OF.put(f, of);
    FUN_LIST.put(f, list);
    FUN_NEXT.put(f, FUN_HASH.at(h));
    FUN_HASH.put(h, f);
    f
}

pub fn function_operand(f: usize) -> usize {
    new_operand(X_FUNCTION, f, 0)
}

// ------ Work inside another work: constants are needed in the middle of a function

const MAX_KEPT: usize = 1000000;
static KEPT: Wide<MAX_KEPT> = Wide::new();
static KEPT_TOP: Number = Number::new();

pub fn keep(n: usize) {
    limit(KEPT_TOP.get(), MAX_KEPT);
    KEPT.put(KEPT_TOP.next(), n);
}

pub fn take_kept() -> usize {
    KEPT_TOP.set(KEPT_TOP.get() - 1);
    KEPT.at(KEPT_TOP.get())
}
