// Which variables a closure takes along, and how
use crate::*;

const READ: usize = 1; // by reference
const WRITE: usize = 2; // by mutable reference
const MOVE: usize = 3;
const COPY: usize = 4; // the reference in this place itself, because only what it shows is used

static CL_CAPTURES: Table<MAX_DEFINITIONS> = Table::new(); // list of nodes: variable, way, path, expression, and in N_INFO how many of its changes belong to the place
static CL_ONCE: Bytes<MAX_DEFINITIONS> = Bytes::new(); // 1: a call uses up what the closure holds
static CL_READY: Bytes<MAX_DEFINITIONS> = Bytes::new();
static CAPTURES_AT_WORK: Number = Number::new(); // closure
const CAPTURE: usize = 122;

pub fn takes_itself(d: usize) -> bool {
    CL_ONCE.at(d) != 0
}

pub fn captures_of(d: usize) -> usize {
    CL_CAPTURES.at(d)
}

// Whether a closure holds the thing itself and not its address
pub fn holds_itself(c: usize) -> bool {
    N_B.at(c) >= MOVE
}

// Type of the i-th thing that a closure holds
pub fn capture_type(c: usize) -> usize {
    let mut t = LO_TYPE.at(N_A.at(c));
    if N_C.at(c) != 0 {
        t = open_type_after(N_D.at(c), N_INFO.at(c));
    }
    if holds_itself(c) {
        return t;
    }
    refer(t, N_B.at(c) - 1)
}

pub fn captures_have(t: usize, of_trait: usize) -> usize {
    let d = first_of(t);
    if CL_READY.at(d) == 0 {
        return UNCLEAR;
    }
    let mut c = CL_CAPTURES.at(d);
    while c != 0 {
        if holds_for(normalize(put_in(resolved(capture_type(c)), second_of(t))), of_trait) == NOTHING {
            return NOTHING;
        }
        c = N_NEXT.at(c);
    }
    BY_LANGUAGE
}

pub fn owned_inside(l: usize, closure: usize) -> bool {
    let mut d = LO_OWNER.at(l);
    while definition(d) == CLOSURE {
        if d == closure {
            return true;
        }
        d = D_INDEX.at(d);
    }
    false
}

// ------ Paths: since edition 2021 a closure takes only the part a.b.c that it uses, not all of a, and *a instead of a pointer a

pub static CHAIN_LOCAL: Number = Number::new();
pub static CHAIN_PATH: Number = Number::new(); // list of field numbers + 1 and PATH_DEREF, 0: the variable itself
pub const PATH_DEREF: usize = 1 << 20;

fn open_type_after(e: usize, n: usize) -> usize {
    if n == 0 {
        return N_TYPE.at(e);
    }
    N_TYPE.at(change_at(e, n - 1))
}

// Whether e behind its first n changes is a variable or a part of one
pub fn is_chain(e: usize, n: usize) -> bool {
    let k = node(e);
    if n == 0 && k == E_PATH {
        let u = N_INFO.at(e);
        if u == 0 || N_C.at(u) != A_LOCAL {
            return false;
        }
        CHAIN_LOCAL.set(N_A.at(u));
        CHAIN_PATH.set(0);
        return true;
    }
    if !go_out(e, n) || !is_chain(OUT_E.get(), OUT_N.get()) {
        return false;
    }
    let mut last = PATH_DEREF;
    if n == 0 && k == E_FIELD {
        last = N_INFO.at(e);
    }
    CHAIN_PATH.set(longer_path(CHAIN_PATH.get(), last));
    true
}

pub fn longer_path(path: usize, last: usize) -> usize {
    let m = mark_list();
    push_list(path);
    push(last);
    new_list(m)
}

static OUT_E: Number = Number::new();
static OUT_N: Number = Number::new();

// The place of which e behind n changes is a field, or that points to it
fn go_out(e: usize, n: usize) -> bool {
    let k = node(e);
    if n == 0 && (k == E_FIELD || k == E_UNARY && N_B.at(e) == MUL) {
        OUT_E.set(N_A.at(e));
        OUT_N.set(change_count(N_A.at(e)));
    } else if n > 0 && N_A.at(change_at(e, n - 1)) == DEREFER {
        OUT_E.set(e);
        OUT_N.set(n - 1);
    } else {
        return false;
    }
    let from = shallow(open_type_after(OUT_E.get(), OUT_N.get()));
    if n == 0 && k == E_FIELD {
        return kind_of(from) != Y_DEFINED || definition(first_of(from)) != UNION;
    }
    kind_of(from) == Y_REFER || is_box(from)
}

pub fn begins_path(first: usize, path: usize) -> bool {
    list_count(first) <= list_count(path) && list_before(path, list_count(first)) == first
}

// Whether the fields of this type can be taken one by one, those of a type with Drop only as a copy
fn is_divisible(t: usize, copied: bool) -> bool {
    let of = shallow(t);
    if kind_of(of) == Y_TUPLE {
        return true;
    }
    if kind_of(of) != Y_DEFINED || definition(first_of(of)) != STRUCT || attribute_word(first_of(of), b"repr", b"packed") != 0 {
        return false;
    }
    copied || !moves_all() || drop_impl(of) == 0
}

fn moves_all() -> bool {
    N_D.at(closure_node(CAPTURES_AT_WORK.get())) != 0
}

// A part of a variable, e behind n changes, that is used in this way. The closure may have to take more than it
fn record_part(e: usize, n: usize, how: usize) {
    let mut end = e; // the place to take
    let mut end_n = n;
    let mut way = how;
    if way == MOVE || moves_all() {
        // no more than the first pointer on the way
        let mut one = e;
        let mut one_n = n;
        while go_out(one, one_n) {
            let field = one_n == 0 && node(one) == E_FIELD;
            one = OUT_E.get();
            one_n = OUT_N.get();
            if !field {
                end = one;
                end_n = one_n;
            }
        }
    }
    let copied = is_copy(open_type_after(end, end_n));
    let mut one = end;
    let mut one_n = end_n;
    let mut shown = false; // behind a reference &
    while go_out(one, one_n) {
        let field = one_n == 0 && node(one) == E_FIELD;
        one = OUT_E.get();
        one_n = OUT_N.get();
        let from = open_type_after(one, one_n);
        if EDITION.get() < 2021 || field && !is_divisible(from, copied) {
            end = one;
            end_n = one_n;
            shown = false;
            if way == COPY {
                way = READ;
            }
            if !field && way != MOVE {
                way = through(from, way);
            }
        } else if !field && !shown && kind_of(shallow(from)) == Y_REFER && second_of(shallow(from)) == 0 {
            end = one;
            end_n = one_n;
            way = COPY;
            shown = true;
        }
    }
    is_chain(end, end_n);
    record(CHAIN_LOCAL.get(), way, CHAIN_PATH.get(), end, end_n);
}

// A place that is used in this way, e behind n changes is an expression for it
fn record(l: usize, how: usize, path: usize, e: usize, n: usize) {
    let d = CAPTURES_AT_WORK.get();
    if owned_inside(l, d) || how == 0 {
        return;
    }
    if how == MOVE {
        CL_ONCE.put(d, 1);
    }
    let mut most = how % COPY;
    let mut own = 0; // the entry that takes all of it
    let mut before = 0;
    let mut c = CL_CAPTURES.at(d);
    while c != 0 {
        let next = N_NEXT.at(c);
        if N_A.at(c) == l && begins_path(N_C.at(c), path) {
            if N_B.at(c) == COPY && N_C.at(c) == path || N_B.at(c) < how % COPY {
                N_B.put(c, how);
            }
            return;
        }
        if N_A.at(c) == l && begins_path(path, N_C.at(c)) {
            if N_B.at(c) % COPY > most {
                most = N_B.at(c);
            }
            if own == 0 {
                own = c;
                N_C.put(c, path);
                N_D.put(c, e);
                N_INFO.put(c, n);
            } else {
                N_NEXT.put(before, next);
                c = before;
            }
            N_B.put(own, most);
            if how == COPY {
                N_B.put(own, COPY);
            }
        }
        before = c;
        c = next;
    }
    if own == 0 {
        let new = new_node(CAPTURE, l, how, path, 0);
        N_D.put(new, e);
        N_INFO.put(new, n);
        CL_CAPTURES.put(d, join(CL_CAPTURES.at(d), new));
    }
}

pub fn find_captures(d: usize) {
    CAPTURES_AT_WORK.set(d);
    let e = closure_node(d);
    visit(N_C.at(e), MOVE);
    if N_D.at(e) != 0 {
        let mut c = CL_CAPTURES.at(d);
        while c != 0 {
            N_B.put(c, MOVE);
            c = N_NEXT.at(c);
        }
    }
    CL_READY.put(d, 1);
}

fn visit_list(list: usize) {
    let mut e = list;
    while e != 0 {
        visit(e, MOVE);
        e = N_NEXT.at(e);
    }
}

// How the thing before a change is used if the thing behind it is used in this way
fn before_change(kind: usize, mutable: usize, from: usize, how: usize) -> usize {
    if kind == BORROW || kind == BORROW_RAW {
        return READ + mutable;
    }
    if kind == DEREFER {
        return through(from, how);
    }
    if kind == DEREFER_BY_TRAIT {
        if how == WRITE {
            return WRITE;
        }
        return READ;
    }
    MOVE
}

fn through(from: usize, how: usize) -> usize {
    let of = shallow(from);
    if is_box(of) {
        return how;
    }
    if kind_of(of) == Y_REFER && second_of(of) == 0 {
        return COPY;
    }
    if kind_of(of) == Y_REFER && second_of(of) == 1 && how == WRITE {
        return WRITE;
    }
    READ
}

// A value or place that is used in this way behind its changes
fn visit(e: usize, how: usize) {
    if e == 0 {
        return;
    }
    let mut n = change_count(e);
    while n > 0 && !is_chain(e, n) {
        n -= 1;
    }
    let mut c = N_CHANGE.at(e);
    if n > 0 {
        c = N_NEXT.at(change_at(e, n - 1));
    }
    let way = use_before(c, open_type_after(e, n), how);
    if is_chain(e, n) {
        if !owned_inside(CHAIN_LOCAL.get(), CAPTURES_AT_WORK.get()) && way != 0 {
            record_part(e, n, way);
        }
    } else {
        visit_place(e, way);
    }
}

fn use_before(c: usize, from: usize, how: usize) -> usize {
    if c == 0 {
        return copied_use(from, how);
    }
    let rest = use_before(N_NEXT.at(c), N_TYPE.at(c), how);
    let kind = N_A.at(c);
    let way = before_change(kind, N_B.at(c), from, rest);
    copied_use(from, way)
}

// A value that is copied is only read
fn copied_use(t: usize, how: usize) -> usize {
    if how != MOVE || !is_copy(t) {
        return how;
    }
    let of = shallow(t);
    if kind_of(of) == Y_REFER {
        return COPY;
    }
    READ
}

pub fn pattern_use(p: usize) -> usize {
    let k = node(p);
    if k == P_BIND {
        let l = N_INFO.at(p);
        let mode = N_B.at(p);
        let mut how = mode;
        if mode == 0 {
            how = MOVE;
            if is_copy(LO_TYPE.at(l)) {
                how = READ;
            }
        }
        if N_C.at(p) != 0 {
            let inner = pattern_use(N_C.at(p));
            if inner > how {
                how = inner;
            }
        }
        return how;
    }
    if k == P_REFER || k == P_BOX || k == P_DEREF {
        return pattern_use(N_A.at(p));
    }
    if k == P_PATH || k == P_LITERAL || k == P_RANGE {
        return READ;
    }
    let mut most = 0;
    let mut one = 0;
    if k == P_TUPLE || k == P_SLICE || k == P_OR {
        one = N_A.at(p);
    } else if k == P_CALL || k == P_STRUCT {
        one = N_B.at(p);
        most = READ;
    }
    while one != 0 {
        let mut inner = one;
        if node(one) == P_FIELD {
            inner = N_B.at(one);
        }
        let how = pattern_use(inner);
        if how > most {
            most = how;
        }
        one = N_NEXT.at(one);
    }
    most
}

fn visit_place(e: usize, how: usize) {
    let k = node(e);
    if k == E_FIELD {
        visit(N_A.at(e), how);
    } else if k == E_INDEX {
        if N_INFO.at(e) == 1 {
            visit(N_A.at(e), how);
        } else if how == WRITE {
            visit(N_A.at(e), WRITE);
        } else {
            visit(N_A.at(e), READ);
        }
        visit(N_B.at(e), MOVE);
    } else if k == E_UNARY && N_B.at(e) == MUL {
        let a = N_A.at(e);
        let from = changed_type(a);
        let of = shallow(from);
        if kind_of(of) == Y_REFER || kind_of(of) == Y_POINTER || is_box(of) {
            visit(a, through(from, how));
        } else if how == WRITE {
            visit(a, WRITE);
        } else {
            visit(a, READ);
        }
    } else {
        visit_value(e, k);
    }
}

fn visit_condition(e: usize) {
    visit(e, MOVE);
}

fn visit_value(e: usize, k: usize) {
    if k == E_UNARY || k == E_CAST || k == E_TRY || k == E_YIELD || k == E_BOX || k == E_RETURN {
        visit(N_A.at(e), MOVE);
    } else if k == E_BINARY {
        let mut how = MOVE;
        let operator = N_C.at(e);
        if is_comparison(operator) {
            how = READ;
        }
        visit(N_A.at(e), how);
        visit(N_B.at(e), how);
    } else if k == E_ASSIGN && node(N_A.at(e)) == E_PATH && N_A.at(N_A.at(e)) == 0 {
        visit_match(N_B.at(e), 0); // _ = value
    } else if k == E_ASSIGN {
        visit(N_A.at(e), WRITE);
        visit(N_B.at(e), MOVE);
    } else if k == E_REFER {
        visit(N_A.at(e), READ + N_B.at(e));
    } else if k == E_CALL {
        visit(N_A.at(e), MOVE);
        visit_list(N_B.at(e));
    } else if k == E_METHOD {
        visit(N_A.at(e), MOVE);
        visit_list(N_C.at(e));
    } else if k == E_RANGE || k == E_REPEAT {
        visit(N_A.at(e), MOVE);
        if k == E_RANGE {
            visit(N_B.at(e), MOVE);
        }
    } else if k == E_TUPLE || k == E_ARRAY {
        visit_list(N_A.at(e));
    } else if k == E_STRUCT {
        let mut one = N_B.at(e);
        while one != 0 {
            visit(N_B.at(one), MOVE);
            one = N_NEXT.at(one);
        }
        if N_C.at(e) != 0 {
            visit(N_C.at(e), base_use(e));
        }
    } else if k == E_BLOCK {
        let mut s = N_A.at(e);
        while s != 0 {
            if node(s) == S_LET {
                visit_match(N_C.at(s), pattern_use(N_A.at(s)));
                if N_D.at(s) > SUPER_LET {
                    visit(N_D.at(s), MOVE);
                }
            } else if node(s) != S_MACRO {
                visit(N_A.at(s), MOVE);
            }
            s = N_NEXT.at(s);
        }
    } else if k == E_IF {
        visit_condition(N_A.at(e));
        visit(N_B.at(e), MOVE);
        visit(N_C.at(e), MOVE);
    } else if k == E_LET {
        visit_match(N_B.at(e), pattern_use(N_A.at(e)));
    } else if k == E_WHILE {
        visit_condition(N_A.at(e));
        visit(N_B.at(e), MOVE);
    } else if k == E_LOOP {
        visit(N_A.at(e), MOVE);
    } else if k == E_FOR {
        visit(N_B.at(e), MOVE);
        visit(N_C.at(e), MOVE);
    } else if k == E_BREAK {
        visit(N_B.at(e), MOVE);
    } else if k == E_MATCH {
        let mut how = 0;
        let mut arm = N_B.at(e);
        while arm != 0 {
            let one = pattern_use(N_A.at(arm));
            if one > how {
                how = one;
            }
            if N_B.at(arm) != 0 {
                visit_condition(N_B.at(arm));
            }
            visit(N_C.at(arm), MOVE);
            arm = N_NEXT.at(arm);
        }
        visit_match(N_A.at(e), how);
    } else if k == E_CLOSURE {
        // what the closure inside takes along
        let mut c = CL_CAPTURES.at(N_INFO.at(e));
        while c != 0 {
            if !owned_inside(N_A.at(c), CAPTURES_AT_WORK.get()) {
                record_part(N_D.at(c), N_INFO.at(c), copied_use(open_type_after(N_D.at(c), N_INFO.at(c)), N_B.at(c)));
            }
            c = N_NEXT.at(c);
        }
    }
}

// The value of let or match: not used at all by the pattern _
fn visit_match(e: usize, how: usize) {
    if e == 0 {
        return;
    }
    if how == 0 && !is_place(e) {
        visit(e, MOVE);
    } else if how == MOVE && !is_place(e) {
        visit(e, MOVE);
    } else if is_place(e) {
        visit(e, how);
    } else {
        visit(e, MOVE);
    }
}

pub fn is_place(e: usize) -> bool {
    let k = node(e);
    if N_CHANGE.at(e) != 0 {
        let mut c = N_CHANGE.at(e);
        while N_NEXT.at(c) != 0 {
            c = N_NEXT.at(c);
        }
        return N_A.at(c) == DEREFER || N_A.at(c) == DEREFER_BY_TRAIT;
    }
    if k == E_PATH {
        let u = N_INFO.at(e);
        return u != 0 && (N_C.at(u) == A_LOCAL || N_C.at(u) == A_DEFINITION && definition(N_A.at(u)) == STATIC);
    }
    k == E_FIELD || k == E_INDEX || k == E_UNARY && N_B.at(e) == MUL
}

// The fields taken from the base of a struct expression
fn base_use(e: usize) -> usize {
    let u = N_INFO.at(e);
    let mut f = D_FIRST.at(N_A.at(u));
    while f != 0 {
        let mut given = false;
        let mut one = N_B.at(e);
        while one != 0 {
            given = given || N_INFO.at(one) == D_INDEX.at(f) + 1;
            one = N_NEXT.at(one);
        }
        if !given && !is_copy(field_type(f, N_B.at(u))) {
            return MOVE;
        }
        f = D_NEXT.at(f);
    }
    READ
}
