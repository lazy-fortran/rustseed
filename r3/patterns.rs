// Patterns: first the tests, then the variables
use crate::*;

// Whether a pattern takes references to the value, so that the value has to stay
pub fn binds_reference(p: usize) -> bool {
    find_binding(p, 1)
}

pub fn needs_mutable(p: usize) -> bool {
    find_binding(p, 2)
}

pub fn find_binding(p: usize, least: usize) -> bool {
    if p == 0 {
        return false;
    }
    let k = node(p);
    if k == P_BIND {
        return N_B.at(p) >= least || find_binding(N_C.at(p), least);
    }
    if k == P_FIELD {
        return find_binding(N_B.at(p), least);
    }
    let mut one = 0;
    if k == P_REFER || k == P_BOX || k == P_DEREF || k == P_TUPLE || k == P_SLICE || k == P_OR {
        one = N_A.at(p);
    } else if k == P_CALL || k == P_STRUCT {
        one = N_B.at(p);
    }
    while one != 0 {
        if find_binding(one, least) {
            return true;
        }
        one = N_NEXT.at(one);
    }
    false
}

fn has_variables(p: usize) -> bool {
    find_binding(p, 0)
}

// ------ The choice of one alternative in every a | b of a pattern: its number is in N_B, 0 if none is chosen

// The first part of a pattern, the others follow in the list
fn first_part_of(p: usize) -> usize {
    let k = node(p);
    if k == P_REFER || k == P_BOX || k == P_DEREF || k == P_TUPLE || k == P_SLICE {
        return N_A.at(p);
    }
    if k == P_CALL || k == P_STRUCT {
        return N_B.at(p);
    }
    if k == P_BIND {
        return N_C.at(p);
    }
    0
}

fn part_in_list(p: usize, one: usize) -> usize {
    if node(p) == P_STRUCT {
        return N_B.at(one);
    }
    one
}

pub fn has_choice(p: usize) -> bool {
    if node(p) == P_OR {
        return true;
    }
    let mut one = first_part_of(p);
    while one != 0 {
        if has_choice(part_in_list(p, one)) {
            return true;
        }
        one = N_NEXT.at(one);
    }
    false
}

fn chosen(p: usize) -> usize {
    let mut one = N_A.at(p);
    for _i in 1..N_B.at(p) {
        one = N_NEXT.at(one);
    }
    one
}

pub fn first_choice(p: usize) -> bool {
    if node(p) == P_OR {
        N_B.put(p, 1);
        return first_choice(N_A.at(p));
    }
    let mut one = first_part_of(p);
    while one != 0 {
        first_choice(part_in_list(p, one));
        one = N_NEXT.at(one);
    }
    true
}

// The last a | b changes first. Without a next one all are without choice again
pub fn next_choice(p: usize) -> bool {
    if node(p) == P_OR {
        let one = chosen(p);
        if next_choice(one) {
            return true;
        }
        if N_NEXT.at(one) != 0 {
            N_B.put(p, N_B.at(p) + 1);
            return first_choice(N_NEXT.at(one));
        }
        N_B.put(p, 0);
        return false;
    }
    next_among(p, first_part_of(p))
}

fn next_among(p: usize, one: usize) -> bool {
    if one == 0 {
        return false;
    }
    if next_among(p, N_NEXT.at(one)) {
        return true;
    }
    let part = part_in_list(p, one);
    if next_choice(part) {
        let mut later = N_NEXT.at(one);
        while later != 0 {
            first_choice(part_in_list(p, later));
            later = N_NEXT.at(later);
        }
        return true;
    }
    false
}

static LOOKED: Number = Number::new(); // type behind the references that a pattern looks through

fn look_through(p: usize, x: usize, t: usize) -> usize {
    let mut place = x;
    let mut of = t;
    for _i in 0..N_CHANGE.at(p) {
        of = first_of(of);
        place = pointed_by(place, of);
    }
    LOOKED.set(of);
    place
}

// Jumps to other if the value at a place does not fit
pub fn test(p: usize, first: usize, first_type: usize, other: usize) {
    let k = node(p);
    if k == P_ANY || k == P_REST {
        return;
    }
    if k == P_BIND && N_C.at(p) == 0 {
        return;
    }
    let x = look_through(p, first, first_type);
    let t = LOOKED.get();
    if k == P_BIND {
        test(N_C.at(p), x, t, other);
    } else if k == P_PATH {
        let u = N_INFO.at(p);
        let d = N_A.at(u);
        if definition(d) == VARIANT {
            test_variant(x, t, d, other);
        } else if definition(d) == CONSTANT {
            let f = constant_function(d, exact_list(put_in_list(N_B.at(u), LIST.get())));
            test_equal(x, t, new_operand(X_DATA, 0, constant_place(f)), other);
        }
    } else if k == P_LITERAL {
        let e = N_A.at(p);
        test_equal(x, t, value_for_test(e), other);
    } else if k == P_RANGE {
        let v = kept(x, t);
        if N_A.at(p) != 0 {
            let least = value_for_test(N_A.at(p));
            jump_unless(compute_step(operator_step(LESS_EQUAL, t), t, least, v), other);
        }
        if N_B.at(p) != 0 {
            let most = value_for_test(N_B.at(p));
            let mut operator = LESS;
            if N_C.at(p) != 0 {
                operator = LESS_EQUAL;
            }
            jump_unless(compute_step(operator_step(operator, t), t, v, most), other);
        }
    } else if k == P_REFER {
        test(N_A.at(p), pointed_by(x, first_of(t)), first_of(t), other);
    } else if k == P_BOX {
        test(N_A.at(p), box_content(x, t, 0), list_at(second_of(t), 0), other);
    } else if k == P_DEREF {
        let to = target_type(t);
        test(N_A.at(p), deref_by_trait(x, t, to, false), to, other);
    } else if k == P_TUPLE {
        test_list(N_A.at(p), x, t, 0, other);
    } else if k == P_CALL || k == P_STRUCT {
        let d = N_A.at(N_INFO.at(p));
        let mut variant = 0;
        if definition(d) == VARIANT {
            variant = d;
            test_variant(x, t, d, other);
        }
        if k == P_CALL {
            test_list(N_B.at(p), x, t, variant, other);
        } else {
            let mut one = N_B.at(p);
            while one != 0 {
                let i = N_INFO.at(one) - 1;
                test(N_B.at(one), part_of(x, t, variant, i), part_type(t, variant, i), other);
                one = N_NEXT.at(one);
            }
        }
    } else if k == P_SLICE {
        test_slice(p, x, t, other);
    } else if k == P_OR && N_B.at(p) != 0 {
        test(chosen(p), x, t, other);
    } else if k == P_OR {
        let fine = new_label();
        let mut one = N_A.at(p);
        while N_NEXT.at(one) != 0 {
            let next = new_label();
            test(one, x, t, next);
            jump(fine);
            put_label(next);
            one = N_NEXT.at(one);
        }
        test(one, x, t, other);
        put_label(fine);
    }
}

fn part_of(x: usize, t: usize, variant: usize, i: usize) -> usize {
    if kind_of(t) == Y_DEFINED && definition(first_of(t)) == UNION {
        return x;
    }
    field_of(x, t, variant, i)
}

fn part_type(t: usize, variant: usize, i: usize) -> usize {
    list_at(field_types(t, variant), i)
}

fn value_for_test(e: usize) -> usize {
    let v = new_variable(of_type(changed_type(e)));
    into(e, variable(v));
    variable(v)
}

fn test_variant(x: usize, t: usize, d: usize, other: usize) {
    let is = is_variant(x, t, d);
    if operand(is) != X_NUMBER {
        jump_unless(is, other);
    } else if X_LOW.at(is) == 0 {
        jump(other);
    }
}

fn test_equal(x: usize, t: usize, y: usize, other: usize) {
    if is_simple(t) || kind_of(t) == Y_POINTER && !is_wide(first_of(t)) || kind_of(t) == Y_FUNCTION {
        if form_of(t) != EMPTY {
            jump_unless(compute_step(R_EQUAL, t, x, y), other);
        }
        return;
    }
    if kind_of(t) == Y_REFER {
        // the references themselves do not matter
        let of = first_of(t);
        test_equal(pointed_by(x, of), of, pointed_by(y, of), other);
        return;
    }
    let result = variable(new_variable(Y_BOOL));
    let method = member_with_kind(language(b"eq"), intern(b"eq"), FUNCTION);
    let list = new_argument(pointer_to(x, t), refer(t, 0), new_argument(pointer_to(y, t), refer(t, 0), 0));
    call_definition(result, method, list_of_two(t, t), list, Y_BOOL);
    jump_unless(result, other);
}

fn test_list(list: usize, x: usize, t: usize, variant: usize, other: usize) {
    let types = field_types(t, variant);
    let mut i = 0;
    let mut p = list;
    while p != 0 {
        if is_rest(p) {
            i = list_count(types) - count(N_NEXT.at(p));
        } else {
            test(p, part_of(x, t, variant, i), list_at(types, i), other);
            i += 1;
        }
        p = N_NEXT.at(p);
    }
}

fn length_of(x: usize, t: usize) -> usize {
    if kind_of(t) == Y_ARRAY {
        return number(array_count(t));
    }
    X_LENGTH.at(x)
}

fn rest_among(list: usize) -> usize {
    let mut p = list;
    while p != 0 {
        if is_rest(p) {
            return p;
        }
        p = N_NEXT.at(p);
    }
    0
}

// The place of an element that is n before the end
fn element_before_end(x: usize, t: usize, n: usize) -> usize {
    let of = first_of(t);
    let length = length_of(x, t);
    if operand(length) == X_NUMBER {
        return element(x, of, number(X_LOW.at(length) - n));
    }
    element(x, of, compute_step(R_SUB, Y_USIZE, length, number(n)))
}

fn test_slice(p: usize, x: usize, t: usize, other: usize) {
    let list = N_A.at(p);
    let rest = rest_among(list);
    let mut least = count(list);
    if rest != 0 {
        least -= 1;
    }
    if kind_of(t) != Y_ARRAY {
        let length = X_LENGTH.at(x);
        if rest == 0 {
            jump_unless(compute_step(R_EQUAL, Y_USIZE, length, number(least)), other);
        } else {
            jump_unless(compute_step(R_LESS_EQUAL, Y_USIZE, number(least), length), other);
        }
    }
    let of = first_of(t);
    let mut behind = false;
    let mut i = 0;
    let mut one = list;
    while one != 0 {
        if one == rest {
            behind = true;
        } else if behind {
            test(one, element_before_end(x, t, count(one)), of, other);
        } else {
            test(one, element(x, of, number(i)), of, other);
        }
        i += 1;
        one = N_NEXT.at(one);
    }
}

// What a smart pointer refers to
fn target_type(t: usize) -> usize {
    exact(new_type(Y_ASSOCIATED, member_of(language(b"deref"), intern(b"Target"), TYPES), list_of(t), 0))
}

// ------ Variables

pub fn bind(p: usize, first: usize, first_type: usize) {
    let k = node(p);
    if k == P_ANY || k == P_REST || k == P_LITERAL || k == P_RANGE || k == P_PATH {
        return;
    }
    if !has_variables(p) {
        return;
    }
    let x = look_through(p, first, first_type);
    let t = LOOKED.get();
    if k == P_BIND {
        bind_variable(p, x, t);
        if N_C.at(p) != 0 {
            bind(N_C.at(p), x, t);
        }
    } else if k == P_REFER {
        bind(N_A.at(p), pointed_by(x, first_of(t)), first_of(t));
    } else if k == P_BOX {
        bind(N_A.at(p), box_content(x, t, path_of(x, t)), list_at(second_of(t), 0));
    } else if k == P_DEREF {
        let to = target_type(t);
        bind(N_A.at(p), deref_by_trait(x, t, to, needs_mutable(p)), to);
    } else if k == P_TUPLE {
        bind_list(N_A.at(p), x, t, 0);
    } else if k == P_CALL || k == P_STRUCT {
        let d = N_A.at(N_INFO.at(p));
        let mut variant = 0;
        if definition(d) == VARIANT {
            variant = d;
        }
        if k == P_CALL {
            bind_list(N_B.at(p), x, t, variant);
        } else {
            let mut one = N_B.at(p);
            while one != 0 {
                let i = N_INFO.at(one) - 1;
                if has_variables(N_B.at(one)) {
                    bind(N_B.at(one), part_of(x, t, variant, i), part_type(t, variant, i));
                }
                one = N_NEXT.at(one);
            }
        }
    } else if k == P_SLICE {
        bind_slice(p, x, t);
    } else if k == P_OR && N_B.at(p) != 0 {
        bind(chosen(p), x, t);
    } else if k == P_OR {
        // which case it was is found out again
        let bound = bound_count();
        let end = new_label();
        let mut one = N_A.at(p);
        while one != 0 {
            let next = new_label();
            if N_NEXT.at(one) != 0 {
                test(one, x, t, next);
            }
            forget_bound(bound);
            bind(one, x, t);
            jump(end);
            put_label(next);
            one = N_NEXT.at(one);
        }
        put_label(end);
    }
}

fn bind_variable(p: usize, x: usize, t: usize) {
    let l = N_INFO.at(p);
    let of = of_type(LO_TYPE.at(l));
    let v = shared_variable(l, of);
    if N_B.at(p) == 0 {
        move_value(variable(v), x, of);
        if !copies(of) && WITHOUT_MOVES.get() == 0 {
            gone(x, of);
        }
    } else {
        let place = variable(v);
        move_value(place, address(x), Y_USIZE);
        if is_wide(t) {
            move_value(behind_by(place, 8), X_LENGTH.at(x), Y_USIZE);
        }
    }
    add_bound(v);
}

// The cases of | bind the same variables
fn shared_variable(l: usize, t: usize) -> usize {
    let known = own_local(l);
    if known != 0 && VAR_TYPE.at(known) == t {
        return known;
    }
    let v = new_variable(t);
    put_local(l, variable(v));
    v
}

fn bind_list(list: usize, x: usize, t: usize, variant: usize) {
    let types = field_types(t, variant);
    let mut i = 0;
    let mut p = list;
    while p != 0 {
        if is_rest(p) {
            i = list_count(types) - count(N_NEXT.at(p));
        } else {
            if has_variables(p) {
                bind(p, part_of(x, t, variant, i), list_at(types, i));
            }
            i += 1;
        }
        p = N_NEXT.at(p);
    }
}

fn bind_slice(p: usize, x: usize, t: usize) {
    let list = N_A.at(p);
    let rest = rest_among(list);
    let of = first_of(t);
    let mut behind = false;
    let mut i = 0;
    let mut one = list;
    while one != 0 {
        if one == rest {
            behind = true;
            if node(one) == P_BIND {
                let start = with_length(element(x, of, number(i)), 0);
                let length = length_of(x, t);
                let others = count(list) - 1;
                if kind_of(t) == Y_ARRAY {
                    let more = array_count(t) - others;
                    bind_variable(one, start, new_type(Y_ARRAY, of, value_constant(more, Y_USIZE), 0));
                    for j in 0..more {
                        if N_B.at(one) == 0 && !copies(of) && WITHOUT_MOVES.get() == 0 {
                            gone(element(x, of, number(i + j)), of); // the array ends element by element
                        }
                    }
                } else {
                    let left = compute_step(R_SUB, Y_USIZE, length, number(others));
                    bind_variable(one, with_length(start, left), t);
                }
            }
        } else if behind {
            bind(one, element_before_end(x, t, count(one)), of);
        } else {
            bind(one, element(x, of, number(i)), of);
        }
        i += 1;
        one = N_NEXT.at(one);
    }
}
