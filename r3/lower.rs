// The steps of a body: from its tree with types and the exact arguments of its parameters
use crate::*;

pub static LIST: Number = Number::new(); // arguments of the function at work
static CLOSURE_AT_WORK: Number = Number::new(); // 0 outside of closures
static CLOSURE_TYPE: Number = Number::new();
static CLOSURE_PLACE: Number = Number::new(); // where the things that it holds are

pub fn of_type(t: usize) -> usize {
    exact(put_in(t, LIST.get()))
}

fn type_at(e: usize) -> usize {
    of_type(N_TYPE.at(e))
}

fn type_behind(e: usize) -> usize {
    of_type(changed_type(e))
}

fn list_in(l: usize) -> usize {
    exact_list(put_in_list(l, LIST.get()))
}

// ------ Variables of the program

static LOCAL_PLACE: Table<MAX_LOCALS> = Table::new();
static LOCAL_FUN: Table<MAX_LOCALS> = Table::new();

pub fn put_local(l: usize, x: usize) {
    LOCAL_PLACE.put(l, x);
    LOCAL_FUN.put(l, FUN.get());
}

fn local_place(l: usize) -> usize {
    if is_outside(l) {
        let x = held_place(l, 0);
        if x == 0 {
            say_name(LO_NAME.at(l));
            fail(b": the closure does not hold this variable");
        }
        return x;
    }
    if LOCAL_FUN.at(l) != FUN.get() {
        say_name(LO_NAME.at(l));
        fail(b": compiler: variable without a place");
    }
    LOCAL_PLACE.at(l)
}

// Whether a variable is not one of the closure at work
fn is_outside(l: usize) -> bool {
    CLOSURE_AT_WORK.get() != 0 && !owned_inside(l, CLOSURE_AT_WORK.get())
}

// The place of l.path in what the closure at work holds, 0 if it does not hold all of it
fn held_place(l: usize, path: usize) -> usize {
    let mut c = captures_of(CLOSURE_AT_WORK.get());
    let mut i = 0;
    while c != 0 && !(N_A.at(c) == l && begins_path(N_C.at(c), path)) {
        c = N_NEXT.at(c);
        i += 1;
    }
    if c == 0 {
        return 0;
    }
    let mut t = of_type(LO_TYPE.at(l));
    let held = list_count(N_C.at(c));
    for j in 0..held {
        t = type_along(t, list_at(path, j));
    }
    let mut x = field_of(CLOSURE_PLACE.get(), CLOSURE_TYPE.get(), 0, i);
    if !holds_itself(c) {
        x = pointed_by(x, t);
    }
    along_path(x, t, path, held)
}

fn type_along(t: usize, step: usize) -> usize {
    if step == PATH_DEREF {
        if is_box(t) {
            return list_at(second_of(t), 0);
        }
        return first_of(t);
    }
    list_at(field_types(t, 0), step - 1)
}

// From the place x of type t along the fields of a path, whose first ones are behind already
fn along_path(first: usize, of: usize, path: usize, start: usize) -> usize {
    let mut x = first;
    let mut t = of;
    for j in start..list_count(path) {
        let i = list_at(path, j);
        let to = type_along(t, i);
        if i != PATH_DEREF {
            x = field_of(x, t, 0, i - 1);
        } else if is_box(t) {
            x = box_content(x, t, path_of(x, t));
        } else {
            x = pointed_by(x, to);
        }
        t = to;
    }
    x
}

// ------ Loops and blocks that can be left

const MAX_WAYS_OUT: usize = 100000;
static OUTS: Number = Number::new();
static OUT_NODE: Table<MAX_WAYS_OUT> = Table::new();
static OUT_FUN: Table<MAX_WAYS_OUT> = Table::new();
static OUT_BREAK: Table<MAX_WAYS_OUT> = Table::new();
static OUT_AGAIN: Table<MAX_WAYS_OUT> = Table::new();
static OUT_PLACE: Table<MAX_WAYS_OUT> = Table::new();
static OUT_HOLDS: Table<MAX_WAYS_OUT> = Table::new();

fn enter_out(e: usize, end: usize, again: usize, to: usize) {
    let o = OUTS.next();
    limit(o, MAX_WAYS_OUT);
    OUT_NODE.put(o, e);
    OUT_FUN.put(o, FUN.get());
    OUT_BREAK.put(o, end);
    OUT_AGAIN.put(o, again);
    OUT_PLACE.put(o, to);
    OUT_HOLDS.put(o, HOLDS.get());
}

fn leave_out() {
    OUTS.set(OUTS.get() - 1);
}

fn out_of(e: usize) -> usize {
    let mut o = OUTS.get();
    while o > 0 {
        o -= 1;
        if OUT_NODE.at(o) == e {
            return o;
        }
    }
    fail(b"compiler: no such loop")
}

// Whether an expression can leave the function or a loop, so that values made before it have to be dropped
static N_LEAVES: Bytes<150000000> = Bytes::new(); // 1: no, 2: yes

fn leaves(e: usize) -> bool {
    if e == 0 {
        return false;
    }
    if N_LEAVES.at(e) == 0 {
        let mut result = 1;
        if find_leaving(e) {
            result = 2;
        }
        N_LEAVES.put(e, result);
    }
    N_LEAVES.at(e) == 2
}

fn any_leaves(list: usize) -> bool {
    let mut e = list;
    while e != 0 {
        if leaves(e) {
            return true;
        }
        e = N_NEXT.at(e);
    }
    false
}

fn find_leaving(e: usize) -> bool {
    let k = node(e);
    let a = N_A.at(e);
    let b = N_B.at(e);
    let c = N_C.at(e);
    if k == E_RETURN || k == E_BREAK || k == E_CONTINUE || k == E_TRY {
        return true;
    }
    if k == E_UNARY || k == E_CAST || k == E_REFER || k == E_FIELD || k == E_REPEAT || k == E_BOX || k == S_VALUE || k == S_DONE || k == E_LOOP {
        return leaves(a);
    }
    if k == E_BINARY || k == E_ASSIGN || k == E_INDEX || k == E_RANGE || k == E_WHILE {
        return leaves(a) || leaves(b);
    }
    if k == E_CALL {
        return leaves(a) || any_leaves(b);
    }
    if k == E_METHOD {
        return leaves(a) || any_leaves(c);
    }
    if k == E_TUPLE || k == E_ARRAY || k == E_BLOCK {
        return any_leaves(a);
    }
    if k == E_STRUCT {
        return any_leaves(b) || leaves(c);
    }
    if k == E_INITIAL || k == E_LET {
        return leaves(b);
    }
    if k == E_IF {
        return leaves(a) || leaves(b) || leaves(c);
    }
    if k == E_FOR {
        return leaves(b) || leaves(c);
    }
    if k == E_MATCH {
        return leaves(a) || any_leaves(b);
    }
    if k == E_ARM {
        return leaves(b) || leaves(c);
    }
    if k == S_LET {
        return leaves(c) || N_D.at(e) > SUPER_LET && leaves(N_D.at(e));
    }
    false
}

// ------ Values

pub fn change_count(e: usize) -> usize {
    count(N_CHANGE.at(e))
}

pub fn change_at(e: usize, i: usize) -> usize {
    let mut c = N_CHANGE.at(e);
    for _n in 0..i {
        c = N_NEXT.at(c);
    }
    c
}

// Type behind the first n changes
fn type_after(e: usize, n: usize) -> usize {
    if n == 0 {
        return type_at(e);
    }
    type_at(change_at(e, n - 1))
}

// Takes the value out of a place
fn take_value(to: usize, x: usize, t: usize) {
    move_value(to, x, t);
    if !copies(t) {
        gone(x, t);
    }
}

// Puts the value of an expression into a place
pub fn into(e: usize, to: usize) {
    into_after(e, change_count(e), to);
}

fn is_place_after(e: usize, n: usize) -> bool {
    if n == 0 {
        let k = node(e);
        if k == E_PATH {
            let u = N_INFO.at(e);
            return N_C.at(u) == A_LOCAL || N_C.at(u) == A_DEFINITION && definition(N_A.at(u)) == STATIC;
        }
        return k == E_FIELD || k == E_INDEX || k == E_UNARY && N_B.at(e) == MUL;
    }
    let kind = N_A.at(change_at(e, n - 1));
    kind == DEREFER || kind == DEREFER_BY_TRAIT
}

fn into_after(e: usize, n: usize, to: usize) {
    place_message(e);
    if is_place_after(e, n) {
        let t = type_after(e, n);
        take_value(to, place_after(e, n, false), t);
        return;
    }
    if n == 0 {
        into_raw(e, to);
        return;
    }
    let c = change_at(e, n - 1);
    let kind = N_A.at(c);
    let t = type_at(c);
    let from = type_after(e, n - 1);
    if kind == BORROW || kind == BORROW_RAW {
        borrow(e, n - 1, N_B.at(c), from, to);
    } else if kind == UNSIZE {
        let v = value_after(e, n - 1, 0);
        unsize(to, t, v, from);
    } else if kind == FUNCTION_POINTER {
        into_after(e, n - 1, variable(new_variable(from)));
        move_value(to, function_operand(function_pointer_of(from)), t);
    } else {
        into_after(e, n - 1, to);
    }
}

pub static PANIC_PLACE: Number = Number::new(); // outside of all macros

// A panic names the place where its expression begins, for a method that of its name
fn place_message(e: usize) {
    let mut one = e;
    let mut k = node(one);
    while k == E_CALL || k == E_INDEX || k == E_BINARY || k == E_FIELD || k == E_TRY || k == E_CAST || k == E_METHOD && one != e {
        one = N_A.at(one);
        k = node(one);
    }
    if N_TOKEN.at(one) != 0 {
        MESSAGE_PLACE.set(K_PLACE.at(N_TOKEN.at(one)));
        PANIC_PLACE.set(place_of(N_TOKEN.at(one)));
    }
}

// &x or &mut x
fn borrow(e: usize, n: usize, mutable: usize, from: usize, to: usize) {
    if n == 0 && (mutable == 0 || node(e) == E_ARRAY && N_A.at(e) == 0) && is_fixed(e) {
        // the value of a constant expression stays for ever
        let place = constant_place(function(F_EXPRESSION, e, LIST.get()));
        move_value(to, address(new_operand(X_DATA, 0, place)), Y_USIZE);
        return;
    }
    let x = place_after(e, n, mutable == 1);
    move_value(to, address(x), Y_USIZE);
    if is_wide(from) {
        move_value(behind_by(to, 8), X_LENGTH.at(x), Y_USIZE);
    }
}

// The value of an expression as an operand that stays the same. rest: the expressions that come before its use
fn value_of(e: usize, rest: usize) -> usize {
    value_after(e, change_count(e), rest)
}

fn is_calm(list: usize) -> bool {
    let mut e = list;
    while e != 0 {
        if N_CHANGE.at(e) != 0 || node(e) != E_LITERAL && node(e) != E_PATH {
            return false;
        }
        e = N_NEXT.at(e);
    }
    true
}

static VAR_PENDING: Bytes<100000000> = Bytes::new(); // 1: held only until it is used

fn value_after(e: usize, n: usize, rest: usize) -> usize {
    let t = type_after(e, n);
    if n == 0 && node(e) == E_LITERAL {
        return literal(e, t);
    }
    if !is_sized(t) {
        let x = place_after(e, n, true);
        gone(x, t);
        return x;
    }
    if is_calm(rest) && is_place_after(e, n) {
        let x = place_after(e, n, false);
        if !copies(t) {
            gone(x, t);
        }
        return x;
    }
    let v = new_variable(t);
    into_after(e, n, variable(v));
    if needs_drop(t) && any_leaves(rest) {
        VAR_PENDING.put(v, 1);
        full(v);
        hold(v);
    } else {
        VAR_PENDING.put(v, 0);
    }
    variable(v)
}

// The value was given away
fn used(x: usize, t: usize) {
    if operand(x) == X_VARIABLE && X_LOW.at(x) == 0 && VAR_PENDING.at(X_OF.at(x)) != 0 {
        gone(x, t);
    }
}

// ------ Literals

fn text_place(name: usize) -> usize {
    let bytes = text_data(name);
    let key = name * 2 + 1;
    let known = kept_data(key);
    if known != 0 {
        return known;
    }
    let place = new_data(16, 8);
    put_address(place, bytes);
    put_number(place + 8, NAME_LENGTH.at(name), 8);
    keep_data(key, place);
    place
}

fn text_data(name: usize) -> usize {
    let key = name * 2;
    let known = kept_data(key);
    if known != 0 {
        return known;
    }
    let place = new_data(NAME_LENGTH.at(name), 1);
    for i in 0..NAME_LENGTH.at(name) {
        put_number(place + i, NAME_BYTES.at(NAME_START.at(name) + i) as usize, 1);
    }
    keep_data(key, place);
    place
}

pub fn text_operand(name: usize) -> usize {
    new_operand(X_DATA, 0, text_place(name))
}

// Of the field at the end of a path a.b.c or Variant.a
fn offset_of(first: usize, path: usize) -> usize {
    let mut t = first;
    let mut s = path;
    let mut at = 0;
    while s != 0 {
        let mut variant = 0;
        if kind_of(t) == Y_DEFINED && definition(first_of(t)) == ENUM {
            variant = first_named(first_of(t), token_name(N_A.at(s)));
            s = N_NEXT.at(s);
        }
        let name = token_name(N_A.at(s));
        let mut i = 0;
        if kind_of(t) == Y_DEFINED {
            let mut f = field_named(first_of(t), name);
            if variant != 0 {
                f = field_named(variant, name);
            }
            if f == 0 {
                fail_name(b"unknown field", name);
            }
            i = D_INDEX.at(f);
        } else {
            i = L_LOW.at(K_VALUE.at(N_A.at(s)));
        }
        at += field_place(t, variant, i);
        t = list_at(field_types(t, variant), i);
        s = N_NEXT.at(s);
    }
    at
}

fn literal(e: usize, t: usize) -> usize {
    let token = N_A.at(e);
    let k = K_KIND.at(token) as usize;
    let v = K_VALUE.at(token);
    if k == NAME {
        let mut n = 0;
        if v == W_TRUE {
            n = 1;
        }
        return number(n);
    }
    if k == TEXT || k == C_TEXT {
        return text_operand(v);
    }
    if k == BYTE_TEXT {
        if is_wide(first_of(t)) {
            return text_operand(v);
        }
        return address(new_operand(X_DATA, 0, text_data(v)));
    }
    if k == INTEGER {
        if is_real(t) {
            return number(real_bits(L_TEXT.at(v), t));
        }
        return wide_number(L_LOW.at(v), L_HIGH.at(v));
    }
    if k == REAL {
        return number(real_bits(v, t));
    }
    number(v)
}

// ------ Places

pub fn value_place(e: usize, mutable: bool) -> usize {
    place_after(e, change_count(e), mutable)
}

// Expressions whose values live as long as the variable of their let
static N_LONG: Bytes<150000000> = Bytes::new();
static LONG_NEXT: Number = Number::new();

fn new_place(e: usize, n: usize) -> usize {
    let t = type_after(e, n);
    let v = new_variable(t);
    let mut place = 0;
    let long = N_LONG.at(e) != 0;
    if long {
        place = LONG_NEXT.next();
    }
    into_after(e, n, variable(v));
    full(v);
    if long {
        hold_at(place, v);
    } else {
        hold(v);
    }
    variable(v)
}

fn place_after(e: usize, n: usize, mutable: bool) -> usize {
    if n == 0 {
        return place_raw(e, mutable);
    }
    let c = change_at(e, n - 1);
    let kind = N_A.at(c);
    let from = type_after(e, n - 1);
    if kind == DEREFER {
        return dereferred_place(e, n - 1, from, mutable);
    }
    if kind == DEREFER_BY_TRAIT {
        let x = place_after(e, n - 1, mutable);
        return deref_by_trait(x, from, type_at(c), mutable);
    }
    new_place(e, n)
}

// *x for the value behind n changes
fn dereferred_place(e: usize, n: usize, from: usize, mutable: bool) -> usize {
    if CLOSURE_AT_WORK.get() != 0 && kind_of(from) != Y_POINTER && is_chain(e, n) && is_outside(CHAIN_LOCAL.get()) {
        let x = held_place(CHAIN_LOCAL.get(), longer_path(CHAIN_PATH.get(), PATH_DEREF));
        if x != 0 {
            return x;
        }
    }
    if is_box(from) {
        let x = place_after(e, n, mutable);
        return box_content(x, from, path_of(x, from));
    }
    let mut deep = mutable;
    if kind_of(from) != Y_REFER || second_of(from) == 0 {
        deep = false;
    }
    let to = first_of(from);
    if is_place_after(e, n) {
        return pointed_by(place_after(e, n, deep), to);
    }
    if n > 0 && (N_A.at(change_at(e, n - 1)) == BORROW || N_A.at(change_at(e, n - 1)) == BORROW_RAW) {
        // *&x
        return place_after(e, n - 1, N_B.at(change_at(e, n - 1)) == 1);
    }
    pointed_by(value_after(e, n, 0), to)
}

pub fn deref_by_trait(x: usize, from: usize, to: usize, mutable: bool) -> usize {
    let mut d = language(b"deref");
    let mut name: &[u8] = b"deref";
    let mut way = 0;
    if mutable && holds_exact(language(b"deref_mut"), list_of(from)) {
        d = language(b"deref_mut");
        name = b"deref_mut";
        way = 1;
    }
    let result = refer(to, way);
    let v = variable(new_variable(result));
    let method = member_with_kind(d, intern(name), FUNCTION);
    call_definition(v, method, list_of(from), new_argument(pointer_to(x, from), refer(from, way), 0), result);
    pointed_by(v, to)
}

fn holds_exact(of_trait: usize, arguments: usize) -> bool {
    let environment = ENVIRONMENT.get();
    let before = EXACT.get();
    ENVIRONMENT.set(1);
    EXACT.set(1);
    let r = evaluate(of_trait, arguments);
    ENVIRONMENT.set(environment);
    EXACT.set(before);
    r >= BY_IMPL
}

fn place_raw(e: usize, mutable: bool) -> usize {
    place_message(e);
    let k = node(e);
    if k == E_PATH {
        let u = N_INFO.at(e);
        if N_C.at(u) == A_LOCAL {
            return local_place(N_A.at(u));
        }
        if N_C.at(u) == A_DEFINITION && definition(N_A.at(u)) == STATIC {
            return new_operand(X_DATA, 0, static_place(N_A.at(u)));
        }
        return new_place(e, 0);
    }
    if k == E_FIELD {
        if CLOSURE_AT_WORK.get() != 0 && is_chain(e, 0) && is_outside(CHAIN_LOCAL.get()) {
            let x = held_place(CHAIN_LOCAL.get(), CHAIN_PATH.get());
            if x != 0 {
                return x;
            }
        }
        let a = N_A.at(e);
        let t = type_behind(a);
        let x = value_place(a, mutable);
        if kind_of(t) == Y_DEFINED && definition(first_of(t)) == UNION {
            return x;
        }
        return field_of(x, t, 0, N_INFO.at(e) - 1);
    }
    if k == E_INDEX {
        return indexed_place(e, mutable);
    }
    if k == E_UNARY && N_B.at(e) == MUL {
        let a = N_A.at(e);
        let from = type_behind(a);
        let what = kind_of(from);
        if what == Y_REFER || what == Y_POINTER || is_box(from) {
            return dereferred_place(a, change_count(a), from, mutable);
        }
        let x = value_place(a, mutable);
        return deref_by_trait(x, from, type_at(e), mutable);
    }
    new_place(e, 0)
}

fn indexed_place(e: usize, mutable: bool) -> usize {
    let a = N_A.at(e);
    let b = N_B.at(e);
    let t = type_behind(a);
    let x = value_place(a, mutable);
    if N_INFO.at(e) == 1 {
        let i = value_of(b, 0);
        place_message(e);
        let mut length = X_LENGTH.at(x);
        if kind_of(t) == Y_ARRAY {
            length = number(array_count(t));
        }
        let fine = new_label();
        if !(operand(i) == X_NUMBER && operand(length) == X_NUMBER && X_LOW.at(i) < X_LOW.at(length)) {
            jump_if(compute_step(R_LESS, Y_USIZE, i, length), fine);
            let list = new_argument(i, Y_USIZE, new_argument(length, Y_USIZE, 0));
            call_function(0, target_of(language(b"panic_bounds_check"), 0), list, Y_NEVER);
            step(R_NEVER, 0, 0, 0, 0, 0);
        }
        put_label(fine);
        return element(x, first_of(t), i);
    }
    let i = type_behind(b);
    let index = value_of(b, 0);
    place_message(e);
    let mut d = language(b"index");
    let mut name: &[u8] = b"index";
    let mut way = 0;
    let arguments = list_of_two(t, i);
    if mutable && holds_exact(language(b"index_mut"), arguments) {
        d = language(b"index_mut");
        name = b"index_mut";
        way = 1;
    }
    let to = type_at(e);
    let result = refer(to, way);
    let v = variable(new_variable(result));
    let method = member_with_kind(d, intern(name), FUNCTION);
    let list = new_argument(pointer_to(x, t), refer(t, way), new_argument(index, i, 0));
    call_definition(v, method, arguments, list, result);
    pointed_by(v, to)
}

// The i-th element behind a place
pub fn element(x: usize, of: usize, i: usize) -> usize {
    let size = size_of(of);
    if operand(i) == X_NUMBER {
        return behind_by(with_length(x, 0), X_LOW.at(i) * size);
    }
    let distance = compute_step(R_MUL, Y_USIZE, i, number(size));
    let v = new_variable(Y_USIZE);
    step(R_ADD, M_8, variable(v), address(x), distance, 0);
    new_operand(X_MEMORY, v, 0)
}

// ------ Expressions that are constants, so that a reference to them stays valid for ever

fn has_inner_change(t: usize) -> bool {
    // something with a Cell in it can change even behind a &
    let k = kind_of(t);
    if k == Y_ARRAY {
        return has_inner_change(first_of(t));
    }
    if k == Y_DEFINED && first_of(t) == language(b"unsafe_cell") {
        return true;
    }
    if k == Y_TUPLE || k == Y_CLOSURE || k == Y_DEFINED && definition(first_of(t)) == STRUCT {
        return any_inner_change(field_types(t, 0));
    }
    if k == Y_DEFINED && definition(first_of(t)) == ENUM {
        let mut v = D_FIRST.at(first_of(t));
        while v != 0 {
            if any_inner_change(field_types(t, v)) {
                return true;
            }
            v = D_NEXT.at(v);
        }
    }
    k == Y_DEFINED && definition(first_of(t)) == UNION && any_inner_change(field_types(t, 0))
}

fn any_inner_change(types: usize) -> bool {
    for i in 0..list_count(types) {
        if has_inner_change(list_at(types, i)) {
            return true;
        }
    }
    false
}

fn all_fixed(list: usize) -> bool {
    let mut e = list;
    while e != 0 {
        if !is_fixed(e) {
            return false;
        }
        e = N_NEXT.at(e);
    }
    true
}

fn is_fixed(e: usize) -> bool {
    let k = node(e);
    if k == E_LITERAL {
        return true;
    }
    if k == E_PATH {
        let u = N_INFO.at(e);
        if N_C.at(u) == A_LOCAL {
            return false;
        }
        if N_C.at(u) == A_CONSTANT_PARAMETER {
            return true;
        }
        let d = definition(N_A.at(u));
        if d == STATIC {
            return false;
        }
        if d == CONSTANT {
            let t = type_at(e);
            return !may_drop(e) && !(has_inner_change(t) && constant_may_change(e));
        }
        return true;
    }
    if k == E_UNARY {
        return N_B.at(e) != MUL && is_number(type_at(e)) && is_fixed(N_A.at(e));
    }
    if k == E_BINARY {
        let o = N_C.at(e);
        if o == DIV || o == REM {
            if node(N_B.at(e)) != E_LITERAL || L_LOW.at(K_VALUE.at(N_A.at(N_B.at(e)))) == 0 {
                return false;
            }
        }
        return is_simple(type_at(N_A.at(e))) && is_simple(type_at(N_B.at(e))) && is_fixed(N_A.at(e)) && is_fixed(N_B.at(e));
    }
    if k == E_CAST {
        let from = kind_of(type_behind(N_A.at(e)));
        return is_fixed(N_A.at(e)) && from != Y_POINTER && !((from == Y_ITEM || from == Y_FUNCTION) && is_integer(type_at(e)));
    }
    if k == E_REFER {
        if N_B.at(e) == 1 {
            return node(N_A.at(e)) == E_ARRAY && N_A.at(N_A.at(e)) == 0;
        }
        let t = type_behind(N_A.at(e));
        return N_C.at(e) == 0 && is_fixed(N_A.at(e)) && !may_drop(N_A.at(e)) && !has_inner_change(t);
    }
    if k == E_TUPLE || k == E_ARRAY {
        return all_fixed(N_A.at(e)) && !may_drop(e);
    }
    if k == E_REPEAT {
        return is_fixed(N_A.at(e)) && !may_drop(e);
    }
    if k == E_FIELD {
        return is_fixed(N_A.at(e)) && N_CHANGE.at(N_A.at(e)) == 0 && !needs_drop(type_at(e));
    }
    if k == E_STRUCT {
        let t = type_at(e);
        let mut one = N_B.at(e);
        while one != 0 {
            if !is_fixed(N_B.at(one)) {
                return false;
            }
            one = N_NEXT.at(one);
        }
        return N_C.at(e) == 0 && !may_drop(e) && !has_inner_change(t);
    }
    if k == E_RANGE {
        return N_C.at(e) == 0 && (N_A.at(e) == 0 || is_fixed(N_A.at(e))) && (N_B.at(e) == 0 || is_fixed(N_B.at(e)));
    }
    if k == E_CALL {
        let t = type_at(e);
        let f = type_behind(N_A.at(e));
        if kind_of(f) != Y_ITEM || may_drop(e) || has_inner_change(t) || !all_fixed(N_B.at(e)) {
            return false;
        }
        let d = first_of(f);
        return definition(d) != FUNCTION || attribute(d, b"rustc_promotable") != 0;
    }
    false
}

// Does this constant value have an end of its own? None does not, whatever could be in it
fn may_drop(e: usize) -> bool {
    let t = type_at(e);
    if !needs_drop(t) {
        return false;
    }
    let k = node(e);
    if k == E_TUPLE || k == E_ARRAY {
        return any_may_drop(N_A.at(e));
    }
    if k == E_REPEAT {
        return may_drop(N_A.at(e));
    }
    if kind_of(t) != Y_DEFINED || drop_impl(t) != 0 || is_box(t) {
        return true;
    }
    if k == E_PATH {
        return definition(N_A.at(N_INFO.at(e))) != VARIANT && constant_may_change(e);
    }
    if k == E_CALL {
        let f = type_behind(N_A.at(e));
        return kind_of(f) != Y_ITEM || definition(first_of(f)) == FUNCTION || any_may_drop(N_B.at(e));
    }
    if k == E_STRUCT && N_C.at(e) == 0 {
        let mut one = N_B.at(e);
        while one != 0 {
            if may_drop(N_B.at(one)) {
                return true;
            }
            one = N_NEXT.at(one);
        }
        return false;
    }
    true
}

fn any_may_drop(list: usize) -> bool {
    let mut e = list;
    while e != 0 {
        if may_drop(e) {
            return true;
        }
        e = N_NEXT.at(e);
    }
    false
}

// None of a type with a Cell in it is as constant as anything else
fn constant_may_change(e: usize) -> bool {
    let u = N_INFO.at(e);
    let d = N_A.at(u);
    if D_BODY.at(d) == 0 || definition(D_PARENT.at(d)) == TRAIT {
        return true;
    }
    check_body(d);
    let tree = D_TREE.at(d);
    node(tree) != E_PATH || N_C.at(N_INFO.at(tree)) != A_DEFINITION || definition(N_A.at(N_INFO.at(tree))) != VARIANT
}

// ------ All kinds of expressions

fn into_raw(e: usize, to: usize) {
    let k = node(e);
    let t = type_at(e);
    let a = N_A.at(e);
    let b = N_B.at(e);
    if k == E_BUILTIN {
        move_value(to, number(offset_of(type_at(N_C.at(e)), N_C.at(e))), t);
    } else if k == E_LITERAL {
        move_value(to, literal(e, t), t);
    } else if k == E_PATH {
        into_path(e, to, t);
    } else if k == E_UNARY {
        into_unary(e, to, t);
    } else if k == E_BINARY {
        into_binary(e, to, t);
    } else if k == E_ASSIGN {
        assign(e);
    } else if k == E_CAST {
        into_cast(e, to, t);
    } else if k == E_REFER {
        let n = change_count(a);
        borrow(a, n, b, type_behind(a), to);
    } else if k == E_CALL {
        into_call(e, to, t);
    } else if k == E_METHOD {
        let u = N_INFO.at(e);
        let list = N_C.at(e);
        let self_type = type_behind(a);
        let own = value_of(a, list);
        if never_called(list) {
            return;
        }
        let more = arguments_of(list);
        used(own, self_type);
        place_message(e);
        call_definition(to, N_A.at(u), list_in(N_B.at(u)), new_argument(own, self_type, more), t);
    } else if k == E_RANGE {
        into_range(e, to, t);
    } else if k == E_TUPLE {
        into_fields(a, to, t);
    } else if k == E_ARRAY {
        into_fields(a, to, t);
    } else if k == E_REPEAT {
        into_repeated(e, to, t);
    } else if k == E_STRUCT {
        into_struct(e, to, t);
    } else if k == E_BLOCK {
        into_block(e, to);
    } else if k == E_IF {
        into_if(e, to);
    } else if k == E_MATCH {
        into_match(e, to);
    } else if k == E_LOOP || k == E_WHILE {
        into_loop(e, to);
    } else if k == E_FOR {
        into_for(e);
    } else if k == E_CLOSURE {
        into_closure(e, to, t);
    } else if k == E_RETURN {
        if a != 0 {
            into(a, return_place());
        }
        drop_to(FLOOR.get());
        leave_function();
    } else if k == E_YIELD {
        if a != 0 {
            into(a, yield_place());
        }
        lower_yield();
    } else if k == E_BREAK {
        let o = out_of(N_INFO.at(e));
        if b != 0 {
            into(b, OUT_PLACE.at(o));
        }
        drop_to(OUT_HOLDS.at(o));
        jump(OUT_BREAK.at(o));
    } else if k == E_CONTINUE {
        let o = out_of(N_INFO.at(e));
        drop_to(OUT_HOLDS.at(o));
        jump(OUT_AGAIN.at(o));
    } else if k == E_TRY {
        into_try(e, to, t);
    } else if k == E_BOX {
        into_box(e, to, t);
    } else {
        fail(b"this expression cannot be translated yet");
    }
}

// The number type with this many bytes
fn whole_type(width: usize) -> usize {
    for t in Y_U8..Y_U128 {
        if size_of(t) == width {
            return t;
        }
    }
    fail(b"constant argument with an odd size")
}

fn into_path(e: usize, to: usize, t: usize) {
    let u = N_INFO.at(e);
    if N_C.at(u) == A_CONSTANT_PARAMETER {
        let mut own = t;
        if kind_of(t) == Y_DEFINED {
            own = whole_type(size_of(t));
        }
        let n = constant_value(compute(of_type(first_part(N_B.at(u)))));
        let mut high = 0;
        if size_of(own) == 16 {
            high = high_half(n, own);
        }
        move_value(to, wide_number(n, high), own);
        return;
    }
    let d = N_A.at(u);
    let k = definition(d);
    if k == CONSTANT {
        if form_of(t) != EMPTY {
            move_value(to, constant_operand(d, list_in(N_B.at(u)), t), t);
        } else {
            constant_operand(d, list_in(N_B.at(u)), t);
        }
    } else if k == VARIANT && D_OTHER.at(d) != TUPLE_FORM {
        set_variant(to, t, d);
    }
}

// The value of a constant: a number if it is one
fn constant_operand(d: usize, list: usize, t: usize) -> usize {
    let place = constant_place(constant_function(d, list));
    let form = form_of(t);
    if form != PIECE && form != EMPTY && !is_address_at(place) {
        return wide_number(data_number(place, form), data_high(place, form));
    }
    new_operand(X_DATA, 0, place)
}

// The constant that is meant for exact arguments, which may be in an impl
pub fn constant_function(d: usize, list: usize) -> usize {
    let owner = D_PARENT.at(d);
    if owner == 0 || definition(d) != CONSTANT || definition(owner) != TRAIT {
        return function(F_CONSTANT, d, list);
    }
    let arguments = list_before(list, parameter_count(owner));
    let environment = ENVIRONMENT.get();
    let before = EXACT.get();
    let waits = WAITING.get();
    ENVIRONMENT.set(1);
    EXACT.set(1);
    let r = choose(owner, arguments);
    let mut of = d;
    let mut own = list;
    if r == BY_IMPL {
        take_impl(arguments);
        let chosen = CHOSEN_IMPL.get();
        own = CHOSEN_LIST.get();
        settle_waiting(waits, true);
        let inside = normal_list(resolved_list(own));
        CHOSEN_LIST.set(inside);
        let mut member = member_with_kind(chosen, D_NAME.at(d), CONSTANT);
        if member == 0 {
            member = general_member(chosen, d);
            let general = CHOSEN_LIST.get();
            settle_waiting(waits, true);
            CHOSEN_LIST.set(general);
        }
        if member != 0 {
            of = member;
            own = normal_list(resolved_list(CHOSEN_LIST.get()));
        } else {
            own = list;
        }
    }
    WAITING.set(waits);
    ENVIRONMENT.set(environment);
    EXACT.set(before);
    if D_BODY.at(of) == 0 && D_TREE.at(of) == 0 {
        say_definition(d);
        say_types(list);
        fail(b": constant without value");
    }
    function(F_CONSTANT, of, own)
}

fn into_unary(e: usize, to: usize, t: usize) {
    let a = N_A.at(e);
    let from = type_behind(a);
    let operator = N_B.at(e);
    if is_simple(from) {
        let x = value_of(a, 0);
        if from == Y_NEVER {
            return;
        }
        if operator == SUB {
            if is_real(t) {
                step(R_NEGATE, form_of(t), to, x, 0, 0);
            } else {
                step(R_SUB, form_of(t), to, number(0), x, 0);
            }
        } else if t == Y_BOOL {
            step(R_XOR, M_1, to, x, number(1), 0);
        } else {
            step(R_INVERT, form_of(t), to, x, 0, 0);
        }
        return;
    }
    let mut name: &[u8] = b"not";
    if operator == SUB {
        name = b"neg";
    }
    let method = member_with_kind(language(name), intern(name), FUNCTION);
    let x = value_of(a, 0);
    call_definition(to, method, list_of(from), new_argument(x, from, 0), t);
}

pub fn operator_step(operator: usize, t: usize) -> usize {
    let mut kind = 0;
    if operator == ADD {
        kind = R_ADD;
    } else if operator == SUB {
        kind = R_SUB;
    } else if operator == MUL {
        kind = R_MUL;
    } else if operator == DIV {
        kind = R_DIV;
    } else if operator == REM {
        kind = R_REM;
    } else if operator == AND {
        return R_AND;
    } else if operator == OR {
        return R_OR;
    } else if operator == XOR {
        return R_XOR;
    } else if operator == SHL {
        return R_SHL;
    } else if operator == SHR {
        kind = R_SHR;
    } else if operator == EQUAL {
        return R_EQUAL;
    } else if operator == NOT_EQUAL {
        return R_DIFFERENT;
    } else if operator == LESS || operator == GREATER {
        kind = R_LESS;
    } else {
        kind = R_LESS_EQUAL;
    }
    if is_signed(t) && kind > R_MUL {
        kind += R_SIGNED;
    }
    kind
}

fn panic_text(s: &[u8]) {
    let list = new_argument(text_operand(intern(s)), refer(Y_STR, 0), 0);
    call_function(0, target_of(language(b"panic"), 0), list, Y_NEVER);
    step(R_NEVER, 0, 0, 0, 0, 0);
}

// Numbers: what the processor does by itself
fn compute_numbers(operator: usize, to: usize, t: usize, x: usize, y: usize, other: usize) {
    if operator == DIV || operator == REM {
        if !is_real(t) {
            check_division(operator, t, x, y);
        }
    }
    let form = form_of(t);
    if operator == GREATER || operator == GREATER_EQUAL {
        step(operator_step(operator, t), form, to, y, x, 0);
        return;
    }
    let mut right = y;
    if operator == SHL || operator == SHR {
        // the distance has a type of its own, only its low bits count
        right = masked_distance(y, other, 8 * size_of(t));
    }
    step(operator_step(operator, t), form, to, x, right, 0);
}

pub fn masked_distance(y: usize, t: usize, bits: usize) -> usize {
    if operand(y) == X_NUMBER {
        return number(X_LOW.at(y) & (bits - 1));
    }
    let v = variable(new_variable(Y_U32));
    step(R_CONVERT, M_4, v, y, t, Y_U32);
    step(R_AND, M_4, v, v, number(bits - 1), 0);
    v
}

fn check_division(operator: usize, t: usize, x: usize, y: usize) {
    let fixed = operand(y) == X_NUMBER;
    if !(fixed && X_LOW.at(y) | X_HIGH.at(y) != 0) {
        let fine = new_label();
        jump_if(compute_step(R_DIFFERENT, t, y, number(0)), fine);
        if operator == DIV {
            panic_text(b"attempt to divide by zero");
        } else {
            panic_text(b"attempt to calculate the remainder with a divisor of zero");
        }
        put_label(fine);
    }
    if is_signed(t) && !fixed {
        let fine = new_label();
        let bits = 8 * size_of(t);
        let mut least = number(1 << (bits - 1 & 63));
        let mut all = number(greatest(size_of(t)));
        if bits == 128 {
            least = wide_number(0, 1 << 63);
            all = wide_number(!0, !0);
        }
        jump_if(compute_step(R_DIFFERENT, t, y, all), fine);
        jump_if(compute_step(R_DIFFERENT, t, x, least), fine);
        if operator == DIV {
            panic_text(b"attempt to divide with overflow");
        } else {
            panic_text(b"attempt to calculate the remainder with overflow");
        }
        put_label(fine);
    }
}

fn comparison_name(operator: usize) -> usize {
    if operator == EQUAL {
        return intern(b"eq");
    }
    if operator == NOT_EQUAL {
        return intern(b"ne");
    }
    if operator == LESS {
        return intern(b"lt");
    }
    if operator == LESS_EQUAL {
        return intern(b"le");
    }
    if operator == GREATER {
        return intern(b"gt");
    }
    intern(b"ge")
}

fn into_binary(e: usize, to: usize, t: usize) {
    let operator = N_C.at(e);
    let a = N_A.at(e);
    let b = N_B.at(e);
    if operator == AND_AND || operator == OR_OR {
        let end = new_label();
        let v = variable(new_variable(Y_BOOL));
        into(a, v);
        if operator == AND_AND {
            jump_unless(v, end);
        } else {
            jump_if(v, end);
        }
        let mark = HOLDS.get();
        into(b, v);
        end_scope(mark);
        put_label(end);
        move_value(to, v, Y_BOOL);
        return;
    }
    let left = type_behind(a);
    let right = type_behind(b);
    if (is_simple(left) || kind_of(left) == Y_POINTER && !is_wide(first_of(left)) || kind_of(left) == Y_FUNCTION) && is_simple(right) == is_simple(left) {
        let x = value_of(a, b);
        let y = value_of(b, 0);
        if form_of(left) == EMPTY || form_of(right) == EMPTY {
            return;
        }
        place_message(e);
        compute_numbers(operator, to, left, x, y, right);
        return;
    }
    if is_comparison(operator) {
        let x = value_place(a, false);
        let y = value_place(b, false);
        if kind_of(left) == Y_POINTER {
            compare_wide(operator, to, x, y);
            return;
        }
        let of_trait = operator_trait(operator, false);
        let method = member_with_kind(of_trait, comparison_name(operator), FUNCTION);
        let list = new_argument(pointer_to(x, left), refer(left, 0), new_argument(pointer_to(y, right), refer(right, 0), 0));
        call_definition(to, method, list_of_two(left, right), list, Y_BOOL);
        return;
    }
    let of_trait = operator_trait(operator, false);
    let method = D_FIRST.at(of_trait);
    let x = value_of(a, b);
    let y = value_of(b, 0);
    used(x, left);
    let list = new_argument(x, left, new_argument(y, right, 0));
    call_definition(to, first_function(method), list_of_two(left, right), list, t);
}

fn first_function(list: usize) -> usize {
    let mut d = list;
    while definition(d) != FUNCTION {
        d = D_NEXT.at(d);
    }
    d
}

// Pointers with a length or table: the address first
fn compare_wide(operator: usize, to: usize, x: usize, y: usize) {
    let first = compute_step(R_EQUAL, Y_USIZE, x, y);
    if operator == EQUAL || operator == NOT_EQUAL {
        let second = compute_step(R_EQUAL, Y_USIZE, behind_by(x, 8), behind_by(y, 8));
        step(R_AND, M_1, to, first, second, 0);
        if operator == NOT_EQUAL {
            step(R_XOR, M_1, to, to, number(1), 0);
        }
        return;
    }
    let same = new_label();
    let end = new_label();
    let v = variable(new_variable(Y_BOOL));
    jump_if(first, same);
    compute_numbers(operator, v, Y_USIZE, x, y, Y_USIZE);
    jump(end);
    put_label(same);
    compute_numbers(operator, v, Y_USIZE, behind_by(x, 8), behind_by(y, 8), Y_USIZE);
    put_label(end);
    move_value(to, v, Y_BOOL);
}

fn assign(e: usize) {
    let a = N_A.at(e);
    let b = N_B.at(e);
    let operator = N_C.at(e);
    let t = type_behind(a);
    let right = type_behind(b);
    if operator == 0 {
        if node(a) == E_PATH && N_A.at(a) == 0 {
            value_place(b, false); // a place is not used up
            return;
        }
        if form_of(t) != PIECE && !needs_drop(t) && node(a) == E_PATH && N_CHANGE.at(a) == 0 {
            into(b, value_place(a, true));
            return;
        }
        let v = value_of(b, a);
        let x = value_place(a, true);
        used(v, t);
        drop_before(x, t);
        move_value(x, v, t);
        again(x, t);
        return;
    }
    if is_simple(t) && is_simple(right) {
        // the right side first, but not for a type that only this use of the function makes a number
        let mut x = 0;
        if N_INFO.at(e) == 0 {
            x = value_place(a, true);
        }
        let y = value_of(b, a);
        if x == 0 {
            x = value_place(a, true);
        }
        if form_of(right) != EMPTY {
            compute_numbers(operator, x, t, x, y, right);
        }
        return;
    }
    let x = value_place(a, true);
    let of_trait = operator_trait(operator, true);
    let own = pointer_to(x, t);
    let y = value_of(b, 0);
    let list = new_argument(own, refer(t, 1), new_argument(y, right, 0));
    call_definition(0, first_function(D_FIRST.at(of_trait)), list_of_two(t, right), list, unit());
}

fn into_cast(e: usize, to: usize, t: usize) {
    let a = N_A.at(e);
    let from = type_behind(a);
    let k = kind_of(from);
    if k == Y_ITEM || k == Y_CLOSURE {
        move_value(to, function_operand(function_pointer_of(from)), Y_USIZE);
        return;
    }
    if from == t || from == Y_NEVER {
        into(a, to);
        return;
    }
    if k == Y_DEFINED && definition(first_of(from)) == ENUM {
        if node(a) == E_PATH && N_C.at(N_INFO.at(a)) == A_DEFINITION && definition(N_A.at(N_INFO.at(a))) == VARIANT {
            // the numbers of the same enum may need this one, before its size is known
            step(R_CONVERT, form_of(t), to, number(variant_number(N_A.at(N_INFO.at(a)))), discriminant_type(from), t);
            return;
        }
        let x = value_place(a, false);
        let n = discriminant(x, from);
        step(R_CONVERT, form_of(t), to, n, discriminant_type(from), t);
        return;
    }
    let x = value_of(a, 0);
    if k == Y_REFER && kind_of(first_of(from)) == Y_ARRAY || k == Y_REFER || k == Y_POINTER || k == Y_FUNCTION {
        if kind_of(t) == Y_POINTER && is_wide(first_of(t)) {
            move_value(to, x, t);
        } else if size_of(t) == 8 {
            move_value(to, x, Y_USIZE);
        } else {
            step(R_CONVERT, form_of(t), to, x, Y_USIZE, t);
        }
        return;
    }
    let mut target = t;
    if kind_of(t) == Y_POINTER {
        target = Y_USIZE;
    }
    step(R_CONVERT, form_of(target), to, x, from, target);
}

// ------ Calls

fn arguments_of(list: usize) -> usize {
    // all values first
    let mark = OPERAND_TOP.get();
    let mut e = list;
    while e != 0 {
        let x = value_of(e, N_NEXT.at(e));
        OPERAND_STACK.put(OPERAND_TOP.next(), x);
        e = N_NEXT.at(e);
    }
    let mut arguments = 0;
    let mut i = mark;
    e = list;
    while e != 0 {
        let x = OPERAND_STACK.at(i);
        let t = type_behind(e);
        used(x, t);
        arguments = argument_behind(arguments, x, t);
        i += 1;
        e = N_NEXT.at(e);
    }
    OPERAND_TOP.set(mark);
    arguments
}

static OPERAND_STACK: Table<1000000> = Table::new();
static OPERAND_TOP: Number = Number::new();

// Whether one of the arguments never ends. Then they are worked out here and the call is left out
fn never_called(list: usize) -> bool {
    let mut last = list;
    while last != 0 && type_behind(last) != Y_NEVER {
        last = N_NEXT.at(last);
    }
    if last == 0 {
        return false;
    }
    let mut e = list;
    while e != N_NEXT.at(last) {
        value_of(e, N_NEXT.at(e));
        e = N_NEXT.at(e);
    }
    true
}

fn into_call(e: usize, to: usize, t: usize) {
    let f = N_A.at(e);
    if never_called(N_B.at(e)) {
        return;
    }
    let ft = type_behind(f);
    let k = kind_of(ft);
    if N_D.at(e) != 0 {
        call_by_trait(e, to, t);
        return;
    }
    if k == Y_ITEM {
        if node(f) != E_PATH {
            into(f, variable(new_variable(ft)));
        }
        let d = first_of(ft);
        if definition(d) != FUNCTION {
            into_parts(N_B.at(e), to, t, d);
            return;
        }
        let arguments = arguments_of(N_B.at(e));
        place_message(e);
        call_definition(to, d, second_of(ft), arguments, t);
        return;
    }
    if k == Y_FUNCTION {
        let x = value_of(f, N_B.at(e));
        let arguments = arguments_of(N_B.at(e));
        call_pointer(to, ft, x, arguments, t);
        return;
    }
    let x = value_place(f, true);
    let arguments = arguments_of(N_B.at(e));
    call_value(to, ft, x, arguments, t);
    if takes_itself(first_of(ft)) {
        gone(x, ft);
    }
}

// A call through Fn, FnMut or FnOnce of something generic
fn call_by_trait(e: usize, to: usize, t: usize) {
    let f = N_A.at(e);
    let of_trait = N_D.at(e);
    let own = value_of(f, N_B.at(e));
    let own_type = type_behind(f);
    let once = of_trait == language(b"fn_once");
    let mut callee = own_type;
    if !once {
        callee = first_of(own_type);
    }
    let arguments = arguments_of(N_B.at(e));
    used(own, own_type);
    if is_callable(callee) {
        let mut x = own;
        if !once {
            x = pointed_by(own, callee);
        }
        call_value(to, callee, x, arguments, t);
        if once && !(kind_of(callee) == Y_CLOSURE && takes_itself(first_of(callee))) {
            drop_at(x, callee);
        }
        return;
    }
    let m = mark_list();
    let mut a = arguments;
    while a != 0 {
        push(ARG_TYPE.at(a));
        a = ARG_NEXT.at(a);
    }
    let inputs = tuple(new_list(m));
    let x = variable(new_variable(inputs));
    a = arguments;
    let mut i = 0;
    while a != 0 {
        move_value(behind_by(x, field_place(inputs, 0, i)), ARG_OPERAND.at(a), ARG_TYPE.at(a));
        i += 1;
        a = ARG_NEXT.at(a);
    }
    let list = new_argument(own, own_type, new_argument(x, inputs, 0));
    call_definition(to, first_function(D_FIRST.at(of_trait)), list_of_two(callee, inputs), list, t);
}

// ------ Values with parts

fn into_parts(list: usize, to: usize, t: usize, d: usize) {
    let mut variant = 0;
    if definition(d) == VARIANT {
        variant = d;
    }
    let mark = OPERAND_TOP.get();
    let mut e = list;
    let mut i = 0;
    while e != 0 {
        let of = type_behind(e);
        let place = part_place(to, t, variant, i);
        if needs_drop(of) && any_leaves(N_NEXT.at(e)) {
            let x = value_of(e, N_NEXT.at(e));
            OPERAND_STACK.put(OPERAND_TOP.next(), x);
            OPERAND_STACK.put(OPERAND_TOP.next(), place);
        } else {
            into(e, place);
        }
        i += 1;
        e = N_NEXT.at(e);
    }
    let mut n = mark;
    while n < OPERAND_TOP.get() {
        let x = OPERAND_STACK.at(n);
        let of = VAR_TYPE.at(X_OF.at(x));
        used(x, of);
        move_value(OPERAND_STACK.at(n + 1), x, of);
        n += 2;
    }
    OPERAND_TOP.set(mark);
    if variant != 0 {
        set_variant(to, t, variant);
    }
}

fn part_place(to: usize, t: usize, variant: usize, i: usize) -> usize {
    if kind_of(t) == Y_ARRAY {
        return behind_by(to, i * size_of(first_of(t)));
    }
    field_at(to, field_place(t, variant, i), list_at(field_types(t, variant), i), t)
}

fn into_fields(list: usize, to: usize, t: usize) {
    into_parts(list, to, t, 0);
}

fn into_struct(e: usize, to: usize, t: usize) {
    let u = N_INFO.at(e);
    let d = N_A.at(u);
    let mut variant = 0;
    if definition(d) == VARIANT {
        variant = d;
    }
    let is_union = definition(d) == UNION;
    let mark = OPERAND_TOP.get();
    let mut one = N_B.at(e);
    while one != 0 {
        let part = N_B.at(one);
        let mut place = to;
        if !is_union {
            place = behind_by(to, field_place(t, variant, N_INFO.at(one) - 1));
        }
        let of = type_behind(part);
        if needs_drop(of) && (any_leaves(N_NEXT.at(one)) || leaves(N_C.at(e))) {
            let x = value_of(part, N_NEXT.at(one));
            OPERAND_STACK.put(OPERAND_TOP.next(), x);
            OPERAND_STACK.put(OPERAND_TOP.next(), place);
        } else {
            into(part, place);
        }
        one = N_NEXT.at(one);
    }
    if N_C.at(e) != 0 {
        let base = value_place(N_C.at(e), false);
        let types = field_types(t, 0);
        for i in 0..list_count(types) {
            let mut given = false;
            one = N_B.at(e);
            while one != 0 {
                given = given || N_INFO.at(one) == i + 1;
                one = N_NEXT.at(one);
            }
            if !given {
                let at = field_place(t, 0, i);
                take_value(behind_by(to, at), behind_by(base, at), list_at(types, i));
            }
        }
    }
    let mut n = mark;
    while n < OPERAND_TOP.get() {
        let x = OPERAND_STACK.at(n);
        let of = VAR_TYPE.at(X_OF.at(x));
        used(x, of);
        move_value(OPERAND_STACK.at(n + 1), x, of);
        n += 2;
    }
    OPERAND_TOP.set(mark);
    if variant != 0 {
        set_variant(to, t, variant);
    }
}

fn into_repeated(e: usize, to: usize, t: usize) {
    let a = N_A.at(e);
    let of = first_of(t);
    let n = array_count(t);
    if n == 0 {
        if node(a) != E_PATH || N_C.at(N_INFO.at(a)) != A_DEFINITION {
            new_place(a, change_count(a));
        }
        return;
    }
    if n == 1 || form_of(of) == EMPTY {
        into(a, to);
        return;
    }
    let x = value_of(a, a);
    if operand(x) == X_NUMBER && (size_of(of) == 1 || X_LOW.at(x) == 0 && X_HIGH.at(x) == 0) {
        step(R_FILL, 0, 0, address(to), x, number(n * size_of(of)));
        return;
    }
    // the value goes to all places one after the other
    let at = new_variable(Y_USIZE);
    move_value(variable(at), address(to), Y_USIZE);
    let end = compute_step(R_ADD, Y_USIZE, variable(at), number(n * size_of(of)));
    let again = new_label();
    put_label(again);
    move_value(new_operand(X_MEMORY, at, 0), x, of);
    step(R_ADD, M_8, variable(at), variable(at), number(size_of(of)), 0);
    jump_if(compute_step(R_DIFFERENT, Y_USIZE, variable(at), end), again);
}

fn into_range(e: usize, to: usize, t: usize) {
    let a = N_A.at(e);
    let b = N_B.at(e);
    if a != 0 && b != 0 && N_C.at(e) != 0 {
        // RangeInclusive::new
        let of = type_behind(a);
        let x = value_of(a, b);
        let y = value_of(b, 0);
        used(x, of);
        let list = new_argument(x, of, new_argument(y, of, 0));
        call_definition(to, language(b"range_inclusive_new"), second_of(t), list, t);
        return;
    }
    let mut i = 0;
    if a != 0 {
        into(a, behind_by(to, field_place(t, 0, 0)));
        i = 1;
    }
    if b != 0 {
        into(b, behind_by(to, field_place(t, 0, i)));
    }
}

fn into_box(e: usize, to: usize, t: usize) {
    let inner = list_at(second_of(t), 0);
    let p = new_variable(Y_USIZE);
    let list = new_argument(number(size_of(inner)), Y_USIZE, new_argument(number(align_of(inner)), Y_USIZE, 0));
    call_definition(variable(p), language(b"exchange_malloc"), 0, list, Y_USIZE);
    into(N_A.at(e), new_operand(X_MEMORY, p, 0));
    move_value(behind_by(to, field_place(t, 0, 0)), variable(p), Y_USIZE);
}

// &[T; 3] to &[T], Box<T> to Box<dyn Trait>
fn unsize(to: usize, t: usize, x: usize, from: usize) {
    let k = kind_of(from);
    if k == Y_REFER || k == Y_POINTER || k == Y_FUNCTION {
        let a = first_of(from);
        let b = first_of(t);
        if k == Y_FUNCTION {
            move_value(to, x, t);
            return;
        }
        if is_wide(a) {
            let mut up = 0;
            if kind_of(open_end(a)) == Y_OBJECT {
                up = way_up(open_end(a), open_end(b));
            }
            if up == 0 {
                move_value(to, x, t);
            } else {
                let from_table = kept(behind_by(x, 8), Y_USIZE);
                move_value(to, x, Y_USIZE);
                move_value(behind_by(to, 8), new_operand(X_MEMORY, X_OF.at(from_table), minus(8 * up)), Y_USIZE);
            }
            return;
        }
        move_value(to, x, Y_USIZE);
        move_value(behind_by(to, 8), length_for(a, b), Y_USIZE);
        return;
    }
    if k == Y_LIMITED {
        unsize(to, first_of(t), x, first_of(from));
        return;
    }
    // a struct around the pointer
    let one = field_types(from, 0);
    let other = field_types(t, 0);
    for i in 0..list_count(one) {
        let a = list_at(one, i);
        let b = list_at(other, i);
        let target = behind_by(to, field_place(t, 0, i));
        let source = behind_by(x, field_place(from, 0, i));
        if a == b {
            move_value(target, source, a);
        } else if size_of(a) > 0 {
            unsize(target, b, source, a);
        }
    }
}

fn length_for(from: usize, to: usize) -> usize {
    if kind_of(from) == Y_ARRAY && kind_of(to) == Y_SLICE {
        return number(array_count(from));
    }
    if kind_of(to) == Y_OBJECT {
        return address(new_operand(X_DATA, 0, method_table(from, to)));
    }
    length_for(last_field_type(from), last_field_type(to))
}

fn into_closure(e: usize, to: usize, t: usize) {
    let d = N_INFO.at(e);
    let mut c = captures_of(d);
    let mut i = 0;
    let types = field_types(t, 0);
    if is_generator(t) {
        move_value(to, number(0), Y_USIZE);
    }
    while c != 0 {
        let l = N_A.at(c);
        let mut x = 0;
        if is_outside(l) {
            x = held_place(l, N_C.at(c));
        } else {
            x = along_path(local_place(l), of_type(LO_TYPE.at(l)), N_C.at(c), 0);
        }
        let place = behind_by(to, field_place(t, 0, i));
        if holds_itself(c) {
            take_value(place, x, list_at(types, i));
        } else {
            move_value(place, pointer_to(x, first_of(list_at(types, i))), list_at(types, i));
        }
        i += 1;
        c = N_NEXT.at(c);
    }
}

// ------ Blocks

// Marks what has to live as long as the variable: let x = &f(), S { a: &f() }. Returns how many there are
fn mark_long(e: usize) -> usize {
    let k = node(e);
    if k == E_REFER {
        return mark_borrowed(N_A.at(e)) + mark_long(N_A.at(e));
    }
    if k == E_CAST {
        return mark_long(N_A.at(e));
    }
    if k == E_TUPLE || k == E_ARRAY {
        let mut n = 0;
        let mut one = N_A.at(e);
        while one != 0 {
            n += mark_long(one);
            one = N_NEXT.at(one);
        }
        return n;
    }
    if k == E_STRUCT {
        let mut n = 0;
        let mut one = N_B.at(e);
        while one != 0 {
            n += mark_long(N_B.at(one));
            one = N_NEXT.at(one);
        }
        return n;
    }
    if k == E_BLOCK && N_A.at(e) != 0 {
        let mut s = N_A.at(e);
        while N_NEXT.at(s) != 0 {
            s = N_NEXT.at(s);
        }
        if node(s) == S_VALUE {
            return mark_supers(e, 2) + mark_long(N_A.at(s));
        }
    }
    if k == E_IF {
        let mut n = mark_long(N_B.at(e));
        if N_C.at(e) != 0 {
            n += mark_long(N_C.at(e));
        }
        return n;
    }
    if k == E_MATCH {
        let mut n = 0;
        let mut arm = N_B.at(e);
        while arm != 0 {
            n += mark_long(N_C.at(arm));
            arm = N_NEXT.at(arm);
        }
        return n;
    }
    if k == E_CALL && node(N_A.at(e)) == E_PATH && is_constructor(N_INFO.at(N_A.at(e))) {
        // Some(&value)
        let mut n = 0;
        let mut one = N_B.at(e);
        while one != 0 {
            n += mark_long(one);
            one = N_NEXT.at(one);
        }
        return n;
    }
    0
}

fn is_constructor(u: usize) -> bool {
    if N_C.at(u) != A_DEFINITION {
        return false;
    }
    let k = definition(N_A.at(u));
    k == VARIANT || k == STRUCT
}

// The super lets of a block and what they borrow. way: 1 they live as long as the expression around the block, 2 as a variable around it
fn mark_supers(e: usize, way: usize) -> usize {
    let mut n = 0;
    let mut s = N_A.at(e);
    while s != 0 {
        if node(s) == S_LET && N_D.at(s) == SUPER_LET && N_LONG.at(s) as usize <= way {
            N_LONG.put(s, way as u8);
            n += 1 + mark_long(N_C.at(s));
        }
        s = N_NEXT.at(s);
    }
    n
}

fn mark_borrowed(e: usize) -> usize {
    let k = node(e);
    N_LONG.put(e, 1);
    if k == E_FIELD || k == E_INDEX || k == E_UNARY && N_B.at(e) == MUL {
        return 1 + mark_borrowed(N_A.at(e));
    }
    1
}

fn into_block(e: usize, to: usize) {
    let long_before = LONG_NEXT.get();
    let supers = mark_supers(e, 1);
    if supers != 0 {
        LONG_NEXT.set(HOLDS.get());
        reserve_holds(supers);
    }
    let mark = HOLDS.get();
    let labelled = N_B.at(e) != 0;
    let end = new_label();
    let is_try = N_C.at(e) == W_TRY;
    if labelled || is_try {
        enter_out(e, end, 0, to);
    }
    let before = TRY_BLOCK.get();
    if is_try {
        TRY_BLOCK.set(OUTS.get());
    }
    let mut s = N_A.at(e);
    let mut rest = 0;
    let mut has_value = false;
    while s != 0 {
        let k = node(s);
        if k == S_MACRO {
            // nothing happens
        } else if k == S_LET {
            lower_let(s);
        } else if k == S_VALUE && N_NEXT.at(s) == 0 {
            if supers != 0 {
                LONG_NEXT.set(long_before);
            }
            rest = HOLDS.get();
            has_value = true;
            if is_try {
                let of = type_behind(N_A.at(s));
                let v = value_of(N_A.at(s), 0);
                into_output(e, v, of, to);
            } else {
                into(N_A.at(s), to);
            }
            if NEW_ENDS.get() != 0 {
                end_scope(rest);
            }
        } else {
            let a = N_A.at(s);
            let own = HOLDS.get();
            if is_place_after(a, change_count(a)) && copies(type_behind(a)) {
                value_place(a, false);
            } else {
                new_place(a, change_count(a));
            }
            end_scope(own);
        }
        s = N_NEXT.at(s);
    }
    if is_try && !has_value {
        into_output(e, variable(new_variable(unit())), unit(), to);
    }
    if has_value {
        end_middle(mark, rest);
    } else {
        end_scope(mark);
    }
    if labelled || is_try {
        put_label(end);
        leave_out();
    }
    TRY_BLOCK.set(before);
}

static TRY_BLOCK: Number = Number::new(); // place of the innermost try block among the ways out, + 1

fn into_output(e: usize, v: usize, of: usize, to: usize) {
    // Try::from_output
    let t = type_at(e);
    let method = language(b"from_output");
    call_definition(to, method, list_of(t), new_argument(v, of, 0), t);
}

// let without a value: only the variables
fn declare(p: usize) {
    let k = node(p);
    if k == P_BIND {
        let v = new_variable(of_type(LO_TYPE.at(N_INFO.at(p))));
        put_local(N_INFO.at(p), variable(v));
        hold_empty(v);
    }
    let mut one = 0;
    if k == P_TUPLE || k == P_SLICE {
        one = N_A.at(p);
    } else if k == P_CALL || k == P_STRUCT {
        one = N_B.at(p);
    } else if k == P_FIELD {
        one = N_B.at(p);
    }
    while one != 0 {
        declare(one);
        one = N_NEXT.at(one);
    }
}

fn lower_let(s: usize) {
    let p = N_A.at(s);
    let e = N_C.at(s);
    let t = type_at(s);
    let mark = BOUND.get();
    if e == 0 {
        declare(p);
        return;
    }
    let before = LONG_NEXT.get();
    if N_D.at(s) == SUPER_LET {
        lower_super_let(s, t);
        return;
    }
    let mut long = mark_long(e);
    let simple = node(p) == P_BIND && N_C.at(p) == 0 && N_B.at(p) == 0;
    let own_place = is_place_after(e, change_count(e));
    if !simple && !own_place && binds_reference(p) {
        N_LONG.put(e, 1);
        long += 1;
    }
    LONG_NEXT.set(HOLDS.get());
    reserve_holds(long);
    let own = HOLDS.get();
    if simple {
        let v = new_variable(t);
        into(e, variable(v));
        put_local(N_INFO.at(p), variable(v));
        add_bound(v);
    } else {
        let x = value_place(e, needs_mutable(p));
        let of = type_behind(e);
        if N_D.at(s) != 0 {
            let fits = new_label();
            let other = new_label();
            test(p, x, of, other);
            jump(fits);
            put_label(other);
            into_without_held(N_D.at(s), own);
            put_label(fits);
        }
        bind(p, x, of);
    }
    end_scope(own);
    LONG_NEXT.set(before);
    hold_bound(mark);
}

fn lower_super_let(s: usize, t: usize) {
    let p = N_A.at(s);
    let place = LONG_NEXT.next();
    let own = HOLDS.get();
    let v = new_variable(t);
    into(N_C.at(s), variable(v));
    full(v);
    put_local(N_INFO.at(p), variable(v));
    hold_at(place, v);
    end_scope(own);
}

// The block behind else: what the statement has held so far ends before it
fn into_without_held(e: usize, own: usize) {
    let end = HOLDS.get();
    drop_to(own);
    hide_held(own);
    into(e, variable(new_variable(unit())));
    show_held(own, end);
}

const MAX_BOUND: usize = 1000000;
static BOUND: Number = Number::new();
static BOUND_AT: Table<MAX_BOUND> = Table::new();

pub fn add_bound(v: usize) {
    BOUND_AT.put(BOUND.next(), v);
}

pub fn bound_count() -> usize {
    BOUND.get()
}

pub fn forget_bound(mark: usize) {
    BOUND.set(mark);
}

// The variable for a local of this function, 0 if it has none yet
pub fn own_local(l: usize) -> usize {
    if LOCAL_FUN.at(l) != FUN.get() || operand(LOCAL_PLACE.at(l)) != X_VARIABLE {
        return 0;
    }
    X_OF.at(LOCAL_PLACE.at(l))
}

fn hold_bound(mark: usize) {
    for i in mark..BOUND.get() {
        full(BOUND_AT.at(i));
        hold(BOUND_AT.at(i));
    }
    BOUND.set(mark);
}

// A part of a program that is run or not: what it holds ends with it
fn into_part(e: usize, to: usize) {
    let mark = HOLDS.get();
    into(e, to);
    end_scope(mark);
}

// Goes to a label if the condition is false. The variables of if let are held afterwards
fn condition(e: usize, other: usize) {
    condition_since(e, other, HOLDS.get(), NEW_ENDS.get() != 0 || node(e) == E_BINARY)
}

fn has_let(e: usize) -> bool {
    node(e) == E_LET || node(e) == E_BINARY && N_C.at(e) == AND_AND && (has_let(N_A.at(e)) || has_let(N_B.at(e)))
}

// ends: what is held since start is dropped before the label, else it is still held there
fn condition_since(e: usize, other: usize, start: usize, ends: bool) {
    if node(e) == E_LET {
        let of = N_B.at(e);
        let p = N_A.at(e);
        let x = value_place(of, needs_mutable(p));
        let t = type_behind(of);
        if ends && HOLDS.get() != start {
            let fits = new_label();
            let not = new_label();
            test(p, x, t, not);
            jump(fits);
            put_label(not);
            drop_to(start);
            jump(other);
            put_label(fits);
        } else {
            test(p, x, t, other);
        }
        CONDITION_HOLDS.set(HOLDS.get());
        if ends {
            CONDITION_HOLDS.set(start);
        }
        let mark = BOUND.get();
        bind(p, x, t);
        hold_bound(mark);
        return;
    }
    if node(e) == E_BINARY && N_C.at(e) == AND_AND && N_CHANGE.at(e) == 0 {
        condition_since(N_A.at(e), other, start, ends);
        condition_since(N_B.at(e), other, start, ends);
        return;
    }
    let mark = HOLDS.get();
    let x = value_of(e, 0);
    let mut v = x;
    if HOLDS.get() != mark {
        v = kept(x, Y_BOOL);
    }
    end_scope(mark);
    CONDITION_HOLDS.set(start);
    if type_behind(e) != Y_NEVER {
        if mark != start {
            let holds = new_label();
            jump_if(v, holds);
            drop_to(start);
            jump(other);
            put_label(holds);
        } else {
            jump_unless(v, other);
        }
    }
}

static CONDITION_HOLDS: Number = Number::new(); // what is held when the condition is false

fn into_if(e: usize, to: usize) {
    let other = new_label();
    let end = new_label();
    condition(N_A.at(e), other);
    let mark = CONDITION_HOLDS.get();
    into_part(N_B.at(e), to);
    end_scope(mark);
    if N_C.at(e) != 0 {
        jump(end);
        put_label(other);
        into_part(N_C.at(e), to);
    } else {
        put_label(other);
    }
    put_label(end);
}

fn into_match(e: usize, to: usize) {
    let of = N_A.at(e);
    let t = type_behind(of);
    let mut mutable = false;
    let mut arm = N_B.at(e);
    while arm != 0 {
        mutable = mutable || needs_mutable(N_A.at(arm));
        arm = N_NEXT.at(arm);
    }
    let x = value_place(of, mutable);
    let end = new_label();
    arm = N_B.at(e);
    while arm != 0 {
        let other = new_label();
        let p = N_A.at(arm);
        if N_B.at(arm) != 0 && has_choice(p) {
            into_cases(arm, x, t, to, end);
            arm = N_NEXT.at(arm);
            continue;
        }
        test(p, x, t, other);
        let mark = HOLDS.get();
        let bound = BOUND.get();
        if N_B.at(arm) != 0 {
            // the condition sees the variables before anything is moved
            WITHOUT_MOVES.set(1);
            bind(p, x, t);
            WITHOUT_MOVES.set(0);
            BOUND.set(bound);
            condition(N_B.at(arm), other);
        }
        bind(p, x, t);
        hold_bound(bound);
        into_part(N_C.at(arm), to);
        end_scope(mark);
        jump(end);
        put_label(other);
        arm = N_NEXT.at(arm);
    }
    step(R_NEVER, 0, 0, 0, 0, 0);
    put_label(end);
}

// a | b if c: when c is false for a, b is still to be tried, also inside of a pattern
fn into_cases(arm: usize, x: usize, t: usize, to: usize, end: usize) {
    let bound = BOUND.get();
    let mark = HOLDS.get();
    let fits = new_label();
    let other = new_label();
    let p = N_A.at(arm);
    let mut goes_on = first_choice(p);
    while goes_on {
        let next = new_label();
        test(p, x, t, next);
        WITHOUT_MOVES.set(1);
        bind(p, x, t);
        WITHOUT_MOVES.set(0);
        BOUND.set(bound);
        condition(N_B.at(arm), next);
        if has_let(N_B.at(arm)) {
            // the variables of the condition differ: the arm once more for each case
            bind(p, x, t);
            hold_bound(bound);
            into_part(N_C.at(arm), to);
            end_scope(mark);
            jump(end);
            put_label(next);
            goes_on = next_choice(p);
            continue;
        }
        end_scope(CONDITION_HOLDS.get());
        bind(p, x, t);
        goes_on = next_choice(p);
        if goes_on {
            BOUND.set(bound);
        }
        jump(fits);
        put_label(next);
    }
    jump(other);
    put_label(fits);
    if has_let(N_B.at(arm)) {
        step(R_NEVER, 0, 0, 0, 0, 0);
        put_label(other);
        return;
    }
    hold_bound(bound);
    into_part(N_C.at(arm), to);
    end_scope(mark);
    jump(end);
    put_label(other);
}

pub static WITHOUT_MOVES: Number = Number::new();

fn into_loop(e: usize, to: usize) {
    let again = new_label();
    let end = new_label();
    enter_out(e, end, again, to);
    put_label(again);
    let mark = HOLDS.get();
    if node(e) == E_LOOP {
        into(N_A.at(e), variable(new_variable(unit())));
        end_scope(mark);
        jump(again);
    } else {
        let other = new_label();
        condition(N_A.at(e), other);
        let failed = CONDITION_HOLDS.get();
        into(N_B.at(e), variable(new_variable(unit())));
        end_scope(failed);
        drop_to(mark);
        jump(again);
        put_label(other);
        end_scope(mark);
    }
    put_label(end);
    leave_out();
}

fn into_for(e: usize) {
    let u = N_INFO.at(e);
    let l = list_in(N_B.at(u));
    let of = list_at(l, 0);
    let iter = list_at(l, 1);
    let first = HOLDS.get();
    let x = value_of(N_B.at(e), 0);
    let it = new_variable(iter);
    call_definition(variable(it), language(b"into_iter"), list_of(of), new_argument(x, of, 0), iter);
    full(it);
    hold(it);
    let again = new_label();
    let end = new_label();
    enter_out(e, end, again, 0);
    put_label(again);
    let mark = HOLDS.get();
    let method = language(b"next");
    let option = exact(put_in(list_at(signature_of(method), 1), list_of(iter)));
    let next = new_variable(option);
    call_definition(variable(next), method, list_of(iter), new_argument(address(variable(it)), refer(iter, 1), 0), option);
    let some = D_NEXT.at(D_FIRST.at(first_of(option)));
    jump_unless(is_variant(variable(next), option, some), end);
    full(next);
    hold(next);
    let p = N_A.at(e);
    let place = behind_by(variable(next), field_place(option, some, 0));
    let bound = BOUND.get();
    bind(p, place, list_at(second_of(option), 0));
    hold_bound(bound);
    into(N_C.at(e), variable(new_variable(unit())));
    end_scope(mark);
    jump(again);
    put_label(end);
    leave_out();
    end_scope(first);
}

fn into_try(e: usize, to: usize, t: usize) {
    let a = N_A.at(e);
    let from = type_behind(a);
    let x = value_of(a, 0);
    let l = list_in(N_B.at(N_INFO.at(e)));
    if N_B.at(e) == 1 {
        leave_with(language(b"from_yeet"), l, new_argument(x, from, 0));
        return;
    }
    let branch = language(b"branch");
    let flow = exact(put_in(list_at(signature_of(branch), 1), list_of(from)));
    let v = new_variable(flow);
    call_definition(variable(v), branch, list_of(from), new_argument(x, from, 0), flow);
    let mut goes_on = D_FIRST.at(first_of(flow));
    let mut stops = D_NEXT.at(goes_on);
    if !is_name(D_NAME.at(goes_on), b"Continue") {
        stops = goes_on;
        goes_on = D_NEXT.at(goes_on);
    }
    let fine = new_label();
    jump_if(is_variant(variable(v), flow, goes_on), fine);
    let own = behind_by(variable(v), field_place(flow, stops, 0));
    leave_with(language(b"from_residual"), l, new_argument(own, list_at(l, 1), 0));
    put_label(fine);
    move_value(to, behind_by(variable(v), field_place(flow, goes_on, 0)), t);
}

// Out of the try block or the function with the result of a method
fn leave_with(method: usize, l: usize, list: usize) {
    let result = list_at(l, 0);
    if TRY_BLOCK.get() != 0 && OUT_FUN.at(TRY_BLOCK.get() - 1) == FUN.get() {
        let o = TRY_BLOCK.get() - 1;
        call_definition(OUT_PLACE.at(o), method, l, list, result);
        drop_to(OUT_HOLDS.at(o));
        jump(OUT_BREAK.at(o));
    } else {
        call_definition(result_place(), method, l, list, result);
        drop_to(FLOOR.get());
        step(R_RETURN, 0, 0, 0, 0, 0);
    }
}

// ------ Whole functions

fn lower_inputs(first: usize, skip: usize) {
    let mut a = first;
    let mut i = skip;
    while a != 0 {
        let x = input(i);
        let v = X_OF.at(x);
        let p = N_A.at(a);
        if node(p) == P_BIND && N_C.at(p) == 0 && N_B.at(p) == 0 {
            put_local(N_INFO.at(p), x);
            full(v);
            hold(v);
        } else {
            full(v);
            hold(v);
            let bound = BOUND.get();
            bind(p, x, VAR_TYPE.at(v));
            hold_bound(bound);
        }
        i += 1;
        a = N_NEXT.at(a);
    }
}

static NEW_ENDS: Number = Number::new(); // 1: values end as in edition 2024

fn set_ends(d: usize) {
    NEW_ENDS.set(0);
    if C_EDITION.at(D_CRATE.at(d)) >= 2024 {
        NEW_ENDS.set(1);
    }
}

pub fn lower_function(f: usize) {
    let k = FUN_KIND.at(f) as usize;
    let of = FUN_OF.at(f);
    let list = FUN_LIST.at(f);
    keep(LIST.get());
    keep(CLOSURE_AT_WORK.get());
    keep(CLOSURE_TYPE.get());
    keep(CLOSURE_PLACE.get());
    keep(TRY_BLOCK.get());
    keep(LONG_NEXT.get());
    keep(MESSAGE_PLACE.get());
    keep(PANIC_PLACE.get());
    keep(WITHOUT_MOVES.get());
    keep(CONDITION_HOLDS.get());
    keep(NEW_ENDS.get());
    WITHOUT_MOVES.set(0);
    LIST.set(list);
    CLOSURE_AT_WORK.set(0);
    TRY_BLOCK.set(0);
    let mut work = of;
    if k == F_EXPRESSION {
        // the expression belongs to the function that is at work already
        let t = type_at(of);
        new_inputs(list_of(t));
        let long = mark_long(of);
        LONG_NEXT.set(HOLDS.get());
        reserve_holds(long);
        into_after(of, 0, result_place());
        step(R_RETURN, 0, 0, 0, 0, 0);
        finish_drops();
    } else if k == F_CONSTANT {
        set_ends(of);
        work = work_on(of);
        check_body(of);
        let t = of_type(type_of(of));
        new_inputs(list_of(t));
        let tree = D_TREE.at(of);
        let long = mark_long(tree);
        LONG_NEXT.set(HOLDS.get());
        reserve_holds(long);
        let mark = HOLDS.get();
        into(tree, result_place());
        end_scope(mark);
        finish_function();
        work_on(work);
    } else if k == F_CLOSURE {
        set_ends(body_owner(of));
        work = work_on(body_owner(of));
        check_body(body_owner(of));
        let t = new_type(Y_CLOSURE, of, list, 0);
        let e = closure_node(of);
        let l = closure_types(t);
        let m = mark_list();
        push(pointer(t, 1));
        push_list(l);
        new_inputs(new_list(m));
        CLOSURE_AT_WORK.set(of);
        CLOSURE_TYPE.set(t);
        let mut x = pointed_by(input(0), t);
        if takes_itself(of) {
            let v = new_variable(t);
            move_value(variable(v), x, t);
            full(v);
            hold(v);
            x = variable(v);
        }
        CLOSURE_PLACE.set(x);
        lower_inputs(N_A.at(e), 1);
        into(N_C.at(e), result_place());
        end_scope(FLOOR.get());
        finish_function();
        work_on(work);
    } else if k == F_RESUME {
        let d = first_of(of);
        LIST.set(second_of(of));
        set_ends(body_owner(d));
        work = work_on(body_owner(d));
        check_body(body_owner(d));
        new_inputs(signature_types(f));
        let held = tuple(field_types(of, 0));
        let v = new_variable(held);
        CLOSURE_AT_WORK.set(d);
        CLOSURE_TYPE.set(held);
        CLOSURE_PLACE.set(variable(v));
        full(v);
        hold(v);
        leave_if_unwanted();
        into(N_C.at(closure_node(d)), return_place());
        end_scope(FLOOR.get());
        leave_function();
        finish_drops();
        make_state(v);
        keep_state(of, v);
        work_on(work);
    } else {
        set_ends(of);
        work = work_on(of);
        check_body(of);
        new_inputs(signature_types(f));
        if wants_place(f) {
            let v = new_variable(Y_USIZE);
            FUN_PLACE.put(f, v);
            FUN_INPUTS.put(f, argument_behind(FUN_INPUTS.at(f), variable(v), Y_USIZE));
        }
        lower_inputs(N_A.at(D_NODE.at(of)), 0);
        into(D_TREE.at(of), result_place());
        end_scope(FLOOR.get());
        finish_function();
        work_on(work);
    }
    NEW_ENDS.set(take_kept());
    CONDITION_HOLDS.set(take_kept());
    WITHOUT_MOVES.set(take_kept());
    PANIC_PLACE.set(take_kept());
    MESSAGE_PLACE.set(take_kept());
    LONG_NEXT.set(take_kept());
    TRY_BLOCK.set(take_kept());
    CLOSURE_PLACE.set(take_kept());
    CLOSURE_TYPE.set(take_kept());
    CLOSURE_AT_WORK.set(take_kept());
    LIST.set(take_kept());
}
