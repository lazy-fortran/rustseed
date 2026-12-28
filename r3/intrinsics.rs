// The functions that only the compiler knows: "rust-intrinsic"
use crate::*;

// Helpers of the runtime, which a run of the compiler does itself
pub const H_ABORT: usize = 1;
pub const H_ONES: usize = 2; // number of ones
pub const H_LEADING: usize = 3; // zeros in front
pub const H_TRAILING: usize = 4;
pub const H_SWAP_BYTES: usize = 5;
pub const H_REVERSE: usize = 6;
pub const H_MANY: usize = 7; // whether a product does not fit
pub const H_MANY_SIGNED: usize = 8;
pub const H_FENCE: usize = 9;
pub const H_COMPARE_SWAP: usize = 10; // address, old, new: the value before
pub const H_SWAP: usize = 11;
pub const H_FETCH_ADD: usize = 12;
pub const H_FETCH_AND: usize = 13; // these four with a loop
pub const H_FETCH_OR: usize = 14;
pub const H_FETCH_XOR: usize = 15;
pub const H_FETCH_NAND: usize = 16;
pub const H_FETCH_MAX: usize = 17;
pub const H_FETCH_MIN: usize = 18;
pub const H_FETCH_MAX_SIGNED: usize = 19;
pub const H_FETCH_MIN_SIGNED: usize = 20;
pub const H_PLUS: usize = 21; // absolute value of a real number
pub const H_SIGN_OF: usize = 22;
pub const H_BARRIER: usize = 23; // what other threads see keeps its order

pub const H_IN_COMPILER: usize = 24; // whether the program runs there

static ARGS: Number = Number::new();

fn arg(i: usize) -> usize {
    let mut a = ARGS.get();
    for _n in 0..i {
        a = ARG_NEXT.at(a);
    }
    ARG_OPERAND.at(a)
}

fn ends(name: usize, s: &[u8]) -> bool {
    ends_with(name, s)
}

fn pair(to: usize, t: usize, first: usize, second: usize) {
    let of = list_at(second_of(t), 0);
    move_value(behind_by(to, field_place(t, 0, 0)), first, of);
    move_value(behind_by(to, field_place(t, 0, 1)), second, Y_BOOL);
}

fn signed_kind(kind: usize, t: usize) -> usize {
    if is_signed(t) {
        return kind + R_SIGNED;
    }
    kind
}

static OVERFLOW: Number = Number::new();

fn sign_bit(x: usize, t: usize) -> usize {
    let top = 8 * size_of(t) - 1;
    let v = compute_step(R_SHR, t, x, number(top));
    compute_step(R_DIFFERENT, t, v, number(0))
}

// x + y, x - y or x * y. Whether the result does not fit is in OVERFLOW
fn with_overflow(kind: usize, t: usize, a: usize, b: usize) -> usize {
    let x = kept(a, t);
    let y = kept(b, t);
    let r = compute_step(kind, t, x, y);
    if kind == R_MUL {
        let v = variable(new_variable(Y_BOOL));
        let mut what = H_MANY;
        if is_signed(t) {
            what = H_MANY_SIGNED;
        }
        step(R_HELP, form_of(t), v, what, new_argument(x, t, new_argument(y, t, 0)), Y_BOOL);
        OVERFLOW.set(v);
    } else if !is_signed(t) {
        if kind == R_ADD {
            OVERFLOW.set(compute_step(R_LESS, t, r, x));
        } else {
            OVERFLOW.set(compute_step(R_LESS, t, x, y));
        }
    } else {
        let one = compute_step(R_XOR, t, x, r);
        let mut other = 0;
        if kind == R_ADD {
            other = compute_step(R_XOR, t, y, r);
        } else {
            other = compute_step(R_XOR, t, x, y);
        }
        OVERFLOW.set(sign_bit(compute_step(R_AND, t, one, other), t));
    }
    r
}

fn saturating(kind: usize, to: usize, t: usize, a: usize, b: usize) {
    let x = kept(a, t);
    let r = with_overflow(kind, t, x, b);
    let end = new_label();
    let result = kept(r, t);
    jump_unless(OVERFLOW.get(), end);
    let width = size_of(t);
    if is_signed(t) {
        // the greatest number, or the least one if x is negative
        let mut most = number(greatest(width) >> 1);
        let mut least = number(1 << ((8 * width - 1) & 63));
        if width == 16 {
            most = wide_number(!0, !0 >> 1);
            least = wide_number(0, 1 << 63);
        }
        move_value(result, most, t);
        jump_unless(sign_bit(x, t), end);
        move_value(result, least, t);
    } else if kind == R_ADD {
        move_value(result, wide_number(greatest(width), greatest(width)), t);
    } else {
        move_value(result, number(0), t);
    }
    put_label(end);
    move_value(to, result, t);
}

// The number of bits in a number, a u32 in newer versions of core
fn count_bits(to: usize, what: usize, arguments: usize, t: usize, result: usize) {
    if t == result {
        help(to, what, arguments, t);
        return;
    }
    let n = variable(new_variable(t));
    help(n, what, arguments, t);
    step(R_CONVERT, form_of(result), to, n, t, result);
}

fn rotate(to: usize, t: usize, x: usize, distance: usize, other: usize, left: bool) {
    let bits = 8 * size_of(t);
    let mut y = distance;
    if other != t {
        y = variable(new_variable(t));
        step(R_CONVERT, form_of(t), y, distance, other, t);
    }
    let n = compute_step(R_AND, t, y, number(bits - 1));
    let rest = compute_step(R_SUB, t, number(bits), n);
    let m = compute_step(R_AND, t, rest, number(bits - 1));
    let mut a = n;
    let mut b = m;
    if !left {
        a = m;
        b = n;
    }
    let high = compute_step(R_SHL, t, x, a);
    let low = compute_step(R_SHR, t, x, b);
    step(R_OR, form_of(t), to, high, low, 0);
}

fn move_fresh(to: usize, from: usize, t: usize) {
    let form = form_of(t);
    if form != EMPTY {
        step(R_FRESH, form, to, from, t, 0);
    }
}

// Whether the operation has this order: behind its name up to 2021, later a constant among its arguments
fn has_order(name: usize, list: usize, word: &[u8], order: usize) -> bool {
    for i in 1..list_count(list) {
        if kind_of(list_at(list, i)) == Y_VALUE {
            return constant_value(list_at(list, i)) == order;
        }
    }
    ends(name, word)
}

fn atomic(to: usize, name: usize, list: usize, arguments: usize, result: usize) {
    let mut t = 0;
    if list != 0 {
        t = list_at(list, 0);
    }
    if starts_with(name, b"atomic_load") {
        move_fresh(to, pointed_by(arg(0), t), t);
        if !has_order(name, list, b"relaxed", 0) && !ends(name, b"unordered") {
            help(0, H_BARRIER, 0, unit());
        }
        return;
    }
    if starts_with(name, b"atomic_store") {
        let releases = has_order(name, list, b"rel", 1);
        if has_order(name, list, b"relaxed", 0) || releases || ends(name, b"unordered") {
            if releases {
                help(0, H_BARRIER, 0, unit());
            }
            move_fresh(pointed_by(arg(0), t), arg(1), t);
        } else {
            help(variable(new_variable(t)), H_SWAP, arguments, t);
        }
        return;
    }
    if starts_with(name, b"atomic_fence") {
        help(0, H_FENCE, 0, unit());
        return;
    }
    if starts_with(name, b"atomic_singlethreadfence") {
        return;
    }
    if starts_with(name, b"atomic_cxchg") {
        let old = kept(arg(1), t);
        let before = variable(new_variable(t));
        help(before, H_COMPARE_SWAP, arguments, t);
        pair(to, result, before, compute_step(R_EQUAL, t, before, old));
        return;
    }
    let mut what = H_SWAP;
    if starts_with(name, b"atomic_xadd") {
        what = H_FETCH_ADD;
    } else if starts_with(name, b"atomic_xsub") {
        let minus = compute_step(R_SUB, t, number(0), arg(1));
        help(to, H_FETCH_ADD, new_argument(arg(0), Y_USIZE, new_argument(minus, t, 0)), t);
        return;
    } else if starts_with(name, b"atomic_and") {
        what = H_FETCH_AND;
    } else if starts_with(name, b"atomic_or") {
        what = H_FETCH_OR;
    } else if starts_with(name, b"atomic_xor") {
        what = H_FETCH_XOR;
    } else if starts_with(name, b"atomic_nand") {
        what = H_FETCH_NAND;
    } else if starts_with(name, b"atomic_max") {
        what = H_FETCH_MAX_SIGNED;
    } else if starts_with(name, b"atomic_min") {
        what = H_FETCH_MIN_SIGNED;
    } else if starts_with(name, b"atomic_umax") {
        what = H_FETCH_MAX;
    } else if starts_with(name, b"atomic_umin") {
        what = H_FETCH_MIN;
    } else if !starts_with(name, b"atomic_xchg") {
        fail_name(b"unknown atomic operation", name);
    }
    help(to, what, arguments, t);
}

// A core::panic::Location for a place in the program
pub fn location_data(place: usize) -> usize {
    let key = 1 << 40 | place;
    let mut at = kept_data(key);
    if at == 0 {
        let t = defined(language(b"panic_location"), 0);
        at = new_data(size_of(t), align_of(t));
        keep_data(key, at);
        let file = F_NAME.at(file_at(place));
        copy_data(at + field_place(t, 0, 0), X_LOW.at(text_operand(file)), 16);
        put_number(at + field_place(t, 0, 1), line_at(place), 4);
        put_number(at + field_place(t, 0, 2), COLUMN.get(), 4);
    }
    address(new_operand(X_DATA, 0, at))
}

// A function with real numbers that the program defines under this name
fn call_named(to: usize, name: &[u8], t: usize, count: usize) {
    name_text(name);
    if t == Y_F32 {
        name_text(b"f");
    }
    let of = name_done();
    let m = mark_list();
    for _i in 0..count + 1 {
        push(t);
    }
    let f = function(F_NAMED, of, new_list(m));
    let mut list = new_argument(arg(0), t, 0);
    if count > 1 {
        list = argument_behind(list, arg(1), t);
    }
    if count > 2 {
        list = argument_behind(list, arg(2), t);
    }
    call(to, function_operand(f), list, t);
}

fn real_function(to: usize, name: usize, t: usize) -> bool {
    let one: [&[u8]; 14] = [b"sqrt", b"sin", b"cos", b"exp", b"exp2", b"log", b"log10", b"log2", b"floor", b"ceil", b"trunc", b"rint", b"nearbyint", b"round"];
    let mut length = NAME_LENGTH.at(name);
    if ends(name, b"f32") || ends(name, b"f64") {
        length -= 3;
    }
    for i in 0..14 {
        if one[i].len() == length && starts_with(name, one[i]) {
            call_named(to, one[i], t, 1);
            return true;
        }
    }
    if starts_with(name, b"round_ties_even") {
        call_named(to, b"rint", t, 1);
        return true;
    }
    if starts_with(name, b"powi") {
        let v = variable(new_variable(t));
        step(R_CONVERT, form_of(t), v, arg(1), Y_I32, t);
        let base = arg(0);
        ARGS.set(new_argument(base, t, new_argument(v, t, 0)));
        call_named(to, b"pow", t, 2);
        return true;
    }
    if starts_with(name, b"powf") {
        call_named(to, b"pow", t, 2);
        return true;
    }
    if starts_with(name, b"fma") {
        call_named(to, b"fma", t, 3);
        return true;
    }
    if starts_with(name, b"minnum") {
        call_named(to, b"fmin", t, 2);
        return true;
    }
    if starts_with(name, b"maxnum") {
        call_named(to, b"fmax", t, 2);
        return true;
    }
    if starts_with(name, b"fabs") {
        help(to, H_PLUS, ARGS.get(), t);
        return true;
    }
    if starts_with(name, b"copysign") {
        help(to, H_SIGN_OF, ARGS.get(), t);
        return true;
    }
    false
}

// A small number that says how two operands are combined, 0 for other names
fn plain_step(name: usize) -> usize {
    if is_name(name, b"wrapping_add") || is_name(name, b"unchecked_add") || is_name(name, b"fadd_fast") || is_name(name, b"fadd_algebraic") {
        return R_ADD;
    }
    if is_name(name, b"wrapping_sub") || is_name(name, b"unchecked_sub") || is_name(name, b"fsub_fast") || is_name(name, b"fsub_algebraic") {
        return R_SUB;
    }
    if is_name(name, b"wrapping_mul") || is_name(name, b"unchecked_mul") || is_name(name, b"fmul_fast") || is_name(name, b"fmul_algebraic") {
        return R_MUL;
    }
    if is_name(name, b"unchecked_div") || is_name(name, b"exact_div") || is_name(name, b"fdiv_fast") || is_name(name, b"fdiv_algebraic") {
        return R_DIV;
    }
    if is_name(name, b"unchecked_rem") || is_name(name, b"frem_fast") || is_name(name, b"frem_algebraic") {
        return R_REM;
    }
    if is_name(name, b"unchecked_shl") {
        return R_SHL;
    }
    if is_name(name, b"unchecked_shr") {
        return R_SHR;
    }
    0
}

fn moved_pointer(to: usize, t: usize) {
    let distance = compute_step(R_MUL, Y_USIZE, arg(1), number(size_of(t)));
    step(R_ADD, M_8, to, arg(0), distance, 0);
}

fn bytes_of(count: usize, t: usize) -> usize {
    compute_step(R_MUL, Y_USIZE, count, number(size_of(t)))
}

// Those with a body in core that need another one here
pub fn is_own_intrinsic(d: usize) -> bool {
    let name = D_NAME.at(d);
    is_name(name, b"rotate_left") || is_name(name, b"rotate_right") || is_name(name, b"assume")
}

// -1, 0 or 1
fn three_way(to: usize, t: usize, result: usize) {
    let a = kept(arg(0), t);
    let b = kept(arg(1), t);
    let greater = compute_step(signed_kind(R_LESS, t), t, b, a);
    let less = compute_step(signed_kind(R_LESS, t), t, a, b);
    let first = variable(new_variable(Y_I8));
    let second = variable(new_variable(Y_I8));
    move_value(first, greater, Y_I8);
    move_value(second, less, Y_I8);
    move_value(to, compute_step(R_SUB, Y_I8, first, second), result);
}

// Calls the function item of type f with the parts of the tuple at x
fn call_with_parts(to: usize, f: usize, x: usize, t: usize, result: usize) {
    let types = second_of(t);
    let mut list = 0;
    for i in 0..list_count(types) {
        list = argument_behind(list, behind_by(x, field_place(t, 0, i)), list_at(types, i));
    }
    call_definition(to, first_of(f), second_of(f), list, result);
}

fn in_compiler() -> usize {
    let runs = variable(new_variable(Y_BOOL));
    help(runs, H_IN_COMPILER, 0, Y_BOOL);
    runs
}

// One function for constants, another one for the program
fn const_eval_select(to: usize, list: usize, result: usize) {
    let t = list_at(list, 0);
    let x = kept(arg(0), t);
    let other = new_label();
    let end = new_label();
    jump_unless(in_compiler(), other);
    call_with_parts(to, list_at(list, 1), x, t, result);
    jump(end);
    put_label(other);
    call_with_parts(to, list_at(list, 2), x, t, result);
    put_label(end);
}

// memcmp, for constants with a loop
fn compare_bytes(to: usize, a: usize, b: usize, count: usize) {
    let result = variable(new_variable(Y_I32));
    let other = new_label();
    let end = new_label();
    let again = new_label();
    let x = kept(a, Y_USIZE);
    let y = kept(b, Y_USIZE);
    let n = kept(count, Y_USIZE);
    jump_unless(in_compiler(), other);
    let left = variable(new_variable(Y_USIZE));
    move_value(left, x, Y_USIZE);
    let right = variable(new_variable(Y_USIZE));
    move_value(right, y, Y_USIZE);
    let last = compute_step(R_ADD, Y_USIZE, x, n);
    put_label(again);
    move_value(result, number(0), Y_I32);
    jump_unless(compute_step(R_DIFFERENT, Y_USIZE, left, last), end);
    let one = variable(new_variable(Y_I32));
    step(R_CONVERT, M_4, one, new_operand(X_MEMORY, X_OF.at(left), 0), Y_U8, Y_I32);
    let two = variable(new_variable(Y_I32));
    step(R_CONVERT, M_4, two, new_operand(X_MEMORY, X_OF.at(right), 0), Y_U8, Y_I32);
    step(R_SUB, M_4, result, one, two, 0);
    step(R_ADD, M_8, left, left, number(1), 0);
    step(R_ADD, M_8, right, right, number(1), 0);
    jump_unless(compute_step(R_DIFFERENT, Y_I32, result, number(0)), again);
    jump(end);
    put_label(other);
    let m = mark_list();
    push(Y_USIZE);
    push(Y_USIZE);
    push(Y_USIZE);
    push(Y_I32);
    let f = function(F_NAMED, intern(b"memcmp"), new_list(m));
    call(result, function_operand(f), new_argument(x, Y_USIZE, new_argument(y, Y_USIZE, new_argument(n, Y_USIZE, 0))), Y_I32);
    put_label(end);
    move_value(to, result, Y_I32);
}

pub fn lower_intrinsic(to: usize, d: usize, list: usize, arguments: usize, result: usize) {
    let name = plain_name(D_NAME.at(d));
    let mut t = 0;
    if list != 0 {
        t = list_at(list, 0);
    }
    ARGS.set(arguments);
    let kind = plain_step(name);
    if kind != 0 {
        let mut own = kind;
        if kind == R_DIV || kind == R_REM || kind == R_SHR {
            own = signed_kind(kind, t);
        }
        let mut right = arg(1);
        if kind == R_SHL || kind == R_SHR {
            right = masked_distance(right, list_at(list, list_count(list) - 1), 8 * size_of(t));
        }
        step(own, form_of(t), to, arg(0), right, 0);
    } else if starts_with(name, b"atomic_") {
        atomic(to, name, list, arguments, result);
    } else if is_name(name, b"size_of") {
        move_value(to, number(size_of(t)), Y_USIZE);
    } else if is_name(name, b"align_of") || is_name(name, b"min_align_of") || is_name(name, b"pref_align_of") {
        move_value(to, number(align_of(t)), Y_USIZE);
    } else if is_name(name, b"size_of_val") {
        let x = pointed_by(arg(0), t);
        move_value(to, size_value(t, X_LENGTH.at(x)), Y_USIZE);
    } else if is_name(name, b"align_of_val") || is_name(name, b"min_align_of_val") {
        let x = pointed_by(arg(0), t);
        move_value(to, align_value(t, X_LENGTH.at(x)), Y_USIZE);
    } else if is_name(name, b"needs_drop") {
        move_value(to, number(needs_drop(t) as usize), Y_BOOL);
    } else if is_name(name, b"type_id") {
        move_value(to, number(t), Y_U64);
        if size_of(result) == 16 {
            move_value(behind_by(to, 8), number(t), Y_U64);
        }
    } else if is_name(name, b"type_name") {
        move_value(to, text_operand(type_name(t)), result);
    } else if is_name(name, b"variant_count") {
        move_value(to, number(variant_count(first_of(t))), Y_USIZE);
    } else if is_name(name, b"discriminant_value") {
        move_value(to, discriminant(pointed_by(arg(0), t), t), result);
    } else if is_name(name, b"caller_location") {
        move_value(to, call_place(), result);
    } else if is_name(name, b"transmute") || is_name(name, b"transmute_unchecked") {
        let mut x = arg(0);
        if operand(x) != X_VARIABLE && operand(x) != X_MEMORY && operand(x) != X_DATA {
            x = kept(x, t);
        }
        move_value(to, x, result);
    } else if is_name(name, b"forget") || is_name(name, b"assume") || starts_with(name, b"prefetch_") || starts_with(name, b"assert_") || is_name(name, b"pause") || starts_with(name, b"__rust_no_alloc_shim") {
        // nothing happens
    } else if is_name(name, b"likely") || is_name(name, b"unlikely") {
        move_value(to, arg(0), Y_BOOL);
    } else if is_name(name, b"offset") || is_name(name, b"arith_offset") {
        let mut of = t;
        if list_count(list) == 2 {
            of = first_of(t); // offset<*const T, isize>
        }
        moved_pointer(to, of);
    } else if is_name(name, b"copy_nonoverlapping") || is_name(name, b"copy") {
        // the form says that both places do not overlap
        step(R_COPY, is_name(name, b"copy_nonoverlapping") as usize, arg(1), arg(0), bytes_of(arg(2), t), 0);
    } else if is_name(name, b"volatile_copy_nonoverlapping_memory") || is_name(name, b"volatile_copy_memory") {
        step(R_COPY, 0, arg(0), arg(1), bytes_of(arg(2), t), 0);
    } else if is_name(name, b"write_bytes") || is_name(name, b"volatile_set_memory") {
        step(R_FILL, 0, 0, arg(0), arg(1), bytes_of(arg(2), t));
    } else if is_name(name, b"volatile_load") {
        move_fresh(to, pointed_by(arg(0), t), t);
    } else if is_name(name, b"volatile_store") || is_name(name, b"nontemporal_store") {
        move_fresh(pointed_by(arg(0), t), arg(1), t);
    } else if is_name(name, b"unaligned_volatile_load") {
        step(R_COPY, 0, address(to), arg(0), number(size_of(t)), 0);
    } else if is_name(name, b"unaligned_volatile_store") {
        step(R_COPY, 0, arg(0), address(kept(arg(1), t)), number(size_of(t)), 0);
    } else if is_name(name, b"abort") || is_name(name, b"breakpoint") {
        help(0, H_ABORT, 0, unit());
    } else if is_name(name, b"unreachable") {
        step(R_NEVER, 0, 0, 0, 0, 0);
    } else if is_name(name, b"add_with_overflow") {
        let r = with_overflow(R_ADD, t, arg(0), arg(1));
        pair(to, result, r, OVERFLOW.get());
    } else if is_name(name, b"sub_with_overflow") {
        let r = with_overflow(R_SUB, t, arg(0), arg(1));
        pair(to, result, r, OVERFLOW.get());
    } else if is_name(name, b"mul_with_overflow") {
        let r = with_overflow(R_MUL, t, arg(0), arg(1));
        pair(to, result, r, OVERFLOW.get());
    } else if is_name(name, b"saturating_add") {
        saturating(R_ADD, to, t, arg(0), arg(1));
    } else if is_name(name, b"saturating_sub") {
        saturating(R_SUB, to, t, arg(0), arg(1));
    } else if is_name(name, b"rotate_left") || is_name(name, b"rotate_right") {
        rotate(to, t, arg(0), arg(1), ARG_TYPE.at(ARG_NEXT.at(ARGS.get())), is_name(name, b"rotate_left"));
    } else if is_name(name, b"ctpop") {
        count_bits(to, H_ONES, arguments, t, result);
    } else if is_name(name, b"ctlz") || is_name(name, b"ctlz_nonzero") {
        count_bits(to, H_LEADING, arguments, t, result);
    } else if is_name(name, b"cttz") || is_name(name, b"cttz_nonzero") {
        count_bits(to, H_TRAILING, arguments, t, result);
    } else if is_name(name, b"bswap") {
        help(to, H_SWAP_BYTES, arguments, t);
    } else if is_name(name, b"bitreverse") {
        help(to, H_REVERSE, arguments, t);
    } else if is_name(name, b"float_to_int_unchecked") {
        step(R_CONVERT, form_of(result), to, arg(0), t, result);
    } else if is_name(name, b"const_eval_select") {
        const_eval_select(to, list, result);
    } else if is_name(name, b"compare_bytes") {
        compare_bytes(to, arg(0), arg(1), arg(2));
    } else if is_name(name, b"raw_eq") {
        let differ = variable(new_variable(Y_I32));
        compare_bytes(differ, arg(0), arg(1), number(size_of(t)));
        step(R_EQUAL, M_4, to, differ, number(0), 0);
    } else if is_name(name, b"ptr_offset_from_unsigned") {
        let bytes = compute_step(R_SUB, Y_USIZE, arg(0), arg(1));
        step(R_DIV, M_8, to, bytes, number(size_of(t)), 0);
    } else if is_name(name, b"read_via_copy") {
        move_value(to, pointed_by(arg(0), t), t);
    } else if is_name(name, b"write_via_move") {
        move_value(pointed_by(arg(0), t), arg(1), t);
    } else if is_name(name, b"write_box_via_move") {
        let b = kept(arg(0), result);
        move_value(pointed_by(b, t), arg(1), t);
        move_value(to, b, result);
    } else if is_name(name, b"black_box") {
        move_value(to, arg(0), t);
    } else if is_name(name, b"ptr_metadata") {
        if size_of(result) > 0 {
            move_value(to, behind_by(kept(arg(0), pointer(t, 0)), 8), result);
        }
    } else if is_name(name, b"aggregate_raw_ptr") {
        move_value(to, arg(0), Y_USIZE);
        if size_of(result) == 16 {
            move_value(behind_by(to, 8), arg(1), Y_USIZE);
        }
    } else if is_name(name, b"slice_get_unchecked") {
        step(R_ADD, M_8, to, arg(0), bytes_of(arg(1), list_at(list, 2)), 0);
    } else if is_name(name, b"ptr_mask") {
        move_value(to, arg(0), result);
        step(R_AND, M_8, to, arg(0), arg(1), 0);
    } else if is_name(name, b"vtable_size") || is_name(name, b"vtable_align") {
        let table = kept(arg(0), Y_USIZE);
        move_value(to, new_operand(X_MEMORY, X_OF.at(table), 8 + 8 * (is_name(name, b"vtable_align") as usize)), Y_USIZE);
    } else if is_name(name, b"three_way_compare") {
        three_way(to, t, result);
    } else if is_name(name, b"try") || is_name(name, b"catch_unwind") {
        // nothing is ever caught: a panic ends the program
        call(0, arg(0), new_argument(arg(1), Y_USIZE, 0), unit());
        move_value(to, number(0), Y_I32);
    } else if is_name(name, b"ptr_offset_from") {
        let bytes = compute_step(R_SUB, Y_USIZE, arg(0), arg(1));
        step(R_DIV + R_SIGNED, M_8, to, bytes, number(size_of(t)), 0);
    } else if is_name(name, b"ptr_guaranteed_eq") {
        step(R_EQUAL, M_8, to, arg(0), arg(1), 0);
    } else if is_name(name, b"ptr_guaranteed_ne") {
        step(R_DIFFERENT, M_8, to, arg(0), arg(1), 0);
    } else if is_real(result) && real_function(to, name, result) {
        // done
    } else if starts_with(name, b"type_id") || starts_with(name, b"atomic") || attribute(d, b"rustc_intrinsic") != 0 && !starts_with(name, b"simd_") {
        say_definition(d);
        fail(b": this function of the compiler is unknown");
    } else {
        // the vector operations of the processor: nothing here chooses them
        help(0, H_ABORT, 0, unit());
    }
}

// ------ The name of a type as the program sees it

fn append_types(l: usize) {
    for i in 0..list_count(l) {
        if i > 0 {
            name_text(b", ");
        }
        append_type(list_at(l, i));
    }
}

fn append_path(d: usize) {
    let parent = D_PARENT.at(d);
    if parent != 0 {
        append_path(parent);
        if D_NAME.at(d) == 0 {
            return;
        }
        name_text(b"::");
    }
    name_name(D_NAME.at(d));
}

fn append_type(t: usize) {
    let k = kind_of(t);
    let a = first_of(t);
    let b = second_of(t);
    if k == Y_NEVER {
        name_text(b"!");
    } else if k <= LAST_SIMPLE {
        name_name(D_NAME.at(simple_definition(t)));
    } else if k == Y_DEFINED || k == Y_ITEM {
        append_path(a);
        if b != 0 {
            name_text(b"<");
            append_types(b);
            name_text(b">");
        }
    } else if k == Y_REFER {
        name_text(b"&");
        if b != 0 {
            name_text(b"mut ");
        }
        append_type(a);
    } else if k == Y_POINTER {
        if b != 0 {
            name_text(b"*mut ");
        } else {
            name_text(b"*const ");
        }
        append_type(a);
    } else if k == Y_LIMITED {
        name_text(b"pattern_type!(");
        append_type(a);
        name_text(b")");
    } else if k == Y_SLICE || k == Y_ARRAY {
        name_text(b"[");
        append_type(a);
        if k == Y_ARRAY {
            name_text(b"; ");
            append_type(b);
        }
        name_text(b"]");
    } else if k == Y_TUPLE {
        name_text(b"(");
        append_types(b);
        if list_count(b) == 1 {
            name_text(b",");
        }
        name_text(b")");
    } else if k == Y_FUNCTION {
        name_text(b"fn(");
        append_types(list_before(b, list_count(b) - 1));
        name_text(b")");
        let result = list_at(b, list_count(b) - 1);
        if !is_unit(result) {
            name_text(b" -> ");
            append_type(result);
        }
    } else if k == Y_OBJECT {
        name_text(b"dyn ");
        if a != 0 {
            append_path(a);
        }
    } else if k == Y_CLOSURE {
        append_path(body_owner(a));
        name_text(b"::{{closure}}");
    } else if k == Y_VALUE {
        name_number(constant_value(t));
    }
}

fn type_name(t: usize) -> usize {
    append_type(t);
    name_done()
}
