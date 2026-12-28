// The compiler runs functions itself where a program needs their results as constants
use crate::*;

// ------ Operands

static RUN_FRAME: Number = Number::new(); // address of the variables of the function at work

fn address_of_operand(x: usize) -> usize {
    let k = operand(x);
    if k == X_VARIABLE {
        return RUN_FRAME.get() + VAR_PLACE.at(X_OF.at(x)) + X_LOW.at(x);
    }
    if k == X_MEMORY {
        return load(RUN_FRAME.get() + VAR_PLACE.at(X_OF.at(x)), 8).wrapping_add(X_LOW.at(x));
    }
    if k == X_DATA {
        return X_LOW.at(x);
    }
    fail(b"compiler: address of a value")
}

// The number of an operand, its high half is in HIGH
fn read(x: usize, form: usize) -> usize {
    let k = operand(x);
    if k == X_NUMBER {
        MARKED.set(0);
        let width = width_of_form(form);
        if width == 16 {
            HIGH.set(X_HIGH.at(x));
        } else {
            HIGH.set(0);
        }
        return X_LOW.at(x) & greatest(width);
    }
    if k == X_ADDRESS {
        let n = address_of_operand(X_OF.at(x));
        MARKED.set(1);
        HIGH.set(0);
        return n;
    }
    if k == X_FUNCTION {
        MARKED.set(1);
        HIGH.set(0);
        return FUNCTION_BASE + 16 * X_OF.at(x);
    }
    load(address_of_operand(x), width_of_form(form))
}

fn write(at: usize, low: usize, high: usize, form: usize, marked: bool) {
    if form == EMPTY {
        return;
    }
    let width = width_of_form(form);
    if marked && width == 8 {
        store_address(at, low);
    } else if width == 16 {
        store(at, low, 8);
        store(at + 8, high, 8);
    } else {
        store(at, low, width);
    }
}

fn move_to(at: usize, x: usize, t: usize) {
    let form = form_of(t);
    if form == EMPTY {
        return;
    }
    if form == PIECE {
        copy_data(at, address_of_operand(x), size_of(t));
        return;
    }
    let n = read(x, form);
    write(at, n, HIGH.get(), form, MARKED.get() == 1);
}

// ------ Computing with whole numbers of any width

fn cut(form: usize, low: usize) -> usize {
    low & greatest(width_of_form(form))
}

fn is_minus(form: usize, low: usize, high: usize) -> bool {
    let width = width_of_form(form);
    if width == 16 {
        return high >> 63 == 1;
    }
    low >> (8 * width - 1) & 1 == 1
}

// low and HIGH with the opposite sign
fn opposite(low: usize, high: usize) -> usize {
    HIGH.set((!high).wrapping_add((low == 0) as usize));
    0usize.wrapping_sub(low)
}

// Fills the bits above a signed number
pub fn widened(form: usize, low: usize, high: usize) -> usize {
    let width = width_of_form(form);
    HIGH.set(high);
    if width == 16 || !is_minus(form, low, high) {
        return low;
    }
    HIGH.set(!0);
    low | !greatest(width)
}

fn divided(kind: usize, form: usize, a: usize, a_high: usize, b: usize, b_high: usize, signed: bool) -> usize {
    let mut x = a;
    let mut x_high = a_high;
    let mut y = b;
    let mut y_high = b_high;
    let minus = signed && is_minus(form, a, a_high);
    let other = signed && is_minus(form, b, b_high);
    if minus {
        x = widened(form, a, a_high);
        x = opposite(x, HIGH.get());
        x_high = HIGH.get();
    }
    if other {
        y = widened(form, b, b_high);
        y = opposite(y, HIGH.get());
        y_high = HIGH.get();
    }
    if y == 0 && y_high == 0 {
        fail(b"constant: division by zero");
    }
    let mut q = 0;
    if x_high == 0 && y_high == 0 {
        HIGH.set(0);
        q = x / y;
        REST_LOW.set(x % y);
        REST_HIGH.set(0);
    } else {
        q = divide(x, x_high, y, y_high);
    }
    if kind == R_REM {
        HIGH.set(REST_HIGH.get());
        if minus {
            return opposite(REST_LOW.get(), REST_HIGH.get());
        }
        return REST_LOW.get();
    }
    if minus != other {
        return opposite(q, HIGH.get());
    }
    q
}

fn multiplied(a: usize, a_high: usize, b: usize, b_high: usize) -> usize {
    let low = multiply(a, b);
    HIGH.set(HIGH.get().wrapping_add(a.wrapping_mul(b_high)).wrapping_add(a_high.wrapping_mul(b)));
    low
}

fn compute_real(kind: usize, a: usize, b: usize, t: usize) -> usize {
    if kind == R_ADD {
        return add_real(a, b, t);
    }
    if kind == R_SUB {
        return add_real(a, negate_real(b, t), t);
    }
    if kind == R_MUL {
        return multiply_real(a, b, t);
    }
    if kind == R_DIV {
        return divide_real(a, b, t);
    }
    if kind == R_REM {
        return rest_real(a, b, t);
    }
    let c = compare_real(a, b, t);
    if kind == R_EQUAL {
        return (c == 1) as usize;
    }
    if kind == R_DIFFERENT {
        return (c != 1) as usize;
    }
    if kind == R_LESS {
        return (c == 0) as usize;
    }
    if kind == R_LESS_EQUAL {
        return (c < 2) as usize;
    }
    fail(b"constant: this operation with real numbers")
}

pub fn compute_two(kind: usize, form: usize, a: usize, a_high: usize, b: usize, b_high: usize) -> usize {
    let signed = kind & R_SIGNED != 0;
    let k = kind & 15;
    if k == R_ADD {
        let low = a.wrapping_add(b);
        HIGH.set(a_high.wrapping_add(b_high).wrapping_add((low < a) as usize));
        return low;
    }
    if k == R_SUB {
        HIGH.set(a_high.wrapping_sub(b_high).wrapping_sub((a < b) as usize));
        return a.wrapping_sub(b);
    }
    if k == R_MUL {
        return multiplied(a, a_high, b, b_high);
    }
    if k == R_DIV || k == R_REM {
        return divided(k, form, a, a_high, b, b_high, signed);
    }
    if k == R_AND {
        HIGH.set(a_high & b_high);
        return a & b;
    }
    if k == R_OR {
        HIGH.set(a_high | b_high);
        return a | b;
    }
    if k == R_XOR {
        HIGH.set(a_high ^ b_high);
        return a ^ b;
    }
    if k == R_SHL {
        return shift_left(a, a_high, b);
    }
    if k == R_SHR {
        if signed && is_minus(form, a, a_high) {
            // the bits that come in are ones
            let low = widened(form, a, a_high);
            let r = shift_right(!low, !HIGH.get(), b);
            HIGH.set(!HIGH.get());
            return !r;
        }
        return shift_right(a, a_high, b);
    }
    HIGH.set(0);
    let same = a == b && a_high == b_high;
    if k == R_EQUAL {
        return same as usize;
    }
    if k == R_DIFFERENT {
        return !same as usize;
    }
    let mut smaller = less(a, a_high, b, b_high);
    if signed && is_minus(form, a, a_high) != is_minus(form, b, b_high) {
        smaller = !smaller;
    }
    (smaller || k == R_LESS_EQUAL && same) as usize
}

pub fn is_real_form(form: usize) -> bool {
    form == M_F4 || form == M_F8
}

fn real_type(form: usize) -> usize {
    if form == M_F4 {
        return Y_F32;
    }
    Y_F64
}

fn run_two(r: usize) {
    let kind = R_KIND.at(r) as usize;
    let k = kind & 15;
    let form = R_FORM.at(r) as usize;
    let a = read(R_A.at(r), form);
    let a_high = HIGH.get();
    let a_marked = MARKED.get();
    let mut other = form;
    if k == R_SHL || k == R_SHR {
        other = M_1;
    }
    let b = read(R_B.at(r), other);
    let b_high = HIGH.get();
    let mut marked = a_marked != MARKED.get();
    let mut to_form = form;
    if k >= R_EQUAL {
        to_form = M_1;
        marked = false;
    }
    let to = address_of_operand(R_TO.at(r));
    if is_real_form(form) {
        write(to, compute_real(k, a, b, real_type(form)), 0, to_form, false);
        return;
    }
    let low = compute_two(kind, form, a, a_high, b, b_high);
    write(to, cut(to_form, low), HIGH.get(), to_form, marked);
}

// ------ Other steps

fn run_convert(r: usize) {
    let from = R_B.at(r);
    let to = R_C.at(r);
    let form = form_of(from);
    let target = form_of(to);
    let mut low = read(R_A.at(r), form);
    let mut high = HIGH.get();
    let marked = MARKED.get() == 1;
    let place = address_of_operand(R_TO.at(r));
    if is_real(from) {
        if is_real(to) {
            low = other_real(low, from, to);
        } else {
            low = whole_from(low, from, 8 * size_of(to), is_signed(to));
            high = HIGH.get();
        }
    } else {
        if is_signed(from) {
            low = widened(form, low, high);
            high = HIGH.get();
        }
        if is_real(to) {
            let mut sign = 0;
            if is_signed(from) && high >> 63 == 1 {
                sign = 1;
                low = opposite(low, high);
                high = HIGH.get();
            }
            low = real_from(low, high, sign, to);
        }
    }
    write(place, cut(target, low), high, target, marked);
}

fn count_ones(n: usize) -> usize {
    let mut rest = n;
    let mut count = 0;
    while rest != 0 {
        rest = rest & (rest - 1);
        count += 1;
    }
    count
}

fn leading(low: usize, high: usize, bits: usize) -> usize {
    let mut n = 0;
    while n < bits {
        let at = bits - 1 - n;
        let r = shift_right(low, high, at);
        if r & 1 != 0 {
            return n;
        }
        n += 1;
    }
    n
}

fn trailing(low: usize, high: usize, bits: usize) -> usize {
    let mut n = 0;
    while n < bits && shift_right(low, high, n) & 1 == 0 {
        n += 1;
    }
    n
}

// The groups of bits in the opposite order
fn reversed(low: usize, high: usize, bits: usize, group: usize) -> usize {
    let mut result = 0;
    let mut result_high = 0;
    let mut i = 0;
    while i < bits {
        let part = shift_right(low, high, i) & ((1 << group) - 1);
        result = shift_left(result, result_high, group) | part;
        result_high = HIGH.get();
        i += group;
    }
    HIGH.set(result_high);
    result
}

fn does_not_fit(form: usize, a: usize, a_high: usize, b: usize, b_high: usize, signed: bool) -> bool {
    let bits = 8 * width_of_form(form);
    let minus = signed && is_minus(form, a, a_high);
    let other = signed && is_minus(form, b, b_high);
    let mut x = a;
    let mut x_high = a_high;
    let mut y = b;
    let mut y_high = b_high;
    if minus {
        x = widened(form, a, a_high);
        x = opposite(x, HIGH.get());
        x_high = HIGH.get();
    }
    if other {
        y = widened(form, b, b_high);
        y = opposite(y, HIGH.get());
        y_high = HIGH.get();
    }
    if x | x_high == 0 || y | y_high == 0 {
        return false;
    }
    // the greatest size the product may have, divided by one side
    let mut most = !0;
    let mut most_high = 0;
    if bits < 64 {
        most = (1 << bits) - 1;
    }
    if bits == 128 {
        most_high = !0;
    }
    if signed {
        most = shift_right(most, most_high, 1);
        most_high = HIGH.get();
        if minus != other {
            most = most.wrapping_add(1);
            if most == 0 {
                most_high += 1;
            }
        }
    }
    let q = divide(most, most_high, y, y_high);
    less(q, HIGH.get(), x, x_high)
}

fn run_help(r: usize) {
    let what = R_A.at(r);
    let form = R_FORM.at(r) as usize;
    let list = R_B.at(r);
    if what == H_BARRIER {
        return;
    }
    if what == H_IN_COMPILER {
        write(address_of_operand(R_TO.at(r)), 1, 0, M_1, false);
        return;
    }
    if list == 0 || what > H_MANY_SIGNED && what != H_PLUS && what != H_SIGN_OF {
        fail(b"constant: this operation is not possible in a constant");
    }
    let bits = 8 * width_of_form(form);
    let a = read(ARG_OPERAND.at(list), form);
    let high = HIGH.get();
    let mut b = 0;
    let mut b_high = 0;
    if ARG_NEXT.at(list) != 0 {
        b = read(ARG_OPERAND.at(ARG_NEXT.at(list)), form);
        b_high = HIGH.get();
    }
    let mut result = 0;
    HIGH.set(0);
    if what == H_ONES {
        result = count_ones(a) + count_ones(high);
    } else if what == H_LEADING {
        result = leading(a, high, bits);
        HIGH.set(0);
    } else if what == H_TRAILING {
        result = trailing(a, high, bits);
        HIGH.set(0);
    } else if what == H_SWAP_BYTES {
        result = reversed(a, high, bits, 8);
    } else if what == H_REVERSE {
        result = reversed(a, high, bits, 1);
    } else if what == H_PLUS {
        result = a & !(1 << (bits - 1));
    } else if what == H_SIGN_OF {
        result = a & !(1 << (bits - 1)) | b & 1 << (bits - 1);
    }
    let mut to_form = form;
    if what == H_MANY || what == H_MANY_SIGNED {
        result = does_not_fit(form, a, high, b, b_high, what == H_MANY_SIGNED) as usize;
        to_form = M_1;
    }
    let result_high = HIGH.get();
    let to = address_of_operand(R_TO.at(r));
    write(to, result, result_high, to_form, false);
}

fn run_call(r: usize) {
    let f = function_at(read(R_A.at(r), M_8));
    let k = FUN_KIND.at(f) as usize;
    if k == F_EXTERN || k == F_NAMED {
        fail(b"constant: calls a function of C");
    }
    if k == F_BODY && (FUN_OF.at(f) == language(b"panic") || FUN_OF.at(f) == language(b"panic_fmt")) {
        fail(b"constant: panics");
    }
    prepare(f);
    let frame = new_frame(FUN_ROOM.at(f));
    let mut a = R_B.at(r);
    let mut i = FUN_INPUTS.at(f);
    while i != 0 {
        if a == 0 {
            fail(b"constant: too few arguments");
        }
        move_to(frame + VAR_PLACE.at(X_OF.at(ARG_OPERAND.at(i))), ARG_OPERAND.at(a), ARG_TYPE.at(i));
        a = ARG_NEXT.at(a);
        i = ARG_NEXT.at(i);
    }
    let own = RUN_FRAME.get();
    RUN_FRAME.set(frame);
    run(f);
    RUN_FRAME.set(own);
    if form_of(R_C.at(r)) != EMPTY && R_TO.at(r) != 0 && R_C.at(r) != Y_NEVER {
        copy_data(address_of_operand(R_TO.at(r)), frame + VAR_PLACE.at(FUN_RESULT.at(f)), size_of(R_C.at(r)));
    }
    leave_frame(frame);
}

// ------ Functions

static FUN_ROOM: Table<20000000> = Table::new(); // for its variables
static FUN_READY: Bytes<20000000> = Bytes::new();
static LABEL_STEP: Table<200000000> = Table::new();

fn find_labels(f: usize) {
    let mut r = FUN_FIRST.at(f);
    while r != 0 {
        if R_KIND.at(r) as usize == R_LABEL {
            LABEL_STEP.put(R_A.at(r), r);
        }
        r = R_NEXT.at(r);
    }
}

fn prepare(f: usize) {
    build(f);
    if FUN_READY.at(f) != 0 {
        return;
    }
    if FUN_STATE.at(f) == 0 || FUN_LAST.at(f) == 0 {
        fail(b"constant: needs itself");
    }
    FUN_READY.put(f, 1);
    let mut room = 0;
    let mut v = FUN_VARIABLES.at(f);
    while v != 0 {
        let t = VAR_TYPE.at(v);
        if t != Y_NEVER {
            room = round_up(room, align_of(t));
            VAR_PLACE.put(v, room);
            room += size_of(t);
        }
        v = VAR_NEXT.at(v);
    }
    FUN_ROOM.put(f, room);
    find_labels(f);
}

fn run(f: usize) {
    let mut r = FUN_FIRST.at(f);
    while r != 0 {
        let k = R_KIND.at(r) as usize;
        let mut next = R_NEXT.at(r);
        if k == R_MOVE || k == R_FRESH {
            move_to(address_of_operand(R_TO.at(r)), R_A.at(r), R_B.at(r));
        } else if k <= R_LAST_SIGNED {
            run_two(r);
        } else if k == R_JUMP {
            next = LABEL_STEP.at(R_A.at(r));
        } else if k == R_IF {
            if read(R_A.at(r), M_1) != 0 {
                next = LABEL_STEP.at(R_B.at(r));
            }
        } else if k == R_UNLESS {
            if read(R_A.at(r), M_1) == 0 {
                next = LABEL_STEP.at(R_B.at(r));
            }
        } else if k == R_CALL {
            run_call(r);
        } else if k == R_CONVERT {
            run_convert(r);
        } else if k == R_NEGATE {
            let form = R_FORM.at(r) as usize;
            let a = read(R_A.at(r), form);
            write(address_of_operand(R_TO.at(r)), negate_real(a, real_type(form)), 0, form, false);
        } else if k == R_INVERT {
            let form = R_FORM.at(r) as usize;
            let a = read(R_A.at(r), form);
            write(address_of_operand(R_TO.at(r)), cut(form, !a), !HIGH.get(), form, false);
        } else if k == R_COPY {
            let to = read(R_TO.at(r), M_8);
            let from = read(R_A.at(r), M_8);
            copy_data(to, from, read(R_B.at(r), M_8));
        } else if k == R_FILL {
            let to = read(R_A.at(r), M_8);
            let byte = read(R_B.at(r), M_1);
            for i in 0..read(R_C.at(r), M_8) {
                store(to + i, byte, 1);
            }
        } else if k == R_HELP {
            run_help(r);
        } else if k == R_RETURN {
            return;
        } else if k == R_NEVER {
            fail(b"constant: reaches a place that cannot be reached");
        }
        r = next;
    }
    fail(b"compiler: function without end")
}

// ------ Constants

static FUN_VALUE: Wide<20000000> = Wide::new(); // address of the value of a constant
static FUN_COMPUTING: Bytes<20000000> = Bytes::new();

// Address of the value of a constant. Its variables stay for ever, the value may point to them
pub fn constant_place(f: usize) -> usize {
    if FUN_VALUE.at(f) != 0 {
        return FUN_VALUE.at(f);
    }
    if FUN_COMPUTING.at(f) != 0 {
        say_definition(FUN_OF.at(f));
        fail(b": the constant needs itself");
    }
    FUN_COMPUTING.put(f, 1);
    build(f);
    let mut v = FUN_VARIABLES.at(f);
    while v != 0 {
        let t = VAR_TYPE.at(v);
        if t != Y_NEVER {
            VAR_PLACE.put(v, new_data(size_of(t), align_of(t)) - BASE);
        }
        v = VAR_NEXT.at(v);
    }
    find_labels(f);
    let own = RUN_FRAME.get();
    RUN_FRAME.set(BASE);
    run(f);
    RUN_FRAME.set(own);
    FUN_VALUE.put(f, BASE + VAR_PLACE.at(FUN_RESULT.at(f)));
    FUN_VALUE.at(f)
}

// The value of a constant that is a whole number, signed ones are widened
pub fn constant_number(d: usize, list: usize) -> usize {
    let t = exact(put_in(type_of(d), list));
    let form = form_of(t);
    let n = data_number(constant_place(constant_function(d, list)), form);
    if is_signed(t) {
        return widened(form, n, 0);
    }
    n
}

// A constant in a type becomes a number, if everything for it is known
pub fn compute(t: usize) -> usize {
    if has_open(t) || has_parameter(t) || kind_of(t) != Y_CONSTANT || ALL_READ.get() == 0 {
        return t;
    }
    let d = first_of(t);
    let list = second_of(t);
    let mut of = d;
    if definition(D_PARENT.at(d)) == TRAIT {
        if choose(D_PARENT.at(d), list) != BY_IMPL {
            return t;
        }
        take_impl(list);
        of = member_of(CHOSEN_IMPL.get(), D_NAME.at(d), VALUES);
        if of == 0 {
            of = d;
        }
    }
    if B_STATE.at(of) == 1 || D_TREE.at(of) == 0 && D_BODY.at(of) == 0 {
        return t;
    }
    let own = type_of(d);
    let place = constant_place(constant_function(d, exact_list(list)));
    if kind_of(own) == Y_DEFINED {
        // an enum or a small struct: its bytes
        if size_of(own) > 8 || size_of(own) == 0 {
            say_type(own);
            fail(b": constant argument of more than 8 bytes");
        }
        let mut n = 0;
        for i in 0..size_of(own) {
            n |= load(place + i, 1) << (8 * i);
        }
        return value_constant(n, own);
    }
    let n = data_number(place, form_of(own));
    if size_of(own) == 16 && load(place + 8, 8) != high_half(n, own) {
        fail(b": constant argument beyond 64 bits");
    }
    value_constant(n, own)
}

// The upper half of a constant argument with 128 bits: only the lower one is kept
pub fn high_half(n: usize, t: usize) -> usize {
    if is_signed(t) && n >> 63 != 0 {
        return !0;
    }
    0
}
