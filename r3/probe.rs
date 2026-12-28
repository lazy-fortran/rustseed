// Which method x.f() means, and which item T::f
use crate::*;

// What a name in an expression means: a node with definition, arguments and one of these kinds
pub const USE: usize = 120;
pub const A_LOCAL: usize = 1;
pub const A_DEFINITION: usize = 2;
pub const A_CONSTANT_PARAMETER: usize = 3;

// A conversion of a value. Its type is the one behind it
pub const CHANGE: usize = 121;
pub const DEREFER: usize = 1; // *x of a reference, pointer or Box
pub const DEREFER_BY_TRAIT: usize = 2;
pub const BORROW: usize = 3; // &x, N_B: mutable
pub const BORROW_RAW: usize = 4;
pub const UNSIZE: usize = 5; // &[T; 3] to &[T], &T to &dyn Trait
pub const FUNCTION_POINTER: usize = 6;
pub const SAME_BITS: usize = 7; // *mut to *const, ! to anything

pub fn new_change(kind: usize, mutable: usize, to: usize) -> usize {
    let n = new_node(CHANGE, kind, mutable, 0, 0);
    N_TYPE.put(n, to);
    n
}

// ------ x, *x, **x ...

const MAX_LOOKED_AT: usize = 100000;
static STEP: Table<MAX_LOOKED_AT> = Table::new();
static LOOKED_AT: Number = Number::new();

pub fn is_box(t: usize) -> bool {
    kind_of(t) == Y_DEFINED && first_of(t) == language(b"owned_box")
}

static BY_TRAIT: Number = Number::new(); // whether the last dereference used Deref

// The type of *x for a type, 0 if there is none
pub fn dereferred(t: usize) -> usize {
    let of = shallow(t);
    let k = kind_of(of);
    BY_TRAIT.set(0);
    if k == Y_REFER || k == Y_POINTER {
        return first_of(of);
    }
    if k == Y_OPEN || k <= LAST_SIMPLE || k == Y_TUPLE || k == Y_SLICE || k == Y_ARRAY || k == Y_ITEM || k == Y_FUNCTION || k == Y_CLOSURE {
        return 0;
    }
    if is_box(of) {
        return list_at(second_of(of), 0);
    }
    BY_TRAIT.set(1);
    let deref = language(b"deref");
    let l = list_of(resolved(of));
    if evaluate(deref, l) == NOTHING {
        return 0;
    }
    let target = project(language(b"deref_target"), l);
    if target == 0 {
        return 0;
    }
    BY_TRAIT.set(1);
    target
}

// The list of changes for n dereferences of a type
pub fn deref_changes(t: usize, n: usize) -> usize {
    let mut list = 0;
    let mut of = t;
    for _i in 0..n {
        let to = dereferred(of);
        let mut kind = DEREFER;
        if BY_TRAIT.get() != 0 {
            kind = DEREFER_BY_TRAIT;
        }
        list = join(list, new_change(kind, 0, to));
        of = to;
    }
    list
}

// ------ Candidates

const MAX_FOUND: usize = 100000;
static FOUND_ITEM: Table<MAX_FOUND> = Table::new();
static FOUND_ARGUMENTS: Table<MAX_FOUND> = Table::new(); // of the trait, if it is known to hold, else 0
static FOUND_INHERENT: Table<MAX_FOUND> = Table::new();
static FOUND_COUNT: Number = Number::new();

fn add_found(item: usize, arguments: usize, inherent: usize) {
    for i in PROBE_START.get()..FOUND_COUNT.get() {
        if FOUND_ITEM.at(i) == item && FOUND_INHERENT.at(i) == inherent {
            if FOUND_ARGUMENTS.at(i) != arguments {
                // T: Into<u8> + Into<u16>: the context decides
                FOUND_ARGUMENTS.put(i, 0);
            }
            return;
        }
    }
    let f = FOUND_COUNT.next();
    limit(f, MAX_FOUND);
    FOUND_ITEM.put(f, item);
    FOUND_ARGUMENTS.put(f, arguments);
    FOUND_INHERENT.put(f, inherent);
}

static PROBE_START: Number = Number::new();
static METHOD_ONLY: Number = Number::new();

fn find_member(owner: usize, name: usize) -> usize {
    let d = member_of(owner, name, VALUES);
    if d != 0 && METHOD_ONLY.get() != 0 && (definition(d) != FUNCTION || !has(d, HAS_SELF)) {
        return 0;
    }
    d
}

fn add_from_impls(t: usize, name: usize) {
    let mut v = first_impl(0, head_of(t));
    while v != 0 {
        let d = find_member(entered_impl(v), name);
        if d != 0 && is_visible(d, HERE.get()) {
            add_found(d, 0, 1);
        }
        v = next_impl(v);
    }
}

fn add_from_trait(of_trait: usize, arguments: usize, name: usize, inherent: usize) {
    let d = find_member(of_trait, name);
    if d != 0 {
        add_found(d, arguments, inherent);
    }
}

fn add_from_bounds(list: usize, t: usize, name: usize) {
    let mut q = list;
    while q > 1 {
        if Q_ITEM.at(q) == 0 {
            let l = Q_LIST.at(q);
            if first_part(l) == t {
                add_from_trait(Q_TRAIT.at(q), l, name, 1);
            }
        }
        q = Q_NEXT.at(q);
    }
}

fn add_from_object(of_trait: usize, arguments: usize, name: usize) {
    add_from_trait(of_trait, arguments, name, 1);
    let mut q = traits_above(of_trait);
    while q > 1 {
        if Q_ITEM.at(q) == 0 {
            add_from_object(Q_TRAIT.at(q), put_in_list(Q_LIST.at(q), arguments), name);
        }
        q = Q_NEXT.at(q);
    }
}

fn add_inherent(t: usize, name: usize) {
    let k = kind_of(t);
    if k == Y_OPEN {
        return;
    }
    if k == Y_OBJECT && first_of(t) != 0 {
        add_from_object(first_of(t), object_arguments(t, t), name);
    }
    if k == Y_PARAMETER {
        add_from_bounds(ENVIRONMENT.get(), t, name);
    }
    if head_of(t) != 0 {
        add_from_impls(t, name);
    }
}

fn add_scope(module: usize, name: usize) {
    let mut one = traits_of(module);
    while one != 0 {
        let d = N_A.at(one);
        if definition(d) == TRAIT {
            add_from_trait(d, 0, name, 0);
        } else if definition(d) == TRAIT_ALIAS {
            let mut q = traits_above(d);
            while q > 1 {
                if Q_ITEM.at(q) == 0 {
                    add_from_trait(Q_TRAIT.at(q), 0, name, 0);
                }
                q = Q_NEXT.at(q);
            }
        }
        one = N_NEXT.at(one);
    }
}

fn add_extensions(name: usize) {
    // the trait of the impl at work
    let mut d = BODY.get();
    while d != 0 {
        if definition(d) == IMPL && D_NODE.at(d) != 0 {
            add_from_trait(Q_TRAIT.at(impl_bound(d)), 0, name, 0);
        }
        d = generic_parent(d);
    }
    let mut m = HERE.get();
    loop {
        add_scope(m, name);
        if !has(m, ANONYMOUS) {
            break;
        }
        m = D_PARENT.at(m);
    }
    let prelude = prelude_of(CRATE.get());
    if prelude != 0 {
        add_scope(prelude, name);
    }
}

// ------ Trying one

static TRIED_LIST: Number = Number::new();

// Opens the parameters of the impl or trait and of the item
fn open_item(f: usize) -> usize {
    let d = FOUND_ITEM.at(f);
    if FOUND_ARGUMENTS.at(f) != 0 {
        return open_arguments(d, FOUND_ARGUMENTS.at(f));
    }
    open_arguments(d, 0)
}

// Whether candidate f takes this type as self: NOTHING, UNCLEAR or more
fn takes(f: usize, of: usize) -> usize {
    let d = FOUND_ITEM.at(f);
    let owner = D_PARENT.at(d);
    if definition(owner) == TRAIT {
        // [T; n] and Box<[T]> became iterators with an edition each
        let skips = attribute(owner, b"rustc_skip_during_method_dispatch") != 0;
        if (skips || attribute(owner, b"rustc_skip_array_during_method_dispatch") != 0) && kind_of(of) == Y_ARRAY && EDITION.get() < 2021 {
            return NOTHING;
        }
        if skips && EDITION.get() < 2024 && is_box(of) && kind_of(shallow(list_at(second_of(of), 0))) == Y_SLICE {
            return NOTHING;
        }
    }
    let arguments = open_item(f);
    TRIED_LIST.set(arguments);
    if METHOD_ONLY.get() != 0 {
        let of_self = normalize(put_in(list_at(signature_of(d), 0), arguments));
        if !unify(of_self, of) {
            return NOTHING;
        }
    } else if definition(owner) == TRAIT {
        if !unify(first_part(arguments), of) {
            return NOTHING;
        }
    } else if !unify(normalize(put_in(type_of(owner), arguments)), of) {
        return NOTHING;
    }
    if definition(owner) == TRAIT {
        if FOUND_ARGUMENTS.at(f) != 0 {
            return BY_BOUND;
        }
        return evaluate(owner, list_before(arguments, parameter_count(owner)));
    }
    if METHOD_ONLY.get() != 0 {
        // fn iter(&self) -> <Self as IntoIterator>::IntoIter exists only for those that have such a type
        let l = signature_of(d);
        let result = resolved(put_in(list_at(l, list_count(l) - 1), arguments));
        if kind_of(result) == Y_ASSOCIATED {
            let of_trait = D_PARENT.at(first_of(result));
            if evaluate(of_trait, list_before(second_of(result), parameter_count(of_trait))) == NOTHING {
                return NOTHING;
            }
        }
    }
    conditions_hold(owner, arguments)
}

static PICKED: Number = Number::new();

// Whether the item belongs to a feature that the crate at work has not switched on
fn is_off(d: usize) -> bool {
    let t = attribute(d, b"unstable");
    if t == 0 || D_CRATE.at(d) == CRATE.get() {
        return false;
    }
    let mut feature = 0;
    for i in t..K_VALUE.at(t) {
        if K_KIND.at(i) as usize == NAME && is_name(K_VALUE.at(i), b"feature") {
            feature = K_VALUE.at(i + 2);
        }
    }
    let mut a = D_ATTRIBUTES.at(C_ROOT.at(CRATE.get()));
    while a != 0 {
        let list = N_A.at(a);
        if K_KIND.at(list) as usize == NAME && is_name(K_VALUE.at(list), b"feature") {
            for i in list + 2..K_VALUE.at(list + 1) {
                if K_VALUE.at(i) == feature {
                    return false;
                }
            }
        }
        a = N_NEXT.at(a);
    }
    true
}

static WITH_OFF: Number = Number::new(); // 1 when nothing else was found

fn pick_among(inherent: usize, of: usize) -> bool {
    let mut best = MAX_FOUND;
    let mut best_result = NOTHING;
    for f in PROBE_START.get()..FOUND_COUNT.get() {
        if FOUND_INHERENT.at(f) == inherent {
            let mark = mark_trail();
            let opens = OPENS.get();
            let waits = WAITING.get();
            let r = takes(f, of);
            WAITING.set(waits);
            forget(mark);
            OPENS.set(opens);
            if (r > UNCLEAR && best_result <= UNCLEAR || r == UNCLEAR && best_result == NOTHING) && (WITH_OFF.get() == 1 || !is_off(FOUND_ITEM.at(f))) {
                best = f;
                best_result = r;
            }
        }
    }
    if best == MAX_FOUND {
        return false;
    }
    PICKED.set(best);
    true
}

fn pick(of: usize) -> bool {
    pick_among(1, of) || pick_among(0, of)
}

pub static PICK_ITEM: Number = Number::new();
pub static PICK_LIST: Number = Number::new();
pub static PICK_CHANGES: Number = Number::new();
pub static PICK_SELF: Number = Number::new(); // the type of self behind the changes

fn finish(of: usize) {
    let f = PICKED.get();
    PICK_ITEM.set(FOUND_ITEM.at(f));
    PICK_LIST.set(open_item(f));
    PICK_SELF.set(of);
    FOUND_COUNT.set(PROBE_START.get());
}

// Finds the method for a value of type t. The changes that the value needs are in PICK_CHANGES
pub fn probe_method(t: usize, name: usize) -> bool {
    let before = PROBE_START.get();
    let first_step = LOOKED_AT.get();
    PROBE_START.set(FOUND_COUNT.get());
    METHOD_ONLY.set(1);
    let mut of = shallow(t);
    loop {
        STEP.put(LOOKED_AT.next(), of);
        add_inherent(of, name);
        METHOD_ONLY.set(1);
        let to = dereferred(of);
        if to == 0 || LOOKED_AT.get() - first_step > 50 {
            break;
        }
        of = shallow(to);
    }
    let steps = LOOKED_AT.get() - first_step;
    let mut unsized_step = 0;
    if kind_of(of) == Y_ARRAY {
        unsized_step = slice(first_of(of));
        add_inherent(unsized_step, name);
    }
    add_extensions(name);
    let mut found = false;
    let mut i = 0;
    while i < 2 * (steps + 1) && !found {
        // the second time also what is not switched on
        let n = i % (steps + 1);
        WITH_OFF.set(i / (steps + 1));
        let mut step = unsized_step;
        if n < steps {
            step = STEP.at(first_step + n);
        }
        if step != 0 {
            found = try_step(t, step, n, n == steps);
        }
        i += 1;
    }
    WITH_OFF.set(1);
    LOOKED_AT.set(first_step);
    FOUND_COUNT.set(PROBE_START.get());
    PROBE_START.set(before);
    found
}

fn try_step(t: usize, step: usize, derefs: usize, unsizes: bool) -> bool {
    let mut n = derefs;
    if unsizes {
        n -= 1;
    }
    METHOD_ONLY.set(1);
    if !unsizes && pick(step) {
        finish(step);
        let mut changes = deref_changes(t, n);
        if n > 0 && kind_of(shallow(step)) != Y_OPEN {
            // *x of a mutable reference is borrowed anew when it is passed
            if kind_of(step) == Y_REFER {
                changes = join(changes, new_change(DEREFER, 0, first_of(step)));
                changes = join(changes, new_change(BORROW, second_of(step), step));
            }
        } else if kind_of(step) == Y_REFER {
            changes = new_change(DEREFER, 0, first_of(step));
            changes = join(changes, new_change(BORROW, second_of(step), step));
        }
        PICK_CHANGES.set(changes);
        return true;
    }
    for mutable in 0..2 {
        METHOD_ONLY.set(1);
        let of = refer(step, mutable);
        if pick(of) {
            finish(of);
            let mut changes = deref_changes(t, n);
            if unsizes {
                let array = STEP.at(LOOKED_AT.get() - 1);
                changes = join(changes, new_change(BORROW, mutable, refer(array, mutable)));
                changes = join(changes, new_change(UNSIZE, 0, of));
            } else {
                changes = join(changes, new_change(BORROW, mutable, of));
            }
            PICK_CHANGES.set(changes);
            return true;
        }
    }
    if kind_of(step) == Y_POINTER && second_of(step) == 1 {
        let of = pointer(first_of(step), 0);
        METHOD_ONLY.set(1);
        if pick(of) {
            finish(of);
            let changes = deref_changes(t, n);
            PICK_CHANGES.set(join(changes, new_change(SAME_BITS, 0, of)));
            return true;
        }
    }
    false
}

// Finds T::name for a type: a function or constant
pub fn probe_item(t: usize, name: usize) -> bool {
    let before = PROBE_START.get();
    PROBE_START.set(FOUND_COUNT.get());
    METHOD_ONLY.set(0);
    WITH_OFF.set(1);
    let of = shallow(t);
    add_inherent(of, name);
    METHOD_ONLY.set(0);
    let mut found = pick_among(1, of);
    if !found {
        add_extensions(name);
        METHOD_ONLY.set(0);
        found = pick_among(0, of);
    }
    if found {
        finish(of);
        let owner = D_PARENT.at(PICK_ITEM.get());
        if definition(owner) == TRAIT {
            unify(first_part(PICK_LIST.get()), of);
        } else {
            unify(normalize(put_in(type_of(owner), PICK_LIST.get())), of);
        }
    }
    FOUND_COUNT.set(PROBE_START.get());
    PROBE_START.set(before);
    found
}
