// Makes functions shorter before they are written: small functions are put into those that call them, then values go directly to where
// they are used. The steps of a function stay as they are, because the compiler itself may still run them. The shorter ones are new.
//
// A variable is defined on every way to its uses, as Rust demands. So the first place in the text where it appears gives it its value,
// and between that and a use nothing changes what was written only before
use crate::*;

static STATE: Bytes<MAX_FUNCTIONS> = Bytes::new();
const IN_WORK: u8 = 1;
const DONE: u8 = 2;
static FIRST_STEP: Table<MAX_FUNCTIONS> = Table::new();
static LENGTH: Table<MAX_FUNCTIONS> = Table::new();
const SMALL: usize = 14; // steps of a function that goes into others
const MORE: usize = 40; // the same if the call knows an argument, since that decides much inside
const MOST: usize = 4000; // steps from which on a function takes no others
const DEEPEST_CALL: usize = 100;
static CALL_DEPTH: Number = Number::new();

// The first step of a function as it is written
pub fn first_step(f: usize) -> usize {
    shorten(f);
    FIRST_STEP.at(f)
}

fn never_returns(r: usize) -> bool {
    if R_C.at(r) == Y_NEVER {
        return true;
    }
    let of = R_A.at(r);
    operand(of) == X_FUNCTION && FUN_KIND.at(X_OF.at(of)) as usize == F_BODY && list_at(signature_of(FUN_OF.at(X_OF.at(of))), 0) == Y_NEVER
}

// The function that a step calls, if it may go into the caller. Those that never come back stay outside: they are rare at run time, and
// through them nearly all functions call each other
fn called_by(r: usize) -> usize {
    if R_KIND.at(r) as usize != R_CALL || operand(R_A.at(r)) != X_FUNCTION || never_returns(r) {
        return 0;
    }
    let f = X_OF.at(R_A.at(r));
    let k = FUN_KIND.at(f) as usize;
    if k == F_EXTERN || k == F_NAMED {
        return 0;
    }
    f
}

fn shorten(f: usize) {
    if STATE.at(f) != 0 {
        return;
    }
    build(f);
    STATE.put(f, IN_WORK);
    let mut r = FUN_FIRST.at(f);
    if CALL_DEPTH.get() < DEEPEST_CALL {
        CALL_DEPTH.next();
        while r != 0 {
            if called_by(r) != 0 {
                shorten(called_by(r));
            }
            r = R_NEXT.at(r);
        }
        CALL_DEPTH.set(CALL_DEPTH.get() - 1);
    }
    let own = FUN.get();
    FUN.set(f);
    NEW_FIRST.set(FUN_FIRST.at(f));
    for _i in 0..3 {
        // again, because more is known about the arguments now
        take_in();
        scan(f);
        pass_values();
        scan(f);
        remove_unused(f);
    }
    FUN.set(own);
    let mut n = 0;
    r = NEW_FIRST.get();
    while r != 0 {
        let k = R_KIND.at(r) as usize;
        if k != R_LABEL && k != R_RETURN && k != R_MOVE {
            n += 2;
        } else {
            n += 1;
        }
        r = R_NEXT.at(r);
    }
    LENGTH.put(f, n / 2);
    FIRST_STEP.put(f, NEW_FIRST.get());
    STATE.put(f, DONE);
}

// ------ The new steps

static NEW_FIRST: Number = Number::new();
static NEW_LAST: Number = Number::new();
static NEW_COUNT: Number = Number::new();

fn append(kind: usize, form: usize, to: usize, a: usize, b: usize, c: usize) {
    let r = new_step(kind, form, to, a, b, c);
    NEW_COUNT.next();
    if NEW_LAST.get() == 0 {
        NEW_FIRST.set(r);
    } else {
        R_NEXT.put(NEW_LAST.get(), r);
    }
    NEW_LAST.set(r);
}

fn append_move(to: usize, from: usize, t: usize) {
    if form_of(t) != EMPTY {
        append(R_MOVE, form_of(t), to, from, t, 0);
    }
}

static STANDS_FOR: Table<MAX_VARIABLES> = Table::new(); // the new variable for one of the function that is put in
static STOOD: Table<1000000> = Table::new();
static CHANGED_COUNT: Number = Number::new();
static LABEL_STANDS_FOR: Table<200000000> = Table::new();

fn take_in() {
    let mut r = NEW_FIRST.get();
    NEW_FIRST.set(0);
    NEW_LAST.set(0);
    NEW_COUNT.set(0);
    while r != 0 {
        let g = called_by(r);
        if g != 0 && STATE.at(g) == DONE && LENGTH.at(g) <= most_length(R_B.at(r)) && NEW_COUNT.get() < MOST && agrees(r, g) {
            put_call_in(r, g);
        } else {
            append(R_KIND.at(r) as usize, R_FORM.at(r) as usize, R_TO.at(r), R_A.at(r), R_B.at(r), R_C.at(r));
        }
        r = R_NEXT.at(r);
    }
}

fn most_length(list: usize) -> usize {
    let mut a = list;
    while a != 0 {
        if form_of(ARG_TYPE.at(a)) != EMPTY && operand(ARG_OPERAND.at(a)) == X_NUMBER {
            return MORE;
        }
        a = ARG_NEXT.at(a);
    }
    SMALL
}

// A foreign declaration may have other arguments than the function
fn agrees(r: usize, g: usize) -> bool {
    let mut a = R_B.at(r);
    let mut i = FUN_INPUTS.at(g);
    while i != 0 && a != 0 {
        if form_of(ARG_TYPE.at(a)) != form_of(ARG_TYPE.at(i)) || size_of(ARG_TYPE.at(a)) != size_of(ARG_TYPE.at(i)) {
            return false;
        }
        a = ARG_NEXT.at(a);
        i = ARG_NEXT.at(i);
    }
    let v = FUN_RESULT.at(g);
    if a != i {
        return false;
    }
    if v == 0 || form_of(R_C.at(r)) == EMPTY || R_TO.at(r) == 0 {
        return true;
    }
    form_of(VAR_TYPE.at(v)) == form_of(R_C.at(r)) && size_of(VAR_TYPE.at(v)) == size_of(R_C.at(r))
}

fn stand_in(v: usize) -> usize {
    if STANDS_FOR.at(v) == 0 {
        STANDS_FOR.put(v, new_variable(VAR_TYPE.at(v)));
        limit(CHANGED_COUNT.get(), 1000000);
        STOOD.put(CHANGED_COUNT.next(), v);
    }
    STANDS_FOR.at(v)
}

fn operand_like(x: usize, of: usize) -> usize {
    let y = new_operand(operand(x), of, X_LOW.at(x));
    X_HIGH.put(y, X_HIGH.at(x));
    y
}

fn put_operand(x: usize) -> usize {
    if x == 0 {
        return 0;
    }
    let k = operand(x);
    if k == X_VARIABLE || k == X_MEMORY {
        return operand_like(x, stand_in(X_OF.at(x)));
    }
    if k == X_ADDRESS {
        return operand_like(x, put_operand(X_OF.at(x)));
    }
    x
}

fn put_list(list: usize) -> usize {
    if list == 0 {
        return 0;
    }
    let rest = put_list(ARG_NEXT.at(list));
    new_argument(put_operand(ARG_OPERAND.at(list)), ARG_TYPE.at(list), rest)
}

fn put_label_in(l: usize) -> usize {
    if LABEL_STANDS_FOR.at(l) == 0 {
        LABEL_STANDS_FOR.put(l, new_label());
        limit(CHANGED_COUNT.get(), 1000000);
        STOOD.put(CHANGED_COUNT.next(), l + 2147483648);
    }
    LABEL_STANDS_FOR.at(l)
}

// Puts g in the place of its call r
fn put_call_in(call: usize, g: usize) {
    CHANGED_COUNT.set(0);
    let mut a = R_B.at(call);
    let mut i = FUN_INPUTS.at(g);
    while i != 0 {
        append_move(put_operand(ARG_OPERAND.at(i)), ARG_OPERAND.at(a), ARG_TYPE.at(i));
        a = ARG_NEXT.at(a);
        i = ARG_NEXT.at(i);
    }
    let end = new_label();
    let mut r = FIRST_STEP.at(g);
    while r != 0 {
        let k = R_KIND.at(r) as usize;
        let form = R_FORM.at(r) as usize;
        if k == R_RETURN {
            append(R_JUMP, 0, 0, end, 0, 0);
        } else if k == R_LABEL || k == R_JUMP {
            append(k, form, 0, put_label_in(R_A.at(r)), 0, 0);
        } else if k == R_IF || k == R_UNLESS {
            append(k, form, 0, put_operand(R_A.at(r)), put_label_in(R_B.at(r)), 0);
        } else if k == R_CALL {
            append(k, form, put_operand(R_TO.at(r)), put_operand(R_A.at(r)), put_list(R_B.at(r)), R_C.at(r));
        } else if k == R_HELP {
            append(k, form, put_operand(R_TO.at(r)), R_A.at(r), put_list(R_B.at(r)), R_C.at(r));
        } else if k == R_FILL {
            append(k, form, 0, put_operand(R_A.at(r)), put_operand(R_B.at(r)), put_operand(R_C.at(r)));
        } else if has_two(k) {
            append(k, form, put_operand(R_TO.at(r)), put_operand(R_A.at(r)), put_operand(R_B.at(r)), 0);
        } else {
            append(k, form, put_operand(R_TO.at(r)), put_operand(R_A.at(r)), R_B.at(r), R_C.at(r));
        }
        r = R_NEXT.at(r);
    }
    append(R_LABEL, 0, 0, end, 0, 0);
    if R_TO.at(call) != 0 && FUN_RESULT.at(g) != 0 {
        append_move(R_TO.at(call), variable(stand_in(FUN_RESULT.at(g))), R_C.at(call));
    }
    for n in 0..CHANGED_COUNT.get() {
        if STOOD.at(n) >= 2147483648 {
            LABEL_STANDS_FOR.put(STOOD.at(n) - 2147483648, 0);
        } else {
            STANDS_FOR.put(STOOD.at(n), 0);
        }
    }
}

// Whether R_B is an operand
fn has_two(k: usize) -> bool {
    k != R_MOVE && k <= R_LAST_SIGNED || k == R_COPY
}

// ------ Where variables appear

static APPEARS: Table<MAX_VARIABLES> = Table::new(); // number of the first and last step with it
static VANISHES: Table<MAX_VARIABLES> = Table::new();
static WRITES: Table<MAX_VARIABLES> = Table::new(); // how often, and the last one
static LAST_WRITE: Table<MAX_VARIABLES> = Table::new();
static READS: Table<MAX_VARIABLES> = Table::new();
static MARKS: Bytes<MAX_VARIABLES> = Bytes::new();
const ADDRESSED: u8 = 1;
const BASE_OF_PLACE: u8 = 2; // it is used as a pointer
const IN_PARTS: u8 = 4; // not only the whole of it is read or written
const IS_INPUT: u8 = 8; // input or result of the function
const STARTS_WHOLE: u8 = 16; // it begins with a value for all of it
static VALUE_OF: Table<MAX_VARIABLES> = Table::new(); // the operand that is used instead, or 0
static OPPOSITE_OF: Table<MAX_VARIABLES> = Table::new(); // the variable is true if this operand is not, or 0
static STEP_NOW: Number = Number::new();
static LABEL_USES: Table<200000000> = Table::new();
static LABEL_PLACE: Table<200000000> = Table::new();
const MAX_POSITIONS: usize = 50000000;
static LOOPS_HERE: Wide<MAX_POSITIONS> = Wide::new(); // how many more loops there are from this step on

fn add_mark(v: usize, what: u8) {
    MARKS.put(v, MARKS.at(v) | what);
}

fn appear(v: usize) {
    if APPEARS.at(v) == 0 {
        APPEARS.put(v, STEP_NOW.get());
    }
    VANISHES.put(v, STEP_NOW.get());
}

fn see_read(x: usize, size: usize) {
    let k = operand(x);
    if k == X_VARIABLE {
        let v = X_OF.at(x);
        appear(v);
        READS.put(v, READS.at(v) + 1);
        if X_LOW.at(x) != 0 || size != size_of(VAR_TYPE.at(v)) {
            add_mark(v, IN_PARTS);
        }
    } else if k == X_MEMORY {
        let v = X_OF.at(x);
        appear(v);
        READS.put(v, READS.at(v) + 1);
        add_mark(v, BASE_OF_PLACE);
    } else if k == X_ADDRESS {
        if operand(X_OF.at(x)) == X_VARIABLE {
            let v = X_OF.at(X_OF.at(x));
            appear(v);
            add_mark(v, ADDRESSED);
        } else {
            see_read(X_OF.at(x), 8);
        }
    }
}

fn see_write(x: usize, size: usize) {
    if operand(x) != X_VARIABLE {
        see_read(x, size);
        return;
    }
    let v = X_OF.at(x);
    let whole = X_LOW.at(x) == 0 && size == size_of(VAR_TYPE.at(v));
    if APPEARS.at(v) == 0 && whole {
        add_mark(v, STARTS_WHOLE);
    }
    if !whole {
        add_mark(v, IN_PARTS);
    }
    appear(v);
    WRITES.put(v, WRITES.at(v) + 1);
    LAST_WRITE.put(v, STEP_NOW.get());
}

fn result_size(r: usize) -> usize {
    let k = R_KIND.at(r) as usize;
    if k == R_MOVE || k == R_FRESH {
        return size_of(R_B.at(r));
    }
    if k == R_CONVERT || k == R_CALL || k == R_HELP {
        return size_of(R_C.at(r));
    }
    if k <= R_LAST_SIGNED && k & 15 >= R_EQUAL {
        return 1;
    }
    width_of_form(R_FORM.at(r) as usize)
}

fn see_step(r: usize) {
    let k = R_KIND.at(r) as usize;
    if k == R_LABEL {
        LABEL_PLACE.put(R_A.at(r), STEP_NOW.get());
        return;
    }
    if k == R_JUMP {
        see_jump(R_A.at(r));
        return;
    }
    if k == R_RETURN || k == R_NEVER {
        return;
    }
    let width = width_of_form(R_FORM.at(r) as usize);
    if k == R_IF || k == R_UNLESS {
        see_jump(R_B.at(r));
        see_read(R_A.at(r), 1);
        return;
    }
    if k == R_COPY || k == R_FILL {
        see_read(R_A.at(r), 8);
        if k == R_COPY {
            see_read(R_TO.at(r), 8);
            see_read(R_B.at(r), 8);
        } else {
            see_read(R_B.at(r), 1);
            see_read(R_C.at(r), 8);
        }
        return;
    }
    if k == R_CALL || k == R_HELP {
        if k == R_CALL {
            see_read(R_A.at(r), 8);
        }
        let mut a = R_B.at(r);
        while a != 0 {
            see_read(ARG_OPERAND.at(a), size_of(ARG_TYPE.at(a)));
            a = ARG_NEXT.at(a);
        }
    } else if k == R_MOVE || k == R_FRESH || k == R_CONVERT {
        see_read(R_A.at(r), size_of(R_B.at(r)));
    } else {
        see_read(R_A.at(r), width);
        if k <= R_LAST_SIGNED {
            see_read(R_B.at(r), width);
        }
    }
    if R_TO.at(r) != 0 {
        see_write(R_TO.at(r), result_size(r));
    }
}

fn see_jump(l: usize) {
    LABEL_USES.put(l, LABEL_USES.at(l) + 1);
    if LABEL_PLACE.at(l) != 0 {
        let start = LABEL_PLACE.at(l);
        LOOPS_HERE.put(start, LOOPS_HERE.at(start) + 1);
        LOOPS_HERE.put(STEP_NOW.get() + 1, LOOPS_HERE.at(STEP_NOW.get() + 1).wrapping_sub(1));
    }
}

fn scan(f: usize) {
    let mut v = FUN_VARIABLES.at(f);
    while v != 0 {
        APPEARS.put(v, 0);
        WRITES.put(v, 0);
        READS.put(v, 0);
        MARKS.put(v, 0);
        LAST_WRITE.put(v, 0);
        VALUE_OF.put(v, 0);
        OPPOSITE_OF.put(v, 0);
        v = VAR_NEXT.at(v);
    }
    let mut r = NEW_FIRST.get();
    let mut n = 3;
    while r != 0 {
        if R_KIND.at(r) as usize == R_LABEL {
            LABEL_PLACE.put(R_A.at(r), 0);
            LABEL_USES.put(R_A.at(r), 0);
        }
        limit(n, MAX_POSITIONS);
        LOOPS_HERE.put(n, 0);
        n += 1;
        r = R_NEXT.at(r);
    }
    STEP_NOW.set(1);
    let mut a = FUN_INPUTS.at(f);
    while a != 0 {
        see_write(ARG_OPERAND.at(a), size_of(ARG_TYPE.at(a)));
        add_mark(X_OF.at(ARG_OPERAND.at(a)), IS_INPUT);
        a = ARG_NEXT.at(a);
    }
    if FUN_RESULT.at(f) != 0 {
        add_mark(FUN_RESULT.at(f), IS_INPUT);
        READS.put(FUN_RESULT.at(f), 1);
    }
    r = NEW_FIRST.get();
    while r != 0 {
        STEP_NOW.next();
        see_step(r);
        r = R_NEXT.at(r);
    }
}

// ------ Values go to their uses

fn marked_as(v: usize, what: u8) -> bool {
    MARKS.at(v) & what != 0
}

// Whether what this operand gives now stays the same as long as the function runs
fn stays(x: usize) -> bool {
    let k = operand(x);
    if k == X_NUMBER || k == X_FUNCTION {
        return true;
    }
    if k == X_VARIABLE || k == X_MEMORY {
        // of X_MEMORY only the address counts here
        return !marked_as(X_OF.at(x), ADDRESSED) && LAST_WRITE.at(X_OF.at(x)) < STEP_NOW.get();
    }
    k == X_ADDRESS && (operand(X_OF.at(x)) != X_MEMORY || stays(X_OF.at(x)))
}

// Notes that the variable of a step to = from is not needed
fn note_value(to: usize, from: usize, t: usize) -> bool {
    if operand(to) != X_VARIABLE || X_LOW.at(to) != 0 {
        return false;
    }
    let v = X_OF.at(to);
    if WRITES.at(v) != 1 || marked_as(v, ADDRESSED) || marked_as(v, IS_INPUT) || !marked_as(v, STARTS_WHOLE) || APPEARS.at(v) != STEP_NOW.get() || size_of(t) != size_of(VAR_TYPE.at(v)) {
        return false;
    }
    let k = operand(from);
    if k == X_MEMORY || k == X_DATA || !stays(from) {
        return false;
    }
    if k == X_VARIABLE {
        let own = VAR_TYPE.at(X_OF.at(from));
        let whole = X_LOW.at(from) == 0 && size_of(own) == size_of(t);
        if !whole && (marked_as(v, BASE_OF_PLACE) || form_of(t) != PIECE && READS.at(v) > 1) {
            return false;
        }
        if whole && marked_as(v, BASE_OF_PLACE) && form_of(own) != M_8 && form_of(own) != PIECE {
            return false;
        }
    } else if marked_as(v, IN_PARTS) || k != X_ADDRESS && marked_as(v, BASE_OF_PLACE) || form_of(t) == PIECE {
        return false;
    }
    VALUE_OF.put(v, from);
    true
}

fn note_opposite(r: usize) {
    let to = R_TO.at(r);
    let a = R_A.at(r);
    if R_FORM.at(r) as usize != M_1 || !number_known(R_B.at(r)) || X_LOW.at(R_B.at(r)) != 1 || operand(to) != X_VARIABLE || operand(a) != X_VARIABLE || X_LOW.at(a) != 0 || VAR_TYPE.at(X_OF.at(a)) != Y_BOOL {
        return;
    }
    let v = X_OF.at(to);
    if WRITES.at(v) != 1 || marked_as(v, ADDRESSED) || !marked_as(v, STARTS_WHOLE) || APPEARS.at(v) != STEP_NOW.get() || !stays(a) {
        return;
    }
    // twice the opposite is the thing itself
    let before = OPPOSITE_OF.at(X_OF.at(a));
    if before != 0 && !marked_as(v, IS_INPUT) {
        VALUE_OF.put(v, before);
    } else {
        OPPOSITE_OF.put(v, a);
    }
}

fn moved(x: usize, distance: usize, loose: usize) -> usize {
    let y = new_operand(operand(x), X_OF.at(x), X_LOW.at(x).wrapping_add(distance));
    X_HIGH.put(y, X_HIGH.at(x) | loose);
    y
}

fn passed(x: usize) -> usize {
    if x == 0 {
        return 0;
    }
    let k = operand(x);
    if k == X_VARIABLE {
        let from = VALUE_OF.at(X_OF.at(x));
        if from == 0 {
            return x;
        }
        if operand(from) != X_VARIABLE {
            return from;
        }
        return moved(from, X_LOW.at(x), X_HIGH.at(x));
    }
    if k == X_MEMORY {
        let from = VALUE_OF.at(X_OF.at(x));
        if from == 0 {
            return x;
        }
        if operand(from) == X_ADDRESS {
            return moved(X_OF.at(from), X_LOW.at(x), X_HIGH.at(x));
        }
        return operand_like(x, X_OF.at(from));
    }
    if k == X_ADDRESS {
        return address(passed(X_OF.at(x)));
    }
    x
}

fn passed_list(list: usize) -> usize {
    if list == 0 {
        return 0;
    }
    let rest = passed_list(ARG_NEXT.at(list));
    new_argument(passed(ARG_OPERAND.at(list)), ARG_TYPE.at(list), rest)
}

fn number_known(x: usize) -> bool {
    operand(x) == X_NUMBER
}

fn type_of_form(form: usize) -> usize {
    let types: [usize; 8] = [0, Y_U8, Y_U16, Y_U32, Y_U64, Y_U128, Y_F32, Y_F64];
    types[form]
}

fn becomes_move(r: usize, from: usize, t: usize) {
    R_KIND.put(r, R_MOVE as u8);
    R_FORM.put(r, form_of(t) as u8);
    R_A.put(r, from);
    R_B.put(r, t);
}

// Computes what is known
fn simplify(r: usize) {
    let kind = R_KIND.at(r) as usize;
    let form = R_FORM.at(r) as usize;
    let a = R_A.at(r);
    if kind == R_CONVERT {
        let from = R_B.at(r);
        let to = R_C.at(r);
        if is_real(from) || is_real(to) || form_of(from) == M_16 || form_of(to) == M_16 {
            return;
        }
        if number_known(a) {
            let mut n = X_LOW.at(a) & greatest(size_of(from));
            if is_signed(from) {
                n = widened(form_of(from), n, 0);
            }
            becomes_move(r, number(n & greatest(size_of(to))), to);
        } else if size_of(from) == size_of(to) {
            becomes_move(r, a, to);
        }
        return;
    }
    if kind == R_MOVE || kind > R_LAST_SIGNED || form > M_8 {
        return;
    }
    let k = kind & 15;
    let b = R_B.at(r);
    if !number_known(b) {
        return;
    }
    let mut n = X_LOW.at(b) & greatest(width_of_form(form));
    if k == R_SHL || k == R_SHR {
        n = n & 255;
    }
    if number_known(a) && !((k == R_DIV || k == R_REM) && n == 0) {
        let result = compute_two(kind, form, X_LOW.at(a) & greatest(width_of_form(form)), 0, n, 0);
        if k >= R_EQUAL {
            becomes_move(r, number(result & 1), Y_BOOL);
        } else {
            becomes_move(r, number(result & greatest(width_of_form(form))), type_of_form(form));
        }
        return;
    }
    if n == 0 && (k == R_ADD || k == R_SUB || k == R_OR || k == R_XOR || k == R_SHL || k == R_SHR) || n == 1 && (k == R_MUL || k == R_DIV) {
        becomes_move(r, a, type_of_form(form));
        return;
    }
    if operand(a) == X_ADDRESS && form == M_8 && n == 0 && (k == R_EQUAL || k == R_DIFFERENT) && operand(X_OF.at(a)) != X_MEMORY {
        becomes_move(r, number((k == R_DIFFERENT) as usize), Y_BOOL);
        return;
    }
    if k != R_ADD && k != R_SUB || form != M_8 {
        return;
    }
    if k == R_SUB {
        n = minus(n);
    }
    if operand(a) == X_ADDRESS {
        becomes_move(r, new_operand(X_ADDRESS, moved(X_OF.at(a), n, 0), 0), Y_U64);
    } else if operand(a) == X_VARIABLE && X_LOW.at(a) == 0 && form_of(VAR_TYPE.at(X_OF.at(a))) == M_8 && fits(n) {
        becomes_move(r, new_operand(X_ADDRESS, new_operand(X_MEMORY, X_OF.at(a), n), 0), Y_U64);
    }
}

fn place_behind(x: usize) -> usize {
    if operand(x) == X_ADDRESS {
        return X_OF.at(x);
    }
    if operand(x) == X_VARIABLE && X_LOW.at(x) == 0 && form_of(VAR_TYPE.at(X_OF.at(x))) == M_8 {
        return new_operand(X_MEMORY, X_OF.at(x), 0);
    }
    0
}

// A copy of a known number of bytes becomes a move
fn copies_known(r: usize) -> bool {
    let count = R_B.at(r);
    if !number_known(count) || X_LOW.at(count) == 0 || X_LOW.at(count) > 1000000 {
        return false;
    }
    let n = X_LOW.at(count);
    let from = place_behind(R_A.at(r));
    let to = place_behind(R_TO.at(r));
    let small = n == 1 || n == 2 || n == 4 || n == 8;
    if from == 0 || to == 0 || !small && R_FORM.at(r) == 0 {
        return false;
    }
    let mut t = new_type(Y_ARRAY, Y_U8, value_constant(n, Y_USIZE), 0);
    if small {
        t = type_of_form(form_of_width(n));
    }
    R_TO.put(r, to);
    becomes_move(r, from, t);
    true
}

fn pass_values() {
    STEP_NOW.set(1);
    let mut last = 0; // the step before
    let mut dead = false; // no way leads here
    let mut r = NEW_FIRST.get();
    while r != 0 {
        STEP_NOW.next();
        let next = R_NEXT.at(r);
        let k = R_KIND.at(r) as usize;
        if k == R_LABEL && LABEL_USES.at(R_A.at(r)) != 0 {
            dead = false;
        }
        let mut stay = !dead && !(k == R_LABEL && LABEL_USES.at(R_A.at(r)) == 0);
        if stay {
            stay = pass_step(r, next);
            let now = R_KIND.at(r) as usize;
            dead = stay && (now == R_JUMP || now == R_RETURN || now == R_NEVER || now == R_HELP && R_A.at(r) == H_ABORT || now == R_CALL && never_returns(r));
        }
        if stay {
            last = r;
        } else if last == 0 {
            NEW_FIRST.set(next);
        } else {
            R_NEXT.put(last, next);
        }
        r = next;
    }
}

// Whether the step is still needed
fn pass_step(r: usize, next: usize) -> bool {
    let k = R_KIND.at(r) as usize;
    if k == R_LABEL || k == R_RETURN || k == R_NEVER {
        return true;
    }
    if k == R_JUMP {
        return next == 0 || R_KIND.at(next) as usize != R_LABEL || R_A.at(next) != R_A.at(r);
    }
    if k == R_HELP && R_A.at(r) == H_IN_COMPILER {
        becomes_move(r, number(0), Y_BOOL);
        return !note_value(R_TO.at(r), R_A.at(r), R_B.at(r));
    }
    if k == R_CALL || k == R_HELP {
        if k == R_CALL {
            R_A.put(r, passed(R_A.at(r)));
        }
        R_B.put(r, passed_list(R_B.at(r)));
        R_TO.put(r, passed(R_TO.at(r)));
        return true;
    }
    R_A.put(r, passed(R_A.at(r)));
    if k == R_IF || k == R_UNLESS {
        let x = R_A.at(r);
        if operand(x) == X_VARIABLE && X_LOW.at(x) == 0 && OPPOSITE_OF.at(X_OF.at(x)) != 0 {
            R_A.put(r, OPPOSITE_OF.at(X_OF.at(x)));
            R_KIND.put(r, (R_IF + R_UNLESS - k) as u8);
            return true;
        }
        if number_known(R_A.at(r)) {
            if (X_LOW.at(R_A.at(r)) & 1 != 0) != (k == R_IF) {
                return false;
            }
            R_KIND.put(r, R_JUMP as u8);
            R_A.put(r, R_B.at(r));
        }
        return true;
    }
    R_TO.put(r, passed(R_TO.at(r)));
    if k == R_FILL {
        R_B.put(r, passed(R_B.at(r)));
        R_C.put(r, passed(R_C.at(r)));
        return true;
    }
    if has_two(k) {
        R_B.put(r, passed(R_B.at(r)));
        if k == R_COPY {
            return !copies_known(r) || !note_value(R_TO.at(r), R_A.at(r), R_B.at(r));
        }
    }
    simplify(r);
    if k == R_XOR && R_KIND.at(r) as usize == k {
        note_opposite(r);
    }
    R_KIND.at(r) as usize != R_MOVE || !note_value(R_TO.at(r), R_A.at(r), R_B.at(r))
}

// ------ Steps whose result nobody reads, and copies from a variable that ends to one that begins

fn is_plain(k: usize) -> bool {
    k <= R_LAST_SIGNED || k == R_CONVERT || k == R_NEGATE || k == R_INVERT
}

// For x = v: v may be x from the beginning on
fn becomes_one(r: usize, loops: usize) -> bool {
    let to = R_TO.at(r);
    let from = R_A.at(r);
    if R_KIND.at(r) as usize != R_MOVE || operand(to) != X_VARIABLE || operand(from) != X_VARIABLE || X_LOW.at(to) != 0 || X_LOW.at(from) != 0 {
        return false;
    }
    let x = X_OF.at(to);
    let v = X_OF.at(from);
    let now = STEP_NOW.get();
    let t = VAR_TYPE.at(x);
    if x == v || size_of(t) != size_of(VAR_TYPE.at(v)) || align_of(t) != align_of(VAR_TYPE.at(v)) || form_of(t) != form_of(VAR_TYPE.at(v)) || size_of(R_B.at(r)) != size_of(t) {
        return false;
    }
    if marked_as(v, ADDRESSED) || marked_as(v, IS_INPUT) || VANISHES.at(v) != now || APPEARS.at(x) != now || VALUE_OF.at(v) != 0 || VALUE_OF.at(x) != 0 {
        return false;
    }
    if loops != 0 && (marked_as(x, ADDRESSED) || WRITES.at(x) != 1) {
        return false; // v may go on with its value
    }
    VALUE_OF.put(v, variable(x));
    VALUE_OF.put(x, variable(x)); // it stays itself
    true
}

fn remove_unused(f: usize) {
    STEP_NOW.set(1);
    let mut last = 0;
    let mut loops: usize = 0;
    let mut r = NEW_FIRST.get();
    while r != 0 {
        STEP_NOW.next();
        loops = loops.wrapping_add(LOOPS_HERE.at(STEP_NOW.get()));
        let next = R_NEXT.at(r);
        let to = R_TO.at(r);
        let mut stay = true;
        if is_plain(R_KIND.at(r) as usize) && operand(to) == X_VARIABLE {
            let v = X_OF.at(to);
            stay = READS.at(v) != 0 || marked_as(v, ADDRESSED);
        }
        if stay && becomes_one(r, loops) {
            stay = false;
        }
        if stay {
            last = r;
        } else if last == 0 {
            NEW_FIRST.set(next);
        } else {
            R_NEXT.put(last, next);
        }
        r = next;
    }
    // both names are one now
    r = NEW_FIRST.get();
    while r != 0 {
        pass_names(r);
        r = R_NEXT.at(r);
    }
}

fn pass_names(r: usize) {
    let k = R_KIND.at(r) as usize;
    if k == R_LABEL || k == R_JUMP || k == R_RETURN || k == R_NEVER {
        return;
    }
    if k != R_HELP {
        R_A.put(r, passed(R_A.at(r)));
    }
    if k == R_CALL || k == R_HELP {
        R_B.put(r, passed_list(R_B.at(r)));
    }
    if has_two(k) || k == R_FILL {
        R_B.put(r, passed(R_B.at(r)));
    }
    if k == R_FILL {
        R_C.put(r, passed(R_C.at(r)));
    }
    if k != R_IF && k != R_UNLESS {
        R_TO.put(r, passed(R_TO.at(r)));
    }
}
