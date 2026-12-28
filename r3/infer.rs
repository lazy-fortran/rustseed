// Open types and what is found out about them
use crate::*;

const MAX_OPEN: usize = 4000000;
pub const ANY: usize = 0;
pub const AN_INTEGER: usize = 1;
pub const A_REAL: usize = 2;

pub static OPENS: Number = Number::new();
static V_TYPE: Table<MAX_OPEN> = Table::new(); // 0: not found
static V_KIND: Bytes<MAX_OPEN> = Bytes::new();
static V_DIVERGES: Bytes<MAX_OPEN> = Bytes::new(); // ONLY: the type of an expression that never ends, ALSO: such a type is one of several
const ONLY: u8 = 1;
const ALSO: u8 = 2;
static TRAIL: Table<MAX_OPEN> = Table::new(); // the open types in the order in which they were found
static TRAILS: Number = Number::new();

pub fn open_type(kind: usize) -> usize {
    let v = OPENS.next();
    limit(v, MAX_OPEN);
    V_TYPE.put(v, 0);
    V_KIND.put(v, kind as u8);
    V_DIVERGES.put(v, 0);
    new_type(Y_OPEN, v, 0, 0)
}

pub fn diverging_type() -> usize {
    let t = open_type(ANY);
    V_DIVERGES.put(first_of(t), ONLY);
    t
}

pub fn only_diverges(t: usize) -> bool {
    V_DIVERGES.at(first_of(t)) == ONLY
}

// Without other information the type is then ()
pub fn diverges(t: usize) -> bool {
    V_DIVERGES.at(first_of(t)) != 0
}

pub fn open_kind(t: usize) -> usize {
    V_KIND.at(first_of(t)) as usize
}

// The outermost part of a type, if it was found
pub fn shallow(t: usize) -> usize {
    let mut of = t;
    while kind_of(of) == Y_OPEN && V_TYPE.at(first_of(of)) != 0 {
        of = V_TYPE.at(first_of(of));
    }
    of
}

pub fn resolved(t: usize) -> usize {
    if !has_open(t) {
        return t;
    }
    let of = shallow(t);
    if kind_of(of) == Y_OPEN || !has_open(of) {
        return of;
    }
    rebuild(of, 0, RESOLVE)
}

pub fn resolved_list(l: usize) -> usize {
    if !list_has(l, HAS_OPEN) {
        return l;
    }
    let m = mark_list();
    for i in 0..list_count(l) {
        let t = resolved(list_at(l, i));
        push(t);
    }
    new_list(m)
}

pub fn is_open(t: usize) -> bool {
    kind_of(shallow(t)) == Y_OPEN
}

// ------ Trying: what was found since the mark can be forgotten

pub fn mark_trail() -> usize {
    TRAILS.get()
}

pub fn forget(mark: usize) {
    while TRAILS.get() > mark {
        TRAILS.set(TRAILS.get() - 1);
        V_TYPE.put(TRAIL.at(TRAILS.get()), 0);
    }
}

pub fn found_since(mark: usize) -> bool {
    TRAILS.get() > mark
}

fn occurs(v: usize, t: usize) -> bool {
    if !has_open(t) {
        return false;
    }
    let of = resolved(t);
    contains(of, v)
}

fn contains(t: usize, v: usize) -> bool {
    if !has_open(t) {
        return false;
    }
    let k = kind_of(t);
    if k == Y_OPEN {
        return first_of(t) == v;
    }
    if k == Y_REFER || k == Y_POINTER || k == Y_SLICE || k == Y_LIMITED {
        return contains(first_of(t), v);
    }
    if k == Y_ARRAY {
        return contains(first_of(t), v) || contains(second_of(t), v);
    }
    let l = second_of(t);
    for i in 0..list_count(l) {
        if contains(list_at(l, i), v) {
            return true;
        }
    }
    false
}

fn find(v: usize, t: usize) {
    V_TYPE.put(v, t);
    TRAIL.put(TRAILS.next(), v);
}

fn bind_open(open: usize, t: usize) -> bool {
    let v = first_of(open);
    let kind = V_KIND.at(v) as usize;
    if kind_of(t) == Y_OPEN {
        let other = first_of(t);
        let other_kind = V_KIND.at(other) as usize;
        if kind == ANY {
            if V_DIVERGES.at(v) != V_DIVERGES.at(other) {
                V_DIVERGES.put(other, ALSO);
            }
            find(v, t);
            return true;
        }
        if other_kind == ANY {
            find(other, open);
            return true;
        }
        if kind != other_kind {
            return false;
        }
        find(v, t);
        return true;
    }
    if kind == AN_INTEGER && !is_integer(t) || kind == A_REAL && !is_real(t) {
        return false;
    }
    if occurs(v, t) {
        return false;
    }
    find(v, t);
    true
}

pub fn unify_lists(a: usize, b: usize) -> bool {
    if a == b {
        return true;
    }
    if list_count(a) != list_count(b) {
        return false;
    }
    for i in 0..list_count(a) {
        if !unify(list_at(a, i), list_at(b, i)) {
            return false;
        }
    }
    true
}

// 1: associated types are not looked up while bounds are compared, since that needs the same bounds
static AS_THEY_ARE: Number = Number::new();

pub fn unify_bounds(a: usize, b: usize, look_up: bool) -> bool {
    let before = AS_THEY_ARE.get();
    if !look_up {
        AS_THEY_ARE.set(1);
    }
    let result = unify_lists(a, b);
    AS_THEY_ARE.set(before);
    result
}

// Makes two types equal if they can be
pub fn unify(first: usize, second: usize) -> bool {
    if first == second {
        return true;
    }
    let a = shallow(first);
    let b = shallow(second);
    if a == b {
        return true;
    }
    let k = kind_of(a);
    let l = kind_of(b);
    if k == Y_OPEN {
        return bind_open(a, b);
    }
    if l == Y_OPEN {
        return bind_open(b, a);
    }
    if k == Y_CONSTANT || l == Y_CONSTANT {
        let x = compute(resolved(a));
        let y = compute(resolved(b));
        return x == y || (x != a || y != b) && unify(x, y) || kind_of(x) == Y_CONSTANT && kind_of(y) == Y_CONSTANT && first_of(x) == first_of(y) && unify_lists(second_of(x), second_of(y));
    }
    if k == Y_ASSOCIATED || l == Y_ASSOCIATED {
        if k == l && first_of(a) == first_of(b) {
            let mark = mark_trail();
            if unify_lists(second_of(a), second_of(b)) {
                return true;
            }
            forget(mark);
        }
        if AS_THEY_ARE.get() != 0 {
            return false;
        }
        let x = normalize(resolved(a));
        let y = normalize(resolved(b));
        if x != a || y != b {
            return unify(x, y);
        }
        return false;
    }
    if k != l {
        return false;
    }
    if k <= LAST_SIMPLE || k == Y_VALUE || k == Y_PARAMETER || k == Y_ERROR {
        return false;
    }
    if k == Y_REFER || k == Y_POINTER || k == Y_SLICE || k == Y_LIMITED {
        return second_of(a) == second_of(b) && unify(first_of(a), first_of(b));
    }
    if k == Y_ARRAY {
        return unify(first_of(a), first_of(b)) && unify(second_of(a), second_of(b));
    }
    first_of(a) == first_of(b) && third_of(a) == third_of(b) && unify_lists(second_of(a), second_of(b))
}

// New open types for the parameters behind the first ones
pub fn open_arguments(d: usize, first: usize) -> usize {
    let m = mark_list();
    push_list(first);
    for _i in list_count(first)..parameter_count(d) {
        push(open_type(ANY));
    }
    new_list(m)
}
