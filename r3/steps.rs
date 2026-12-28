// The assembly for each step and for whole functions.
//
// A call: the first two arguments in t0 and t1 if they fit into a register, the others at the lower end of the frame, each at a multiple
// of 8. For a result of more than 16 bytes the first argument is the address where it goes. Smaller ones come in t0 and t1.
// A function finds them at t7 + 16 upwards, behind the old t7 and the place to which it returns
use crate::*;

static SCRATCH: Number = Number::new(); // distance of 48 bytes in the frame for steps that need more than registers

// ------ Computing. The result of a step in a register is as long as the number is, then clean makes it a number of its form

pub fn clean(form: usize, r: usize) {
    if form == M_4 {
        one(b"extend32", r);
    } else if form == M_1 || form == M_2 {
        mask_to(r, greatest(width_of_form(form)));
    }
}

fn mask_to(r: usize, n: usize) {
    let mut other = 2;
    if r == 2 {
        other = 1;
    }
    set_number(other, n);
    two(b"and", r, other);
}

fn shift_number(name: &[u8], r: usize, n: usize) {
    let mut other = 2;
    if r == 2 {
        other = 1;
    }
    set_number(other, n);
    two(name, r, other);
}

// Fills the register with the sign of a number, or with zeros for a number without sign
fn widen(form: usize, r: usize, signed: bool) {
    if signed && (form == M_1 || form == M_2) {
        let n = 64 - 8 * width_of_form(form);
        shift_number(b"shift_left", r, n);
        two(b"shift_right_signed", r, 2);
    } else if !signed && form == M_4 {
        mask_to(r, 4294967295);
    }
}

fn negate_flag(r: usize) {
    set_number(1, 1);
    two(b"xor", r, 1);
}

pub fn minus(n: usize) -> usize {
    (!n).wrapping_add(1)
}

const HIGHEST: usize = 9223372036854775808;

// A comparison that a jump uses, with its sides in registers a and b
fn jump_compared(k: usize, unsigned: bool, a: usize, b: usize, l: usize, when: bool) {
    if k == R_EQUAL || k == R_DIFFERENT {
        if (k == R_EQUAL) == when {
            jump_two(b"jump_equal", a, b, l);
        } else {
            jump_two(b"jump_not_equal", a, b, l);
        }
    } else if !unsigned {
        if k == R_LESS && when {
            jump_two(b"jump_less", a, b, l);
        } else if k == R_LESS {
            jump_two(b"jump_less_equal", b, a, l);
        } else if when {
            jump_two(b"jump_less_equal", a, b, l);
        } else {
            jump_two(b"jump_less", b, a, l);
        }
    } else if k == R_LESS && !when {
        jump_two(b"jump_outside", a, b, l);
    } else if k == R_LESS_EQUAL && when {
        jump_two(b"jump_outside", b, a, l);
    } else {
        let behind = new_label();
        if k == R_LESS {
            jump_two(b"jump_outside", a, b, behind);
        } else {
            jump_two(b"jump_outside", b, a, behind);
        }
        jump_line(l);
        label_line(behind);
    }
}

fn compared_real(k: usize, form: usize) {
    if k == R_LESS {
        helper(b"real_less", width_of_form(form));
    } else if k == R_LESS_EQUAL {
        helper(b"real_less_equal", width_of_form(form));
    } else {
        helper(b"real_equal", width_of_form(form));
        if k == R_DIFFERENT {
            negate_flag(0);
        }
    }
}

// Registers with both sides of a comparison
static SIDE_A: Number = Number::new();
static SIDE_B: Number = Number::new();

fn load_sides(r: usize, form: usize, signed: bool) {
    let narrow = signed && (form == M_1 || form == M_2);
    if narrow || is_real_form(form) {
        value_into(R_A.at(r), form, 0);
        value_into(R_B.at(r), form, 1);
        if narrow {
            widen(form, 0, true);
            widen(form, 1, true);
        }
        SIDE_A.set(0);
        SIDE_B.set(1);
        return;
    }
    SIDE_A.set(register_with(R_A.at(r), form, 0));
    SIDE_B.set(register_with(R_B.at(r), form, 1));
}

// Whether only the jump behind this comparison uses its result
fn is_for_jump(r: usize) -> bool {
    let next = R_NEXT.at(r);
    let to = R_TO.at(r);
    if next == 0 || operand(to) != X_VARIABLE || R_FORM.at(r) as usize == M_16 {
        return false;
    }
    let k = R_KIND.at(next) as usize;
    (k == R_IF || k == R_UNLESS) && operand(R_A.at(next)) == X_VARIABLE && X_OF.at(R_A.at(next)) == X_OF.at(to) && uses_of(X_OF.at(to)) == 2
}

fn write_compared_jump(r: usize) {
    let kind = R_KIND.at(r) as usize;
    let k = kind & 15;
    let form = R_FORM.at(r) as usize;
    let next = R_NEXT.at(r);
    let when = R_KIND.at(next) as usize == R_IF;
    let l = R_B.at(next);
    let signed = kind & R_SIGNED != 0;
    if is_real_form(form) {
        load_sides(r, form, false);
        compared_real(k, form);
        jump_flag(0, l, when);
        return;
    }
    if (k == R_EQUAL || k == R_DIFFERENT) && is_small_number(R_B.at(r), form) {
        let a = register_with(R_A.at(r), form, 0);
        if (k == R_EQUAL) == when {
            jump_number(b"jump_is", a, NUMBER.get(), l);
        } else {
            jump_number(b"jump_is_not", a, NUMBER.get(), l);
        }
        return;
    }
    if k == R_LESS && !signed && !when && form >= M_4 && is_small_number(R_B.at(r), form) {
        let a = register_with(R_A.at(r), form, 0);
        jump_number(b"jump_outside_number", a, NUMBER.get(), l);
        return;
    }
    load_sides(r, form, signed);
    jump_compared(k, !signed && form >= M_4, SIDE_A.get(), SIDE_B.get(), l, when);
}

fn write_compare(r: usize) {
    let kind = R_KIND.at(r) as usize;
    let k = kind & 15;
    let form = R_FORM.at(r) as usize;
    let signed = kind & R_SIGNED != 0;
    if form == M_16 {
        // a <= b is the opposite of b < a
        let mut first = R_A.at(r);
        let mut second = R_B.at(r);
        if k == R_LESS_EQUAL {
            first = R_B.at(r);
            second = R_A.at(r);
        }
        wide_into(first, 0, SCRATCH.get());
        wide_into(second, 1, SCRATCH.get().wrapping_add(16));
        if k <= R_DIFFERENT {
            helper(b"wide_equal", 0);
        } else if signed {
            helper(b"wide_less_signed", 0);
        } else {
            helper(b"wide_less", 0);
        }
        if k == R_DIFFERENT || k == R_LESS_EQUAL {
            negate_flag(0);
        }
        keep_value(R_TO.at(r), M_1, 0);
        return;
    }
    if is_real_form(form) {
        load_sides(r, form, false);
        compared_real(k, form);
        keep_value(R_TO.at(r), M_1, 0);
        return;
    }
    value_into(R_A.at(r), form, 0);
    let mut b = register_with(R_B.at(r), form, 1);
    if signed && (form == M_1 || form == M_2) {
        copy(1, b);
        b = 1;
        widen(form, 0, true);
        widen(form, 1, true);
    }
    if !signed && form >= M_4 && k >= R_LESS {
        copy(1, b);
        b = 1;
        set_number(2, HIGHEST);
        two(b"xor", 0, 2);
        two(b"xor", 1, 2);
    }
    if k == R_LESS {
        two(b"less", 0, b);
    } else if k == R_LESS_EQUAL {
        two(b"less_equal", 0, b);
    } else {
        two(b"equal", 0, b);
        if k == R_DIFFERENT {
            negate_flag(0);
        }
    }
    keep_value(R_TO.at(r), M_1, 0);
}

fn call_symbol(name: &[u8]) {
    let own = find_symbol(intern(name));
    if own == 0 {
        fail_name(b"the program needs the function", intern(name));
    }
    let f = function(F_BODY, own, 0);
    forget_last();
    put_text(b"call ");
    put_target(f);
    put_byte(10);
}

// Numbers of 16 bytes: the functions get addresses in t0 and t1 and that of the result in t2
fn write_wide(r: usize) {
    let kind = R_KIND.at(r) as usize;
    let k = kind & 15;
    let signed = kind & R_SIGNED != 0;
    if k == R_SHL || k == R_SHR {
        wide_into(R_A.at(r), 0, SCRATCH.get());
        value_into(R_B.at(r), M_1, 1);
    } else {
        wide_into(R_A.at(r), 0, SCRATCH.get());
        wide_into(R_B.at(r), 1, SCRATCH.get().wrapping_add(16));
    }
    if k == R_DIV || k == R_REM {
        // both numbers are arguments of a function of the package compiler_builtins
        put_text(b"reserve 20\ncall x_push_wide\n");
        if k == R_DIV && signed {
            call_symbol(b"__divti3");
        } else if k == R_DIV {
            call_symbol(b"__udivti3");
        } else if signed {
            call_symbol(b"__modti3");
        } else {
            call_symbol(b"__umodti3");
        }
        put_text(b"drop 20\n");
        keep_wide(R_TO.at(r));
        return;
    }
    if k == R_ADD {
        helper(b"wide_add", 0);
    } else if k == R_SUB {
        helper(b"wide_subtract", 0);
    } else if k == R_MUL {
        helper(b"wide_multiply", 0);
    } else if k == R_AND {
        helper(b"wide_and", 0);
    } else if k == R_OR {
        helper(b"wide_or", 0);
    } else if k == R_XOR {
        helper(b"wide_xor", 0);
    } else if k == R_SHL {
        helper(b"wide_shift_left", 0);
    } else if signed {
        helper(b"wide_shift_right_signed", 0);
    } else {
        helper(b"wide_shift_right", 0);
    }
    keep_wide(R_TO.at(r));
}

// t0 and t1 to a place of 16 bytes
fn keep_wide(x: usize) {
    store_at(1, M_8, OWN_FRAME, SCRATCH.get().wrapping_add(40));
    address_into(x, 1);
    store_at(0, M_8, 1, 0);
    load_at(0, M_8, OWN_FRAME, SCRATCH.get().wrapping_add(40));
    store_at(0, M_8, 1, 8);
}

fn write_real(r: usize) {
    let k = R_KIND.at(r) as usize & 15;
    let form = R_FORM.at(r) as usize;
    value_into(R_A.at(r), form, 0);
    value_into(R_B.at(r), form, 1);
    if k == R_REM {
        if form == M_F4 {
            call_symbol(b"fmodf");
        } else {
            call_symbol(b"fmod");
        }
    } else {
        let names: [&[u8]; 6] = [b"", b"", b"real_add", b"real_subtract", b"real_multiply", b"real_divide"];
        helper(names[k], width_of_form(form));
    }
    keep_value(R_TO.at(r), form, 0);
}

// The number n for which the operand is 2 to the n, or 64
fn power_of(x: usize, form: usize) -> usize {
    if operand(x) != X_NUMBER {
        return 64;
    }
    let n = X_LOW.at(x) & greatest(width_of_form(form));
    if n == 0 || n & (n - 1) != 0 {
        return 64;
    }
    let mut i = 0;
    while n >> i != 1 {
        i += 1;
    }
    i
}

fn write_two(r: usize) {
    let kind = R_KIND.at(r) as usize;
    let k = kind & 15;
    let form = R_FORM.at(r) as usize;
    let signed = kind & R_SIGNED != 0;
    if k >= R_EQUAL {
        write_compare(r);
        return;
    }
    if form == M_16 {
        write_wide(r);
        return;
    }
    if is_real_form(form) {
        write_real(r);
        return;
    }
    if k == R_DIV || k == R_REM {
        write_divide(r, form, signed, k == R_REM);
        return;
    }
    let mut to = result_register(R_TO.at(r));
    let b = R_B.at(r);
    // the result may be made in its own register unless the right side needs that
    if reads_register(b, to) {
        to = 0;
    }
    value_into(R_A.at(r), form, to);
    if k == R_SHR {
        widen(form, to, signed);
    }
    if (k == R_ADD || k == R_SUB) && is_small_number(b, form) {
        let mut n = NUMBER.get();
        if k == R_SUB {
            n = minus(n);
        }
        if fits(n) {
            add_number(to, n);
            clean(form, to);
            keep_value(R_TO.at(r), form, to);
            return;
        }
    }
    if k == R_MUL && power_of(b, form) < 64 {
        let n = power_of(b, form);
        if n > 0 {
            shift_number(b"shift_left", to, n);
            clean(form, to);
        }
        keep_value(R_TO.at(r), form, to);
        return;
    }
    let mut count = form;
    if k == R_SHL || k == R_SHR {
        count = M_1; // of a register it only counts the low bits
    }
    let right = register_with(b, count, 1);
    let names: [&[u8]; 12] = [b"", b"", b"add", b"subtract", b"multiply", b"", b"", b"and", b"or", b"xor", b"shift_left", b"shift_right"];
    if k == R_SHR && signed {
        two(b"shift_right_signed", to, right);
    } else {
        two(names[k], to, right);
    }
    if k < R_AND || k == R_SHL || k == R_SHR && form < M_8 {
        clean(form, to);
    }
    keep_value(R_TO.at(r), form, to);
}

fn reads_register(x: usize, r: usize) -> bool {
    let k = operand(x);
    (k == X_VARIABLE || k == X_MEMORY) && register_of(X_OF.at(x)) == r || k == X_ADDRESS && reads_register(X_OF.at(x), r)
}

fn write_divide(r: usize, form: usize, signed: bool, rest: bool) {
    let to = R_TO.at(r);
    let power = power_of(R_B.at(r), form);
    value_into(R_A.at(r), form, 0);
    if !signed && power < 64 {
        if rest {
            mask_to(0, (1 << power) - 1);
        } else if power > 0 {
            widen(form, 0, false);
            shift_number(b"shift_right", 0, power);
            clean(form, 0);
        }
        keep_value(to, form, 0);
        return;
    }
    value_into(R_B.at(r), form, 1);
    widen(form, 0, signed);
    widen(form, 1, signed);
    if form == M_8 && !signed {
        helper(b"divide", 0);
        if rest {
            copy(0, 1);
        }
    } else if rest {
        two(b"remainder", 0, 1);
    } else {
        two(b"divide", 0, 1);
    }
    clean(form, 0);
    keep_value(to, form, 0);
}

// ------ Other forms

fn whole_name(form: usize, signed: bool) -> usize {
    if signed {
        name_text(b"signed");
    } else {
        name_text(b"unsigned");
    }
    name_number(width_of_form(form));
    name_done()
}

fn helper_named(first: &[u8], name: usize) {
    forget_last();
    put_text(b"call x_");
    put_text(first);
    put_name(name);
    put_byte(10);
}

fn write_convert(r: usize) {
    let from = R_B.at(r);
    let to = R_C.at(r);
    let form = form_of(from);
    let target = form_of(to);
    let signed = is_signed(from);
    let a = R_A.at(r);
    if is_real(from) {
        value_into(a, form, 0);
        if is_real(to) {
            if form != target {
                helper(b"real_to_real", width_of_form(target));
            }
        } else {
            if form == M_F4 {
                helper(b"real_to_real", 8);
            }
            if target == M_16 {
                if is_signed(to) {
                    call_symbol(b"__fixdfti");
                } else {
                    call_symbol(b"__fixunsdfti");
                }
                keep_wide(R_TO.at(r));
                return;
            }
            helper_named(b"real_to_", whole_name(target, is_signed(to)));
        }
        keep_value(R_TO.at(r), target, 0);
        return;
    }
    if is_real(to) {
        if form == M_16 {
            put_text(b"reserve 20\n");
            wide_into(a, 0, SCRATCH.get());
            put_text(b"copy t1 t0\ncall x_push_wide\n");
            if target == M_F4 && signed {
                call_symbol(b"__floattisf");
            } else if target == M_F4 {
                call_symbol(b"__floatuntisf");
            } else if signed {
                call_symbol(b"__floattidf");
            } else {
                call_symbol(b"__floatuntidf");
            }
            put_text(b"drop 20\n");
            forget_last();
        } else {
            value_into(a, form, 0);
            widen(form, 0, signed);
            if form == M_8 && !signed {
                helper(b"unsigned_to_real", width_of_form(target));
            } else {
                helper(b"signed_to_real", width_of_form(target));
            }
        }
        keep_value(R_TO.at(r), target, 0);
        return;
    }
    if form == M_16 {
        if target == M_16 {
            move_piece(R_TO.at(r), a, 16);
            return;
        }
        value_into(a, target, 0); // its low part
        keep_value(R_TO.at(r), target, 0);
        return;
    }
    if width_of_form(target) <= width_of_form(form) && operand(a) != X_VARIABLE && operand(a) != X_ADDRESS && operand(a) != X_FUNCTION {
        value_into(a, target, 0);
        keep_value(R_TO.at(r), target, 0);
        return;
    }
    let mut own = result_register(R_TO.at(r));
    if target == M_16 {
        own = 0;
    }
    value_into(a, form, own);
    if width_of_form(target) > width_of_form(form) {
        widen(form, own, signed);
        if target < M_8 && signed {
            clean(target, own);
        }
    } else if width_of_form(target) < width_of_form(form) {
        clean(target, own);
    }
    if target == M_16 {
        set_number(1, 0);
        if signed {
            copy(1, 0);
            shift_number(b"shift_right_signed", 1, 63);
        }
        keep_wide(R_TO.at(r));
        return;
    }
    keep_value(R_TO.at(r), target, own);
}

// ------ Helpers

fn argument(list: usize, i: usize) -> usize {
    let mut a = list;
    for _n in 0..i {
        a = ARG_NEXT.at(a);
    }
    ARG_OPERAND.at(a)
}

fn write_bits(r: usize, what: usize, form: usize) {
    let list = R_B.at(r);
    let to = R_TO.at(r);
    if form == M_16 {
        wide_into(argument(list, 0), 0, SCRATCH.get());
        let names: [&[u8]; 7] = [b"", b"", b"wide_ones", b"wide_leading", b"wide_trailing", b"wide_swap_bytes", b"wide_reverse"];
        helper(names[what], 0);
        keep_wide(to);
        return;
    }
    let bits = 8 * width_of_form(form);
    value_into(argument(list, 0), form, 0);
    widen(form, 0, false);
    if what == H_ONES {
        helper(b"ones", 0);
    } else if what == H_LEADING {
        helper(b"leading", 0);
        add_number(0, bits.wrapping_sub(64));
    } else if what == H_TRAILING {
        if form != M_8 {
            set_number(1, 1 << bits);
            two(b"or", 0, 1);
        }
        helper(b"trailing", 0);
    } else {
        if what == H_SWAP_BYTES {
            helper(b"swap_bytes", 0);
        } else {
            helper(b"reverse", 0);
        }
        if form != M_8 {
            shift_number(b"shift_right", 0, 64 - bits);
            clean(form, 0);
        }
    }
    keep_value(to, form, 0);
}

// Whether a product does not fit
fn write_many(r: usize, form: usize, signed: bool) {
    let list = R_B.at(r);
    if form == M_16 {
        wide_into(argument(list, 0), 0, SCRATCH.get());
        wide_into(argument(list, 1), 1, SCRATCH.get().wrapping_add(16));
        if signed {
            helper(b"wide_many_signed", 0);
        } else {
            helper(b"wide_many", 0);
        }
    } else {
        value_into(argument(list, 0), form, 0);
        value_into(argument(list, 1), form, 1);
        widen(form, 0, signed);
        widen(form, 1, signed);
        if form == M_8 && signed {
            helper(b"many_signed", 0);
        } else if form == M_8 {
            helper(b"many", 0);
        } else {
            two(b"multiply", 0, 1);
            copy(1, 0);
            if signed {
                set_number(2, 64 - 8 * width_of_form(form));
                two(b"shift_left", 1, 2);
                two(b"shift_right_signed", 1, 2);
            } else {
                mask_to(1, greatest(width_of_form(form)));
            }
            two(b"equal", 0, 1);
            negate_flag(0);
        }
    }
    keep_value(R_TO.at(r), M_1, 0);
}

// The value in t1, the old one in t0: the new one in t0
fn write_change(what: usize, form: usize) {
    if what == H_FETCH_ADD {
        two(b"add", 0, 1);
    } else if what == H_FETCH_AND {
        two(b"and", 0, 1);
    } else if what == H_FETCH_OR {
        two(b"or", 0, 1);
    } else if what == H_FETCH_XOR {
        two(b"xor", 0, 1);
    } else if what == H_FETCH_NAND {
        two(b"and", 0, 1);
        set_number(2, greatest(8));
        two(b"xor", 0, 2);
    } else if what == H_SWAP {
        copy(0, 1);
        return;
    } else {
        let end = new_label();
        let signed = what == H_FETCH_MAX_SIGNED || what == H_FETCH_MIN_SIGNED;
        if signed && form < M_4 {
            widen(form, 0, true);
            widen(form, 1, true);
        }
        let largest = what == H_FETCH_MAX || what == H_FETCH_MAX_SIGNED;
        jump_compared(R_LESS, !signed && form >= M_4, 1, 0, end, largest);
        copy(0, 1);
        label_line(end);
        if !signed || form >= M_4 {
            return;
        }
    }
    clean(form, 0);
}

// With several threads: the new value is written only if the old one is still there. In the frame: address, value, old value
fn write_shared(r: usize, what: usize, form: usize) {
    let list = R_B.at(r);
    let place = SCRATCH.get();
    if what == H_COMPARE_SWAP {
        value_into(argument(list, 0), M_8, 2);
        store_at(2, M_8, OWN_FRAME, place);
        value_into(argument(list, 1), form, 0);
        value_into(argument(list, 2), form, 1);
        load_at(2, M_8, OWN_FRAME, place);
        helper(b"compare_swap", width_of_form(form));
        keep_value(R_TO.at(r), form, 0);
        return;
    }
    value_into(argument(list, 0), M_8, 0);
    store_at(0, M_8, OWN_FRAME, place);
    value_into(argument(list, 1), form, 1);
    store_at(1, M_8, OWN_FRAME, place.wrapping_add(8));
    let again = new_label();
    label_line(again);
    load_at(0, M_8, OWN_FRAME, place);
    load_at(0, form, 0, 0);
    store_at(0, M_8, OWN_FRAME, place.wrapping_add(16));
    load_at(1, M_8, OWN_FRAME, place.wrapping_add(8));
    write_change(what, form);
    copy(1, 0);
    load_at(0, M_8, OWN_FRAME, place.wrapping_add(16));
    load_at(2, M_8, OWN_FRAME, place);
    helper(b"compare_swap", width_of_form(form));
    load_at(1, M_8, OWN_FRAME, place.wrapping_add(16));
    jump_two(b"jump_not_equal", 0, 1, again);
    if R_TO.at(r) != 0 {
        keep_value(R_TO.at(r), form, 0);
    }
}

fn write_help(r: usize) {
    let what = R_A.at(r);
    let form = R_FORM.at(r) as usize;
    let list = R_B.at(r);
    if what == H_ABORT {
        put_text(b"jump x_never\n");
        forget_last();
    } else if what <= H_REVERSE {
        write_bits(r, what, form);
    } else if what == H_MANY || what == H_MANY_SIGNED {
        write_many(r, form, what == H_MANY_SIGNED);
    } else if what == H_FENCE {
        helper(b"fence", 0);
    } else if what == H_BARRIER {
        helper(b"barrier", 0);
    } else if what == H_PLUS || what == H_SIGN_OF {
        let sign = 1 << (8 * width_of_form(form) - 1);
        value_into(argument(list, 0), form, 0);
        mask_to(0, sign - 1);
        if what == H_SIGN_OF {
            value_into(argument(list, 1), form, 1);
            mask_to(1, minus(sign));
            two(b"or", 0, 1);
        }
        keep_value(R_TO.at(r), form, 0);
    } else {
        write_shared(r, what, form);
    }
}

// ------ Calls

pub fn is_large_result(t: usize) -> bool {
    form_of(t) == PIECE && size_of(t) > 16
}

pub fn in_register(t: usize) -> bool {
    form_of(t) != PIECE && form_of(t) != M_16
}

// Through a pointer to a function of C
fn is_c_call(r: usize) -> bool {
    R_FORM.at(r) == 1 && operand(R_A.at(r)) != X_FUNCTION
}

// Bytes at the lower end of the frame that a call needs
fn room_of_call(r: usize) -> usize {
    if is_c_call(r) {
        return room_of_c_call(r);
    }
    let mut free = 2;
    if is_large_result(R_C.at(r)) {
        free = 1;
    }
    let mut size = 0;
    let mut a = R_B.at(r);
    while a != 0 {
        let t = ARG_TYPE.at(a);
        if form_of(t) != EMPTY {
            if in_register(t) && free > 0 {
                free -= 1;
            } else {
                size += round_up(size_of(t), 8);
            }
        }
        a = ARG_NEXT.at(a);
    }
    size
}

static BOTTOM: Number = Number::new(); // distance of the lower end of the frame

fn write_own_call(r: usize) {
    let of = R_A.at(r);
    let t = R_C.at(r);
    let mut first = 0; // arguments for t0 and t1
    let mut second = 0;
    let mut next = 0;
    if is_large_result(t) {
        next = 1;
    }
    let mut distance = BOTTOM.get();
    let mut a = R_B.at(r);
    while a != 0 {
        let own = ARG_TYPE.at(a);
        if form_of(own) != EMPTY {
            if in_register(own) && next < 2 {
                if next == 0 {
                    first = a;
                } else {
                    second = a;
                }
                next += 1;
            } else {
                move_to_frame(distance, ARG_OPERAND.at(a), own);
                distance = distance.wrapping_add(round_up(size_of(own), 8));
            }
        }
        a = ARG_NEXT.at(a);
    }
    if operand(of) != X_FUNCTION {
        value_into(of, M_8, 2);
    }
    if is_large_result(t) {
        if R_TO.at(r) == 0 {
            fail(b"compiler: result without place");
        }
        address_into(R_TO.at(r), 0);
    } else if first != 0 {
        value_into(ARG_OPERAND.at(first), form_of(ARG_TYPE.at(first)), 0);
    }
    if second != 0 {
        value_into(ARG_OPERAND.at(second), form_of(ARG_TYPE.at(second)), 1);
    }
    if operand(of) != X_FUNCTION {
        one(b"call_address", 2);
    } else {
        forget_last();
        put_text(b"call ");
        put_target(X_OF.at(of));
        put_byte(10);
    }
}

fn write_call(r: usize) {
    let t = R_C.at(r);
    if is_c_call(r) {
        write_c_call(r, BOTTOM.get());
    } else {
        write_own_call(r);
    }
    let form = form_of(t);
    if R_TO.at(r) == 0 || form == EMPTY || is_large_result(t) {
        return;
    }
    if form == M_16 {
        keep_wide(R_TO.at(r));
    } else if form == PIECE {
        // the place may be shorter than two registers, other than that of a variable
        let to = R_TO.at(r);
        let own = operand(to) == X_VARIABLE && X_LOW.at(to) == 0 && !is_apart(X_OF.at(to)) && size_of(VAR_TYPE.at(X_OF.at(to))) == size_of(t);
        let mut place = SCRATCH.get();
        if own {
            place = frame_place(X_OF.at(to));
        }
        store_at(0, M_8, OWN_FRAME, place);
        if size_of(t) > 8 {
            store_at(1, M_8, OWN_FRAME, place.wrapping_add(8));
        }
        if !own {
            move_from_frame(to, place, size_of(t));
        }
    } else {
        keep_value(R_TO.at(r), form, 0);
    }
}

fn write_return(f: usize) {
    let v = FUN_RESULT.at(f);
    if v != 0 {
        let t = VAR_TYPE.at(v);
        let form = form_of(t);
        if is_large_result(t) {
            address_into(variable(v), 0);
            load_at(1, M_8, OWN_FRAME, RESULT_AT.get());
            set_number(2, size_of(t));
            helper(b"copy", 0);
        } else if form == PIECE || form == M_16 {
            address_into(variable(v), 1);
            load_at(0, M_8, 1, 0);
            if size_of(t) > 8 {
                load_at(1, M_8, 1, 8);
            }
        } else if form != EMPTY {
            value_into(variable(v), form, 0);
        }
    }
    for r in FIRST_FREE..6 {
        if is_saved(r) {
            load_at(r, M_8, OWN_FRAME, saved_at(r));
        }
    }
    put_text(b"stack_from t7\npop t7\nreturn\n");
    forget_last();
}

// ------ Functions

static RESULT_AT: Number = Number::new(); // where the address for a large result is kept

fn write_step(r: usize, f: usize) {
    let k = R_KIND.at(r) as usize;
    let form = R_FORM.at(r) as usize;
    let to = R_TO.at(r);
    if k == R_MOVE || k == R_FRESH {
        let own = form_of(R_B.at(r));
        if own == PIECE || own == M_16 {
            move_piece(to, R_A.at(r), size_of(R_B.at(r)));
        } else if own != EMPTY {
            let mut target = result_register(to);
            target = register_with(R_A.at(r), own, target);
            keep_value(to, own, target);
        }
    } else if k <= R_LAST_SIGNED {
        write_two(r);
    } else if k == R_NEGATE {
        // only real numbers
        value_into(R_A.at(r), form, 0);
        set_number(1, 1 << (8 * width_of_form(form) - 1));
        two(b"xor", 0, 1);
        if form == M_F4 {
            one(b"extend32", 0);
        }
        keep_value(to, form, 0);
    } else if k == R_INVERT {
        if form == M_16 {
            wide_into(R_A.at(r), 0, SCRATCH.get());
            helper(b"wide_invert", 0);
            keep_wide(to);
            return;
        }
        value_into(R_A.at(r), form, 0);
        set_number(1, greatest(8));
        if form == M_1 || form == M_2 {
            set_number(1, greatest(width_of_form(form)));
        }
        two(b"xor", 0, 1);
        keep_value(to, form, 0);
    } else if k == R_CONVERT {
        write_convert(r);
    } else if k == R_COPY {
        value_into(R_A.at(r), M_8, 0);
        value_into(to, M_8, 1);
        value_into(R_B.at(r), M_8, 2);
        if form == 1 {
            helper(b"copy", 0);
        } else {
            helper(b"move", 0);
        }
    } else if k == R_FILL {
        value_into(R_B.at(r), M_1, 0);
        value_into(R_A.at(r), M_8, 1);
        value_into(R_C.at(r), M_8, 2);
        helper(b"fill", 0);
    } else if k == R_LABEL {
        label_line(R_A.at(r));
    } else if k == R_JUMP {
        if R_NEXT.at(r) != 0 && R_KIND.at(R_NEXT.at(r)) as usize == R_LABEL && R_A.at(R_NEXT.at(r)) == R_A.at(r) {
            return;
        }
        jump_line(R_A.at(r));
    } else if k == R_IF || k == R_UNLESS {
        let a = register_with(R_A.at(r), M_1, 0);
        jump_flag(a, R_B.at(r), k == R_IF);
    } else if k == R_CALL {
        write_call(r);
    } else if k == R_HELP {
        write_help(r);
    } else if k == R_RETURN {
        write_return(f);
    } else if k == R_NEVER {
        put_text(b"jump x_never\n");
        forget_last();
    } else {
        fail(b"compiler: unknown step");
    }
}

fn jump_flag(r: usize, l: usize, when: bool) {
    if when {
        jump_number(b"jump_is_not", r, 0, l);
    } else {
        jump_number(b"jump_is", r, 0, l);
    }
}

// Takes the inputs to their places: first those in t0 and t1, then those in memory
fn write_inputs(f: usize, in_memory: bool) {
    let mut next = 0;
    let v = FUN_RESULT.at(f);
    if v != 0 && is_large_result(VAR_TYPE.at(v)) {
        if !in_memory {
            store_at(0, M_8, OWN_FRAME, RESULT_AT.get());
        }
        next = 1;
    }
    let mut distance = 16;
    let mut a = FUN_INPUTS.at(f);
    while a != 0 {
        let t = ARG_TYPE.at(a);
        let x = ARG_OPERAND.at(a);
        if form_of(t) != EMPTY {
            let used = uses_of(X_OF.at(x)) > 1;
            if in_register(t) && next < 2 {
                if used && !in_memory {
                    keep_value(x, form_of(t), next);
                }
                next += 1;
            } else {
                if !in_memory || !used {
                    // later or never
                } else if in_register(t) && register_of(X_OF.at(x)) != 0 {
                    load_at(register_of(X_OF.at(x)), form_of(t), OWN_FRAME, distance);
                } else if is_apart(X_OF.at(x)) {
                    move_from_frame(x, distance, size_of(t));
                }
                distance += round_up(size_of(t), 8);
            }
        }
        a = ARG_NEXT.at(a);
    }
}

// Inputs that come in memory stay where they are
fn place_inputs(f: usize) {
    let mut next = 0;
    let v = FUN_RESULT.at(f);
    if v != 0 && is_large_result(VAR_TYPE.at(v)) {
        next = 1;
    }
    let mut distance = 16;
    let mut a = FUN_INPUTS.at(f);
    while a != 0 {
        let t = ARG_TYPE.at(a);
        let own = X_OF.at(ARG_OPERAND.at(a));
        if form_of(t) != EMPTY {
            if in_register(t) && next < 2 {
                next += 1;
            } else {
                if register_of(own) == 0 && !is_apart(own) {
                    place_input(own, distance);
                }
                distance += round_up(size_of(t), 8);
            }
        }
        a = ARG_NEXT.at(a);
    }
}

// Variables that need an address at a multiple of more than 8
fn write_apart(f: usize) {
    let mut v = FUN_VARIABLES.at(f);
    while v != 0 {
        if is_used(v) && register_of(v) == 0 && is_apart(v) {
            let align = align_of(VAR_TYPE.at(v));
            let place = more_room(size_of(VAR_TYPE.at(v)) + align);
            store_at(1, M_8, OWN_FRAME, SCRATCH.get());
            copy(1, OWN_FRAME);
            add_number(1, place.wrapping_sub(2147483648).wrapping_add(align - 1));
            set_number(2, minus(align));
            two(b"and", 1, 2);
            store_at(1, M_8, OWN_FRAME, frame_place(v));
            load_at(1, M_8, OWN_FRAME, SCRATCH.get());
        }
        v = VAR_NEXT.at(v);
    }
}

pub fn write_function(f: usize) {
    place_variables(f);
    let v = FUN_RESULT.at(f);
    SCRATCH.set(more_room(48).wrapping_sub(2147483648));
    if v != 0 && is_large_result(VAR_TYPE.at(v)) {
        RESULT_AT.set(more_room(8).wrapping_sub(2147483648));
    }
    let mut most = 0;
    let mut r = first_step(f);
    while r != 0 {
        if R_KIND.at(r) as usize == R_CALL && room_of_call(r) > most {
            most = room_of_call(r);
        }
        r = R_NEXT.at(r);
    }
    let mut apart = 0;
    let mut w = FUN_VARIABLES.at(f);
    while w != 0 {
        if is_used(w) && register_of(w) == 0 && is_apart(w) {
            apart += round_up(size_of(VAR_TYPE.at(w)) + align_of(VAR_TYPE.at(w)), 8);
        }
        w = VAR_NEXT.at(w);
    }
    place_inputs(f);
    let whole = room() + apart + most;
    BOTTOM.set(minus(whole));
    put_text(b"push t7\nstack_to t7\nreserve ");
    put_digits(whole);
    put_byte(10);
    forget_last();
    for i in FIRST_FREE..6 {
        if is_saved(i) {
            store_at(i, M_8, OWN_FRAME, saved_at(i));
        }
    }
    write_apart(f);
    write_inputs(f, false);
    write_inputs(f, true);
    r = first_step(f);
    while r != 0 {
        let k = R_KIND.at(r) as usize;
        if k <= R_LAST_SIGNED && k & 15 >= R_EQUAL && is_for_jump(r) {
            write_compared_jump(r);
            r = R_NEXT.at(r);
        } else {
            write_step(r, f);
        }
        r = R_NEXT.at(r);
    }
}
