// The types in a body
use crate::*;

// ------ Variables

pub const MAX_LOCALS: usize = 20000000;
pub static LOCALS: Number = Number::new();
pub static LO_NAME: Table<MAX_LOCALS> = Table::new();
static LO_CONTEXT: Table<MAX_LOCALS> = Table::new();
pub static LO_TYPE: Table<MAX_LOCALS> = Table::new();
pub static LO_OWNER: Table<MAX_LOCALS> = Table::new(); // the closure or function whose variable it is
pub static LO_MUTABLE: Bytes<MAX_LOCALS> = Bytes::new();

const MAX_SCOPE: usize = 1000000;
static SCOPE: Table<MAX_SCOPE> = Table::new();
static SCOPES: Number = Number::new();
static SCOPE_START: Number = Number::new(); // of the body at work

fn new_local(name: usize, context: usize, t: usize) -> usize {
    let l = LOCALS.next() + 1;
    limit(l, MAX_LOCALS);
    LO_NAME.put(l, name);
    LO_CONTEXT.put(l, context);
    LO_TYPE.put(l, t);
    LO_OWNER.put(l, BODY.get());
    LO_MUTABLE.put(l, 0);
    limit(SCOPES.get(), MAX_SCOPE);
    SCOPE.put(SCOPES.next(), l);
    l
}

// How many variables there were + 1 where a macro was defined or a block with items of its own begins
static D_SCOPES: Table<MAX_DEFINITIONS> = Table::new();
static FOUND_AT: Number = Number::new();

// Whether a block of this body, inside of the scope of the last variable found, has an item of this name
fn item_hides(name: usize) -> bool {
    let outside = D_MODULE.at(OWNER.get());
    let mut m = HERE.get();
    while m != outside && has(m, ANONYMOUS) && D_SCOPES.at(m) > FOUND_AT.get() + 1 {
        let mut d = first_named(m, name);
        while d != 0 {
            let k = definition(d);
            if k == FUNCTION || k == CONSTANT || k == STATIC || k == STRUCT && D_OTHER.at(d) != NAMED_FORM {
                return true;
            }
            d = next_named(d);
        }
        m = D_PARENT.at(m);
    }
    false
}

// A name that a macro wrote means what was known where the macro was defined
fn find_local(name: usize, context: usize) -> usize {
    let mut c = context;
    let mut end = SCOPES.get();
    loop {
        let mut i = end;
        while i > SCOPE_START.get() {
            i -= 1;
            let l = SCOPE.at(i);
            if LO_NAME.at(l) == name && LO_CONTEXT.at(l) == c {
                FOUND_AT.set(i);
                return l;
            }
        }
        if c == 0 {
            return 0;
        }
        let before = D_SCOPES.at(macro_of_context(c));
        if before == 0 {
            return 0;
        }
        if before <= end {
            end = before - 1;
        }
        c = parent_context(c);
    }
}

// ------ State of the body at work

pub static BODY: Number = Number::new(); // function, constant or closure
static RESULT: Number = Number::new(); // its result type
static DIVERGES: Number = Number::new(); // 1 behind something that never ends
const MAX_LOOPS: usize = 100000;
static LOOPS: Number = Number::new();
static LOOP_START: Number = Number::new();
static LOOP_LABEL: Table<MAX_LOOPS> = Table::new(); // token
static LOOP_TYPE: Table<MAX_LOOPS> = Table::new(); // 0: while and for, which have no value
static LOOP_BREAKS: Table<MAX_LOOPS> = Table::new();
static LOOP_NODE: Table<MAX_LOOPS> = Table::new();

const MAX_CHECKED: usize = 10000000;
static CHECKED: Table<MAX_CHECKED> = Table::new(); // nodes whose types are to be completed at the end
static CHECKS: Number = Number::new();

pub fn set_type(n: usize, t: usize) {
    N_TYPE.put(n, t);
    limit(CHECKS.get(), MAX_CHECKED);
    CHECKED.put(CHECKS.next(), n);
}

fn add_changes(e: usize, list: usize) {
    if list == 0 {
        return;
    }
    let mut c = list;
    while c != 0 {
        limit(CHECKS.get(), MAX_CHECKED);
        CHECKED.put(CHECKS.next(), c);
        c = N_NEXT.at(c);
    }
    N_CHANGE.put(e, join(N_CHANGE.at(e), list));
}

fn add_change(e: usize, kind: usize, mutable: usize, to: usize) {
    add_changes(e, new_change(kind, mutable, to));
}

fn new_use(kind: usize, d: usize, arguments: usize) -> usize {
    let n = new_node(USE, d, arguments, kind, 0);
    limit(CHECKS.get(), MAX_CHECKED);
    CHECKED.put(CHECKS.next(), n);
    n
}

// The type of a value behind its conversions
pub fn changed_type(e: usize) -> usize {
    let mut c = N_CHANGE.at(e);
    if c == 0 {
        return N_TYPE.at(e);
    }
    while N_NEXT.at(c) != 0 {
        c = N_NEXT.at(c);
    }
    N_TYPE.at(c)
}

fn settle() {
    settle_waiting(FIRST_WAIT.get(), true);
}

static FIRST_WAIT: Number = Number::new();

// The outermost part of a type, after everything that can be decided was decided
fn known(t: usize) -> usize {
    let of = shallow(t);
    if kind_of(of) == Y_OPEN {
        settle();
        return shallow(of);
    }
    of
}

fn place(n: usize) {
    if N_TOKEN.at(n) != 0 {
        MESSAGE_PLACE.set(K_PLACE.at(N_TOKEN.at(n)));
    }
}

fn mismatch(n: usize, from: usize, to: usize) -> ! {
    place(n);
    say_context(K_CONTEXT.at(N_TOKEN.at(n)));
    say(b"found ");
    say_type(resolved(from));
    say(b", expected ");
    say_type(resolved(to));
    say(b"\n");
    fail(b"types differ")
}

// ------ Conversions

static CHANGED: Number = Number::new(); // list of changes of the last conversion

fn pointee(t: usize) -> usize {
    let k = kind_of(t);
    if k == Y_REFER || k == Y_POINTER {
        return shallow(first_of(t));
    }
    if k == Y_DEFINED && second_of(t) != 0 {
        let p = shallow(list_at(second_of(t), 0));
        if kind_of(p) == Y_REFER || kind_of(p) == Y_POINTER || kind_of(p) == Y_DEFINED && !is_unsized_target(p) {
            return pointee(p);
        }
        return p;
    }
    0
}

fn is_unsized_target(t: usize) -> bool {
    let k = kind_of(t);
    k == Y_SLICE || k == Y_OBJECT || (k == Y_DEFINED || k == Y_TUPLE) && !has_size(t)
}

// What from points to where to points to something without a size, as in Pin<Box<T>> and Pin<Box<dyn Trait>>
fn source_of(from: usize, to: usize) -> usize {
    let mut a = shallow(from);
    let mut b = shallow(to);
    loop {
        if kind_of(a) == Y_REFER || kind_of(a) == Y_POINTER {
            return shallow(first_of(a));
        }
        if kind_of(a) != Y_DEFINED || kind_of(b) != Y_DEFINED || first_of(a) != first_of(b) || second_of(a) == 0 {
            return 0;
        }
        a = shallow(list_at(second_of(a), 0));
        b = shallow(list_at(second_of(b), 0));
        if is_unsized_target(b) {
            return a;
        }
    }
}

// &[T; 3] to &[T], Box<T> to Box<dyn Trait>
fn convert_unsized(from: usize, to: usize) -> bool {
    let target = pointee(to);
    if target == 0 || !is_unsized_target(target) {
        return false;
    }
    let source = source_of(from, to);
    if source == 0 || kind_of(source) == Y_OPEN && (open_kind(source) == ANY || kind_of(target) != Y_OBJECT) || source == target {
        return false;
    }
    let k = kind_of(from);
    let l = kind_of(to);
    if k == Y_DEFINED && (l != k || first_of(from) != first_of(to)) || k == Y_POINTER && l != Y_POINTER || l == Y_DEFINED && k != l {
        return false;
    }
    let mark = mark_trail();
    let waits = WAITING.get();
    if k != Y_DEFINED {
        if l == Y_REFER && second_of(to) == 1 && second_of(from) == 0 || l == Y_POINTER && second_of(to) == 1 && second_of(from) == 0 {
            return false;
        }
        if can_unsize(source, target) && settle_waiting(waits, false) != NOTHING {
            let mut list = 0;
            if k == Y_REFER {
                // borrowed anew
                list = join(new_change(DEREFER, 0, source), new_change(BORROW, second_of(to), refer(source, second_of(to))));
            }
            CHANGED.set(join(list, new_change(UNSIZE, 0, to)));
            return true;
        }
    } else {
        let coerce = language(b"coerce_unsized");
        if coerce != 0 {
            let arguments = list_of_two(from, to);
            if evaluate(coerce, arguments) != NOTHING {
                require(coerce, arguments);
                if settle_waiting(waits, false) != NOTHING {
                    CHANGED.set(new_change(UNSIZE, 0, to));
                    return true;
                }
            }
        }
    }
    WAITING.set(waits);
    forget(mark);
    false
}

fn convert_reference(from: usize, to: usize) -> bool {
    let mutable = second_of(to);
    if mutable == 1 && second_of(from) == 0 {
        return false;
    }
    let mut n = 1;
    let mut of = first_of(from);
    loop {
        let mark = mark_trail();
        if unify(refer(of, mutable), to) {
            if n == 1 && second_of(from) == 0 {
                CHANGED.set(0);
                return true;
            }
            let list = deref_changes(from, n);
            CHANGED.set(join(list, new_change(BORROW, mutable, to)));
            return true;
        }
        forget(mark);
        of = dereferred(of);
        if of == 0 || n > 50 {
            return false;
        }
        n += 1;
    }
}

fn function_pointer(l: usize, d: usize) -> usize {
    let mut form = 0;
    if d != 0 && definition(d) == FUNCTION {
        form = lower_form(D_NODE.at(d));
    }
    new_type(Y_FUNCTION, form, l, 0)
}

// Whether a value of type from can stand where to is expected. The changes go to CHANGED
fn convert(first: usize, second: usize) -> bool {
    CHANGED.set(0);
    let from = known(first);
    let to = shallow(second);
    if from == to {
        if kind_of(from) == Y_REFER && second_of(from) == 1 {
            CHANGED.set(join(new_change(DEREFER, 0, first_of(from)), new_change(BORROW, 1, to)));
        }
        return true;
    }
    let k = kind_of(from);
    let l = kind_of(to);
    if k == Y_NEVER {
        if l == Y_OPEN {
            return unify(diverging_type(), to);
        }
        return true;
    }
    if k == Y_OPEN || l == Y_OPEN {
        return unify(from, to);
    }
    if convert_unsized(from, to) {
        return true;
    }
    CHANGED.set(0);
    if l == Y_POINTER && (k == Y_REFER || k == Y_POINTER) {
        if second_of(to) == 1 && second_of(from) == 0 {
            return false;
        }
        if !unify(first_of(from), first_of(to)) {
            return false;
        }
        if k == Y_REFER {
            CHANGED.set(join(new_change(DEREFER, 0, first_of(from)), new_change(BORROW_RAW, second_of(to), to)));
        } else if second_of(to) != second_of(from) {
            CHANGED.set(new_change(SAME_BITS, 0, to));
        }
        return true;
    }
    if l == Y_REFER && k == Y_REFER {
        return convert_reference(from, to);
    }
    if l == Y_FUNCTION && (k == Y_ITEM || k == Y_CLOSURE) {
        let inputs = call_inputs(from);
        if inputs == 0 {
            return false;
        }
        let whole = with_result(second_of(inputs), CALL_RESULT.get());
        if !unify_lists(whole, second_of(to)) {
            return false;
        }
        CHANGED.set(new_change(FUNCTION_POINTER, 0, to));
        return true;
    }
    if l == Y_FUNCTION && k == Y_FUNCTION {
        return unify_lists(second_of(from), second_of(to));
    }
    unify(from, to)
}

fn with_result(l: usize, result: usize) -> usize {
    let m = mark_list();
    push_list(l);
    push(result);
    new_list(m)
}

fn try_convert(e: usize, given: usize, to: usize) -> bool {
    let from = known(given); // before the mark, since conditions that were decided stay decided
    let mark = mark_trail();
    if convert(from, to) {
        add_changes(e, CHANGED.get());
        return true;
    }
    forget(mark);
    false
}

fn convert_value(e: usize, from: usize, to: usize) {
    if !try_convert(e, from, to) {
        settle();
        let x = normalize(resolved(from));
        let y = normalize(resolved(to));
        if !try_convert(e, x, y) {
            mismatch(e, from, to);
        }
    }
}

// ------ What is expected of an expression
const FREE: usize = 0;
const HINT: usize = 1; // as in x as T: only for numbers
const TARGET: usize = 3; // the value is converted to this type afterwards

fn check_to(e: usize, to: usize) {
    let t = check(e, to, TARGET);
    convert_value(e, t, to);
}

// Several values of which one becomes the result
fn merge(before: usize, e: usize, t: usize, earlier: usize) -> usize {
    if before == 0 {
        return t;
    }
    let from = shallow(t);
    let to = shallow(before);
    if kind_of(from) == Y_NEVER {
        return before;
    }
    if kind_of(to) == Y_NEVER {
        return t;
    }
    if kind_of(from) == Y_OPEN && only_diverges(from) && kind_of(to) != Y_OPEN {
        return before;
    }
    let k = kind_of(from);
    let l = kind_of(to);
    if (k == Y_ITEM || k == Y_CLOSURE) && (l == Y_ITEM || l == Y_CLOSURE) && from != to {
        // two functions: both become pointers
        let inputs = call_inputs(to);
        let mut d = 0;
        if l == Y_ITEM {
            d = first_of(to);
        }
        let p = function_pointer(with_result(second_of(inputs), CALL_RESULT.get()), d);
        if earlier != 0 {
            convert_value(earlier, to, p);
        }
        if e != 0 {
            convert_value(e, from, p);
        }
        return p;
    }
    if e == 0 {
        if !unify(from, to) {
            fail(b"types of the parts differ");
        }
        return before;
    }
    if try_convert(e, from, to) {
        return before;
    }
    if earlier != 0 && try_convert(earlier, to, from) {
        return t;
    }
    convert_value(e, from, to);
    before
}

// ------ Names

fn use_type(d: usize, arguments: usize) -> usize {
    let k = definition(d);
    if k == FUNCTION {
        require_conditions(d, arguments);
        return new_type(Y_ITEM, d, arguments, 0);
    }
    if k == CONSTANT || k == STATIC {
        return normalize(put_in(type_of(d), arguments));
    }
    // a struct or variant with fields in brackets is a function
    if D_OTHER.at(d) == TUPLE_FORM {
        require_conditions(d, arguments);
        return new_type(Y_ITEM, d, arguments, 0);
    }
    defined(type_definition(d), arguments)
}

fn finish_use(e: usize, d: usize, arguments: usize) -> usize {
    N_INFO.put(e, new_use(A_DEFINITION, d, arguments));
    if definition(d) == CONSTANT && definition(D_PARENT.at(d)) == TRAIT {
        require(D_PARENT.at(d), list_before(arguments, parameter_count(D_PARENT.at(d))));
    }
    use_type(d, arguments)
}

// T::name with the type known
fn item_of_type(e: usize, t: usize, s: usize) -> usize {
    let name = segment_name(s);
    let of = known(t);
    if kind_of(of) == Y_DEFINED && definition(first_of(of)) == ENUM {
        let v = first_named(first_of(of), name);
        if v != 0 && definition(v) == VARIANT {
            return finish_use(e, v, second_of(of));
        }
    }
    if !probe_item(of, name) {
        say_type(resolved(of));
        say(b"::");
        say_name(name);
        fail_at(N_TOKEN.at(s), b": unknown name");
    }
    let d = PICK_ITEM.get();
    let owner = D_PARENT.at(d);
    let outer = list_before(PICK_LIST.get(), parameter_count(owner));
    require_owner(owner, outer);
    let arguments = lower_arguments(d, s, outer);
    finish_use(e, d, arguments)
}

fn require_owner(owner: usize, arguments: usize) {
    if definition(owner) == TRAIT {
        require(owner, arguments);
    }
}

fn unknown_name(path: usize) -> ! {
    say_context(K_CONTEXT.at(N_TOKEN.at(path)));
    say_path(path);
    fail_at(N_TOKEN.at(path), b": unknown name")
}

fn check_path(e: usize) -> usize {
    let path = N_A.at(e);
    if path == 0 {
        return open_type(ANY); // _ on the left side
    }
    if N_B.at(path) != 0 {
        let of = lower_type(N_B.at(path));
        if N_C.at(path) == 0 {
            return item_of_rest(e, of, N_A.at(path));
        }
        return check_qualified(e, path, of);
    }
    let first = N_A.at(path);
    let name = segment_name(first);
    let more = N_NEXT.at(first);
    if N_D.at(path) == 0 && K_KIND.at(N_A.at(first)) as usize == NAME {
        if more == 0 {
            let l = find_local(name, K_CONTEXT.at(N_A.at(first)));
            if l != 0 && !item_hides(name) {
                N_INFO.put(e, new_use(A_LOCAL, l, 0));
                return LO_TYPE.at(l);
            }
            let p = find_parameter(OWNER.get(), name);
            if p != 0 && has(p, IS_CONST) {
                N_INFO.put(e, new_use(A_CONSTANT_PARAMETER, p, list_of(parameter_type(p))));
                return type_of(p);
            }
        }
        if name == W_SELF_TYPE {
            let of = normalize(self_type(OWNER.get()));
            if more == 0 {
                // the struct Self as function or value
                return finish_use(e, first_of(of), second_of(of));
            }
            return item_of_rest(e, of, more);
        }
        if more != 0 {
            let p = find_parameter(OWNER.get(), name);
            if p != 0 {
                return item_of_rest(e, parameter_type(p), more);
            }
        }
    }
    let d = resolve(path, HERE.get(), VALUES);
    if d == 0 {
        unknown_name(path);
    }
    let rest = REST.get();
    if rest != 0 {
        // without such an item it is the type dyn Trait
        if definition(d) == TRAIT && has_item(d, segment_name(rest)) {
            let s = segment_before(path, rest);
            let arguments = lower_arguments(d, s, list_of(open_type(ANY)));
            return check_trait_item(e, d, arguments, rest);
        }
        let before = segment_before(path, rest);
        N_NEXT.put(before, 0);
        let of = type_with_arguments(d, before, path);
        N_NEXT.put(before, rest);
        return item_of_rest(e, of, rest);
    }
    let last = last_segment(path);
    let k = definition(d);
    if k == VARIANT {
        // the arguments stand behind the enum or the variant
        let mut s = last;
        if N_C.at(last) == 0 && more != 0 {
            s = segment_before(path, last);
        }
        return finish_use(e, d, lower_arguments(D_PARENT.at(d), s, 0));
    }
    if k == STRUCT || k == FUNCTION {
        return finish_use(e, d, lower_arguments(d, last, 0));
    }
    finish_use(e, d, 0)
}

fn item_of_rest(e: usize, first: usize, rest: usize) -> usize {
    let mut t = first;
    let mut s = rest;
    while N_NEXT.at(s) != 0 {
        t = associated_of(resolved(t), segment_name(s), s);
        s = N_NEXT.at(s);
    }
    item_of_type(e, t, s)
}

// Whether a trait or one above it has a function or constant of this name
fn has_item(of_trait: usize, name: usize) -> bool {
    if member_of(of_trait, name, VALUES) != 0 {
        return true;
    }
    let mut q = traits_above(of_trait);
    while q > 1 {
        if Q_ITEM.at(q) == 0 && member_of(Q_TRAIT.at(q), name, VALUES) != 0 {
            return true;
        }
        q = Q_NEXT.at(q);
    }
    false
}

fn check_trait_item(e: usize, of_trait: usize, arguments: usize, s: usize) -> usize {
    let d = member_of(of_trait, segment_name(s), VALUES);
    if d == 0 {
        // it may belong to a trait above
        let mut q = bounds_above_trait(of_trait);
        while q > 1 {
            if Q_ITEM.at(q) == 0 && member_of(Q_TRAIT.at(q), segment_name(s), VALUES) != 0 {
                return check_trait_item(e, Q_TRAIT.at(q), put_in_list(Q_LIST.at(q), arguments), s);
            }
            q = Q_NEXT.at(q);
        }
        fail_at(N_TOKEN.at(s), b"the trait has no such item");
    }
    require(of_trait, arguments);
    // trait Ty<I: Interner<Ty = Self>>
    let mut q = bounds_of(of_trait);
    while q > 1 {
        if Q_ITEM.at(q) != 0 {
            require_item(Q_ITEM.at(q), put_in_list(Q_LIST.at(q), arguments), put_in(Q_VALUE.at(q), arguments));
        }
        q = Q_NEXT.at(q);
    }
    let all = lower_arguments(d, s, arguments);
    finish_use(e, d, all)
}

fn bounds_above_trait(d: usize) -> usize {
    traits_above(d)
}

// <T as Trait>::name
fn check_qualified(e: usize, path: usize, of: usize) -> usize {
    let mut last = N_A.at(path);
    for _i in 1..N_C.at(path) {
        last = N_NEXT.at(last);
    }
    let item = N_NEXT.at(last);
    N_NEXT.put(last, 0);
    let d = resolve(path_without_self(path), HERE.get(), TYPES);
    N_NEXT.put(last, item);
    if d == 0 || definition(d) != TRAIT {
        fail_at(N_TOKEN.at(path), b"unknown trait");
    }
    AS_WRITTEN.set(1);
    let arguments = lower_arguments(d, last, list_of(of));
    AS_WRITTEN.set(0);
    if N_NEXT.at(item) != 0 {
        let member = member_of(d, segment_name(item), TYPES);
        let t = normalize(new_type(Y_ASSOCIATED, member, arguments, 0));
        return item_of_rest(e, t, N_NEXT.at(item));
    }
    check_trait_item(e, d, arguments, item)
}

// The struct, union or variant that a path names, as a USE node
fn case_of(path: usize, space: usize) -> usize {
    let first = N_A.at(path);
    let name = segment_name(first);
    if N_B.at(path) != 0 || N_D.at(path) == 0 && (name == W_SELF_TYPE || find_parameter(OWNER.get(), name) != 0) {
        let mut of = 0;
        let mut rest = N_NEXT.at(first);
        if N_B.at(path) != 0 {
            let n = new_node(T_PATH, path, 0, 0, N_TOKEN.at(path));
            of = lower_type(n);
            rest = 0;
        } else if name == W_SELF_TYPE {
            of = normalize(self_type(OWNER.get()));
        } else {
            of = parameter_type(find_parameter(OWNER.get(), name));
        }
        while rest != 0 {
            let t = known(of);
            if kind_of(t) == Y_DEFINED {
                let v = first_named(first_of(t), segment_name(rest));
                if v != 0 && definition(v) == VARIANT {
                    return new_use(A_DEFINITION, v, second_of(t));
                }
            }
            of = normalize(associated_of(t, segment_name(rest), rest));
            rest = N_NEXT.at(rest);
        }
        let t = known(of);
        return new_use(A_DEFINITION, first_of(t), second_of(t));
    }
    let mut d = resolve(path, HERE.get(), space);
    if d == 0 {
        d = resolve(path, HERE.get(), TYPES);
    }
    if d == 0 {
        unknown_name(path);
    }
    let rest = REST.get();
    if rest != 0 {
        // Alias::Variant
        let of = known(type_with_arguments(d, segment_before(path, rest), path));
        if kind_of(of) == Y_DEFINED {
            let v = first_named(first_of(of), segment_name(rest));
            if v != 0 && definition(v) == VARIANT {
                return new_use(A_DEFINITION, v, second_of(of));
            }
        }
        let t = known(associated_of(of, segment_name(rest), rest));
        return new_use(A_DEFINITION, first_of(t), second_of(t));
    }
    let last = last_segment(path);
    if definition(d) == VARIANT {
        let mut s = last;
        if N_C.at(last) == 0 && N_NEXT.at(first) != 0 {
            s = segment_before(path, last);
        }
        return new_use(A_DEFINITION, d, lower_arguments(D_PARENT.at(d), s, 0));
    }
    let of = known(type_with_arguments(d, last, path));
    if kind_of(of) != Y_DEFINED {
        fail_at(N_TOKEN.at(path), b"struct expected");
    }
    new_use(A_DEFINITION, first_of(of), second_of(of))
}

fn type_of_use(u: usize) -> usize {
    defined(type_definition(N_A.at(u)), N_B.at(u))
}

pub fn field_type(f: usize, arguments: usize) -> usize {
    let t = normalize(put_in(type_of(f), arguments));
    let d = body_owner(BODY.get());
    if has_associated(t) && attribute(d, b"define_opaque") != 0 {
        return open_result(d, t);
    }
    t
}

// ------ Patterns

static PATTERN_START: Number = Number::new(); // variables of the pattern at work begin here in SCOPE

fn bind_name(p: usize, t: usize, mode: usize) {
    let token = N_A.at(p);
    let name = K_VALUE.at(token);
    let context = K_CONTEXT.at(token);
    let written = N_B.at(p);
    let mut of_mode = mode;
    if written & 1 != 0 {
        of_mode = 1 + written / 2;
    } else if written == 2 {
        of_mode = 0; // mut x
    }
    N_B.put(p, of_mode); // from here on: 0 by value, 1 ref, 2 ref mut
    let mut of = t;
    if of_mode != 0 {
        of = refer(t, of_mode - 1);
    }
    for i in PATTERN_START.get()..SCOPES.get() {
        let l = SCOPE.at(i);
        if LO_NAME.at(l) == name && LO_CONTEXT.at(l) == context {
            // the same variable in another case of |
            if !unify(LO_TYPE.at(l), of) {
                mismatch(p, of, LO_TYPE.at(l));
            }
            N_INFO.put(p, l);
            return;
        }
    }
    let l = new_local(name, context, of);
    if written == 2 {
        LO_MUTABLE.put(l, 1);
    }
    N_INFO.put(p, l);
}

// A single name can be a constant or a variant without fields
fn named_value(p: usize) -> usize {
    if N_B.at(p) != 0 || N_C.at(p) != 0 {
        return 0;
    }
    let d = resolve_name(K_VALUE.at(N_A.at(p)), HERE.get(), VALUES);
    if d == 0 {
        return 0;
    }
    let k = definition(d);
    if k == CONSTANT || k == STATIC || (k == STRUCT || k == VARIANT) && D_OTHER.at(d) == UNIT_FORM {
        return d;
    }
    0
}

fn pattern_values(list: usize) -> usize {
    let mut n = 0;
    let mut p = list;
    while p != 0 {
        if !is_rest(p) {
            n += 1;
        }
        p = N_NEXT.at(p);
    }
    n
}

pub fn is_rest(p: usize) -> bool {
    node(p) == P_REST || node(p) == P_BIND && N_C.at(p) != 0 && node(N_C.at(p)) == P_REST
}

fn check_pattern_list(list: usize, types: usize, mode: usize) {
    let total = list_count(types);
    let given = pattern_values(list);
    let mut i = 0;
    let mut p = list;
    if given > total {
        fail_at(N_TOKEN.at(list), b"too many patterns");
    }
    while p != 0 {
        if is_rest(p) {
            i = total - (count(N_NEXT.at(p)));
        } else {
            check_pattern(p, list_at(types, i), mode);
            i += 1;
        }
        p = N_NEXT.at(p);
    }
}

fn check_case(p: usize, u: usize, expected: usize, mode: usize) {
    N_INFO.put(p, u);
    if !unify(type_of_use(u), expected) {
        mismatch(p, type_of_use(u), expected);
    }
    let d = N_A.at(u);
    let m = mark_list();
    let mut f = D_FIRST.at(d);
    while f != 0 {
        let t = field_type(f, N_B.at(u));
        push(t);
        f = D_NEXT.at(f);
    }
    let types = new_list(m);
    if node(p) == P_CALL {
        check_pattern_list(N_B.at(p), types, mode);
    } else {
        let mut one = N_B.at(p);
        while one != 0 {
            let f = field_named(d, token_name(N_A.at(one)));
            if f == 0 {
                fail_at(N_A.at(one), b"unknown field");
            }
            N_INFO.put(one, D_INDEX.at(f) + 1);
            check_pattern(N_B.at(one), list_at(types, D_INDEX.at(f)), mode);
            one = N_NEXT.at(one);
        }
    }
}

pub fn field_named(d: usize, name: usize) -> usize {
    let mut f = first_named(d, name);
    while f != 0 && definition(f) != FIELD {
        f = next_named(f);
    }
    f
}

// Patterns that look through references by themselves
fn looks_through(p: usize) -> bool {
    let k = node(p);
    k == P_TUPLE || k == P_CALL || k == P_STRUCT || k == P_SLICE || k == P_RANGE || k == P_BOX || k == P_DEREF
}

static PATTERN_TYPE: Number = Number::new();
static PATTERN_MODE: Number = Number::new();

// Behind the references. How many there are is noted at the pattern
fn peel(p: usize, first: usize, first_mode: usize) {
    let mut expected = known(first);
    let mut mode = first_mode;
    let mut derefs = 0;
    while kind_of(expected) == Y_REFER {
        derefs += 1;
        if mode != 1 {
            mode = 1 + second_of(expected);
        }
        expected = known(first_of(expected));
    }
    N_CHANGE.put(p, derefs);
    PATTERN_TYPE.set(expected);
    PATTERN_MODE.set(mode);
}

// What a Box or another smart pointer refers to, 0 for other types
fn smart_target(t: usize) -> usize {
    if is_box(t) {
        return first_part(second_of(t));
    }
    let d = language(b"deref");
    if kind_of(t) != Y_DEFINED || evaluate(d, list_of(t)) < BY_IMPL {
        return 0;
    }
    normalize(new_type(Y_ASSOCIATED, member_of(d, intern(b"Target"), TYPES), list_of(t), 0))
}

// A pattern for the content of smart pointers: P_BOX and P_DEREF are put around it. like: the type of the pattern as far as it is known.
// Returns the pattern itself, its type and mode are in PATTERN_TYPE and PATTERN_MODE
fn through_smart(p: usize, like: usize) -> usize {
    let mut inner = p;
    let of = shallow(like);
    loop {
        let t = PATTERN_TYPE.get();
        if kind_of(t) != Y_DEFINED || of != 0 && kind_of(of) == Y_DEFINED && first_of(of) == first_of(t) {
            return inner;
        }
        let to = smart_target(t);
        if to == 0 {
            return inner;
        }
        let copy = new_node(node(inner), N_A.at(inner), N_B.at(inner), N_C.at(inner), N_TOKEN.at(inner));
        N_INFO.put(copy, N_INFO.at(inner));
        let mut kind = P_DEREF;
        if is_box(t) {
            kind = P_BOX;
        }
        N_KIND.put(inner, kind as u8);
        N_A.put(inner, copy);
        N_B.put(inner, 0);
        N_C.put(inner, 0);
        set_type(inner, t);
        inner = copy;
        peel(inner, to, PATTERN_MODE.get());
    }
}

fn any_rest(list: usize) -> bool {
    let mut one = list;
    while one != 0 && !is_rest(one) {
        one = N_NEXT.at(one);
    }
    one != 0
}

fn check_pattern(first_pattern: usize, first: usize, first_mode: usize) {
    let mut p = first_pattern;
    place(p);
    let mut expected = shallow(first);
    let mut mode = first_mode;
    let mut k = node(p);
    let mut u = 0;
    if k == P_BIND {
        let d = named_value(p);
        if d != 0 {
            let path = path_of_token(N_A.at(p));
            N_KIND.put(p, P_PATH as u8);
            N_A.put(p, path);
            N_B.put(p, 0);
            k = P_PATH;
        }
    }
    let mut through = looks_through(p);
    if k == P_PATH {
        let e = new_node(E_PATH, N_A.at(p), 0, 0, N_TOKEN.at(p));
        let t = check_path(e);
        u = N_INFO.at(e);
        N_INFO.put(p, u);
        let what = definition(N_A.at(u));
        through = what == VARIANT || what == STRUCT;
        N_TYPE.put(p, t);
        if through {
            expected = known(expected);
        }
    }
    let mut literal = 0;
    if k == P_LITERAL {
        expected = known(expected);
        literal = check(N_A.at(p), 0, FREE);
        through = kind_of(shallow(literal)) != Y_REFER;
        if K_KIND.at(N_TOKEN.at(N_A.at(p))) as usize == BYTE_TEXT {
            // may stand for an array or a slice
            let mut of = expected;
            if kind_of(of) == Y_REFER {
                of = known(first_of(of));
            }
            if kind_of(of) == Y_SLICE {
                literal = refer(slice(Y_U8), 0);
                N_TYPE.put(N_A.at(p), literal);
            }
        }
    }
    N_CHANGE.put(p, 0);
    if through {
        let mut like = N_TYPE.at(p) * (k == P_PATH) as usize + literal;
        if k == P_CALL || k == P_STRUCT {
            let mut space = TYPES;
            if k == P_CALL {
                space = VALUES;
            }
            u = case_of(N_A.at(p), space);
            like = type_of_use(u);
        }
        peel(p, expected, mode);
        if k != P_BOX && k != P_DEREF {
            p = through_smart(p, like);
            if k == P_PATH {
                N_TYPE.put(p, like);
            }
        }
        expected = PATTERN_TYPE.get();
        mode = PATTERN_MODE.get();
    }
    if k == P_BIND {
        bind_name(p, expected, mode);
        set_type(p, expected);
        if N_C.at(p) != 0 {
            check_pattern(N_C.at(p), expected, mode);
        }
        return;
    }
    if k == P_PATH {
        if !unify(N_TYPE.at(p), expected) {
            mismatch(p, N_TYPE.at(p), expected);
        }
        set_type(p, expected);
        return;
    }
    set_type(p, expected);
    if k == P_LITERAL {
        if !unify(literal, expected) {
            mismatch(p, literal, expected);
        }
    } else if k == P_RANGE {
        if N_A.at(p) != 0 {
            check_to(N_A.at(p), expected);
        }
        if N_B.at(p) != 0 {
            check_to(N_B.at(p), expected);
        }
    } else if k == P_REFER {
        expected = known(expected);
        let mut of = 0;
        if kind_of(expected) == Y_REFER {
            of = first_of(expected);
        } else {
            of = open_type(ANY);
            if !unify(refer(of, N_B.at(p)), expected) {
                mismatch(p, refer(of, N_B.at(p)), expected);
            }
        }
        check_pattern(N_A.at(p), of, 0);
    } else if k == P_TUPLE {
        if kind_of(expected) != Y_TUPLE {
            let m = mark_list();
            for _i in 0..pattern_values(N_A.at(p)) {
                push(open_type(ANY));
            }
            let t = tuple(new_list(m));
            if !unify(t, expected) {
                mismatch(p, t, expected);
            }
            expected = shallow(expected);
        }
        check_pattern_list(N_A.at(p), second_of(expected), mode);
    } else if k == P_CALL || k == P_STRUCT {
        check_case(p, u, expected, mode);
    } else if k == P_SLICE {
        if kind_of(expected) == Y_OPEN && !any_rest(N_A.at(p)) {
            unify(new_type(Y_ARRAY, open_type(ANY), value_constant(pattern_values(N_A.at(p)), Y_USIZE), 0), expected);
            expected = shallow(expected);
            set_type(p, expected);
        }
        if kind_of(expected) != Y_SLICE && kind_of(expected) != Y_ARRAY {
            mismatch(p, slice(open_type(ANY)), expected);
        }
        let of = first_of(expected);
        let mut one = N_A.at(p);
        if !any_rest(one) && kind_of(expected) == Y_ARRAY {
            let count = value_constant(pattern_values(N_A.at(p)), Y_USIZE);
            if !unify(second_of(expected), count) {
                mismatch(p, new_type(Y_ARRAY, of, count, 0), expected);
            }
        }
        one = N_A.at(p);
        while one != 0 {
            if node(one) == P_BIND && is_rest(one) {
                let mut rest = slice(of);
                if kind_of(expected) == Y_ARRAY {
                    let total = constant_value(compute(resolved(second_of(expected))));
                    rest = new_type(Y_ARRAY, of, value_constant(total - pattern_values(N_A.at(p)), Y_USIZE), 0);
                }
                N_CHANGE.put(one, 0);
                bind_name(one, rest, mode);
                set_type(one, rest);
            } else if !is_rest(one) {
                check_pattern(one, of, mode);
            }
            one = N_NEXT.at(one);
        }
    } else if k == P_OR {
        let mut one = N_A.at(p);
        while one != 0 {
            check_pattern(one, expected, mode);
            one = N_NEXT.at(one);
        }
    } else if k == P_BOX {
        let of = open_type(ANY);
        let b = defined(language(b"owned_box"), list_of_two(of, open_type(ANY)));
        if !unify(b, expected) {
            mismatch(p, b, expected);
        }
        check_pattern(N_A.at(p), of, mode);
    } else if k == P_DEREF {
        let of = smart_target(expected);
        if of == 0 {
            mismatch(p, defined(language(b"owned_box"), 0), expected);
        }
        check_pattern(N_A.at(p), of, mode);
    }
}

fn check_new_pattern(p: usize, expected: usize) {
    let before = PATTERN_START.get();
    PATTERN_START.set(SCOPES.get());
    check_pattern(p, expected, 0);
    PATTERN_START.set(before);
}

// ------ Expressions

fn suffix_type(name: usize) -> usize {
    if name == W_NOTHING {
        return 0;
    }
    let d = primitive(name);
    if d == 0 {
        fail_name(b"unknown suffix of a number", name);
    }
    primitive_number(d) + 1
}

fn check_literal(e: usize, hint: usize) -> usize {
    let t = N_A.at(e);
    let k = K_KIND.at(t) as usize;
    let v = K_VALUE.at(t);
    if k == NAME {
        return Y_BOOL;
    }
    if k == TEXT {
        return refer(Y_STR, 0);
    }
    if k == CHARACTER {
        return Y_CHAR;
    }
    if k == BYTE {
        return Y_U8;
    }
    if k == C_TEXT {
        return refer(defined(language(b"CStr"), 0), 0);
    }
    if k == BYTE_TEXT {
        return refer(new_type(Y_ARRAY, Y_U8, value_constant(NAME_LENGTH.at(v), Y_USIZE), 0), 0);
    }
    let mut of = 0;
    if hint != 0 {
        of = shallow(hint);
    }
    if k == INTEGER {
        let s = suffix_type(L_SUFFIX.at(v));
        if s != 0 {
            return s;
        }
        if is_integer(of) {
            return of;
        }
        if of == Y_CHAR {
            return Y_U8;
        }
        if kind_of(of) == Y_POINTER || kind_of(of) == Y_FUNCTION {
            return Y_USIZE;
        }
        return open_type(AN_INTEGER);
    }
    if ends_with(v, b"f32") {
        return Y_F32;
    }
    if ends_with(v, b"f16") {
        return Y_F16;
    }
    if ends_with(v, b"f128") {
        return Y_F128;
    }
    if ends_with(v, b"f64") {
        return Y_F64;
    }
    if is_real(of) {
        return of;
    }
    open_type(A_REAL)
}

pub fn ends_with(name: usize, s: &[u8]) -> bool {
    let n = NAME_LENGTH.at(name);
    if n < s.len() {
        return false;
    }
    for i in 0..s.len() {
        if NAME_BYTES.at(NAME_START.at(name) + n - s.len() + i) != s[i] {
            return false;
        }
    }
    true
}

fn check_block(e: usize, hint: usize, mode: usize) -> usize {
    let here = HERE.get();
    if N_D.at(e) != 0 {
        HERE.set(N_D.at(e));
        D_SCOPES.put(HERE.get(), SCOPES.get() + 1);
    }
    let scope = SCOPES.get();
    let label = N_B.at(e);
    if label != 0 {
        let mut target = 0;
        if mode == TARGET {
            target = hint;
        }
        enter_loop(e, label, target);
    }
    let result = RESULT.get();
    let is_try = N_C.at(e) == W_TRY;
    let outer = TRY_RESULT.get();
    let residual = TRY_RESIDUAL.get();
    if is_try {
        RESULT.set(open_type(ANY));
        TRY_RESULT.set(RESULT.get());
        TRY_RESIDUAL.set(0);
        if mode == TARGET {
            unify(RESULT.get(), hint);
        }
    }
    let mut t = 0;
    let mut s = N_A.at(e);
    while s != 0 {
        let k = node(s);
        let last = N_NEXT.at(s) == 0;
        if k == S_LET {
            check_let(s);
        } else if k == S_MACRO {
            D_SCOPES.put(N_A.at(s), SCOPES.get() + 1);
        } else if k == S_VALUE && last && !is_try {
            if mode == TARGET && label == 0 {
                check_to(N_A.at(s), hint);
                t = hint;
                if kind_of(shallow(changed_type(N_A.at(s)))) == Y_NEVER {
                    t = Y_NEVER;
                }
            } else {
                t = check(N_A.at(s), hint, mode);
            }
        } else if k == S_VALUE && !last {
            // a block whose value is ()
            check_to(N_A.at(s), unit());
        } else {
            let of = check(N_A.at(s), 0, FREE);
            if kind_of(shallow(of)) == Y_NEVER {
                DIVERGES.set(1);
            }
            if is_try && last && k == S_VALUE {
                t = of;
            }
        }
        s = N_NEXT.at(s);
    }
    let mut last_value = 0;
    if t != 0 {
        s = N_A.at(e);
        while N_NEXT.at(s) != 0 {
            s = N_NEXT.at(s);
        }
        last_value = N_A.at(s);
    } else if DIVERGES.get() != 0 {
        t = Y_NEVER;
    } else {
        t = unit();
    }
    if is_try {
        let of_try = language(b"Try");
        let r = RESULT.get();
        if is_open(r) && TRY_RESIDUAL.get() != 0 && language(b"into_try_type") != 0 {
            let made = list_at(signature_of(language(b"into_try_type")), 1);
            unify(r, normalize(put_in(made, list_of_two(TRY_RESIDUAL.get(), t))));
        }
        TRY_RESULT.set(outer);
        TRY_RESIDUAL.set(residual);
        require(of_try, list_of(r));
        let output = normalize(new_type(Y_ASSOCIATED, member_of(of_try, intern(b"Output"), TYPES), list_of(r), 0));
        if last_value != 0 {
            convert_value(last_value, t, output);
        } else {
            unify(unit(), output);
        }
        RESULT.set(result);
        t = r;
    }
    if label != 0 {
        let l = LOOPS.get() - 1;
        if LOOP_BREAKS.at(l) != 0 {
            if kind_of(shallow(t)) != Y_NEVER {
                t = merge(LOOP_TYPE.at(l), last_value, t, 0);
            } else {
                t = LOOP_TYPE.at(l);
            }
            DIVERGES.set(0);
        }
        LOOPS.set(l);
    }
    SCOPES.set(scope);
    HERE.set(here);
    t
}

fn check_let(s: usize) {
    let p = N_A.at(s);
    let mut t = 0;
    if N_B.at(s) != 0 {
        t = normalize(lower_type(N_B.at(s)));
    }
    if N_C.at(s) != 0 {
        if t != 0 {
            check_to(N_C.at(s), t);
        } else {
            t = check(N_C.at(s), 0, FREE);
            if kind_of(shallow(t)) == Y_NEVER {
                DIVERGES.set(1);
                t = diverging_type();
            }
        }
    } else if t == 0 {
        t = open_type(ANY);
    }
    set_type(s, t);
    if N_D.at(s) > SUPER_LET {
        let diverges = DIVERGES.get();
        check_to(N_D.at(s), Y_NEVER);
        DIVERGES.set(diverges);
    }
    check_new_pattern(p, t);
}

fn enter_loop(e: usize, label: usize, t: usize) {
    let l = LOOPS.next();
    limit(l, MAX_LOOPS);
    LOOP_LABEL.put(l, label);
    LOOP_TYPE.put(l, t);
    LOOP_BREAKS.put(l, 0);
    LOOP_NODE.put(l, e);
}

fn find_loop(label: usize, token: usize) -> usize {
    let mut l = LOOPS.get();
    while l > LOOP_START.get() {
        l -= 1;
        let of = LOOP_LABEL.at(l);
        if label == 0 && node(LOOP_NODE.at(l)) != E_BLOCK {
            return l;
        }
        if label != 0 && of != 0 && K_VALUE.at(of) == K_VALUE.at(label) && K_CONTEXT.at(of) == K_CONTEXT.at(label) {
            return l;
        }
    }
    fail_at(token, b"no such loop")
}

fn check_condition(e: usize) {
    if node(e) == E_LET {
        let t = check(N_B.at(e), 0, FREE);
        check_new_pattern(N_A.at(e), t);
        set_type(e, Y_BOOL);
        return;
    }
    if node(e) == E_BINARY && N_C.at(e) == AND_AND {
        check_condition(N_A.at(e));
        check_condition(N_B.at(e));
        set_type(e, Y_BOOL);
        return;
    }
    check_to(e, Y_BOOL);
}

// The type for the parts of if and match: 0 if nothing is expected
fn branch_target(hint: usize, mode: usize) -> usize {
    if mode != TARGET || is_open(hint) {
        return 0;
    }
    hint
}

fn check_part(e: usize, target: usize, hint: usize, mode: usize, before: usize, earlier: usize) -> usize {
    if target != 0 {
        check_to(e, target);
        if kind_of(shallow(N_TYPE.at(e))) == Y_NEVER && N_CHANGE.at(e) == 0 {
            if before == 0 {
                return Y_NEVER;
            }
            return before;
        }
        return target;
    }
    let t = check(e, hint, mode);
    merge(before, e, t, earlier)
}

fn check_if(e: usize, hint: usize, mode: usize) -> usize {
    let scope = SCOPES.get();
    let target = branch_target(hint, mode);
    check_condition(N_A.at(e));
    let start = DIVERGES.get();
    if N_C.at(e) == 0 {
        check_to(N_B.at(e), unit());
        SCOPES.set(scope);
        DIVERGES.set(start);
        return unit();
    }
    let mut t = check_part(N_B.at(e), target, 0, FREE, 0, 0);
    let first = DIVERGES.get();
    SCOPES.set(scope);
    DIVERGES.set(start);
    t = check_part(N_C.at(e), target, 0, FREE, t, N_B.at(e));
    if first == 0 {
        DIVERGES.set(start);
    }
    t
}

fn check_match(e: usize, hint: usize, mode: usize) -> usize {
    let mut of = check(N_A.at(e), 0, FREE);
    if kind_of(shallow(of)) == Y_NEVER {
        DIVERGES.set(1);
        if N_B.at(e) != 0 {
            of = diverging_type();
        }
    }
    let start = DIVERGES.get();
    let target = branch_target(hint, mode);
    let mut t = 0;
    let mut all = 1;
    // all patterns first, since they tell the type of the value
    let first_scope = SCOPES.get();
    let mut arm = N_B.at(e);
    let mut earlier = 0;
    while arm != 0 {
        SCOPES.set(first_scope);
        check_new_pattern(N_A.at(arm), of);
        N_INFO.put(arm, LOCALS.get());
        // the variables are put into the scope again when the arm is checked
        N_D.put(arm, keep_scope(first_scope));
        arm = N_NEXT.at(arm);
    }
    arm = N_B.at(e);
    while arm != 0 {
        SCOPES.set(first_scope);
        let mut one = N_D.at(arm);
        while one != 0 {
            SCOPE.put(SCOPES.next(), N_A.at(one));
            one = N_NEXT.at(one);
        }
        DIVERGES.set(start);
        if N_B.at(arm) != 0 {
            check_condition(N_B.at(arm));
        }
        DIVERGES.set(start);
        t = check_part(N_C.at(arm), target, 0, FREE, t, earlier);
        if DIVERGES.get() == 0 {
            all = 0;
        }
        earlier = N_C.at(arm);
        arm = N_NEXT.at(arm);
    }
    SCOPES.set(first_scope);
    if N_B.at(e) == 0 || all == 1 {
        DIVERGES.set(1);
    } else {
        DIVERGES.set(start);
    }
    if t == 0 {
        return Y_NEVER;
    }
    t
}

fn keep_scope(start: usize) -> usize {
    let mut list = 0;
    let mut i = SCOPES.get();
    while i > start {
        i -= 1;
        let n = new_node(USE, SCOPE.at(i), 0, A_LOCAL, 0);
        N_NEXT.put(n, list);
        list = n;
    }
    list
}

fn check_loop(e: usize, hint: usize, mode: usize) -> usize {
    let k = node(e);
    let scope = SCOPES.get();
    let start = DIVERGES.get();
    let mut t = unit();
    if k == E_LOOP {
        let mut target = 0;
        if mode == TARGET {
            target = hint;
        }
        enter_loop(e, N_B.at(e), target);
        check_to(N_A.at(e), unit());
        let l = LOOPS.get() - 1;
        t = Y_NEVER;
        DIVERGES.set(1);
        if LOOP_BREAKS.at(l) != 0 {
            t = LOOP_TYPE.at(l);
            DIVERGES.set(start);
        }
    } else if k == E_WHILE {
        enter_loop(e, N_C.at(e), unit());
        check_condition(N_A.at(e));
        check_to(N_B.at(e), unit());
        DIVERGES.set(start);
    } else {
        // for: IntoIterator::into_iter, then Iterator::next
        let of = check(N_B.at(e), 0, FREE);
        let into = D_PARENT.at(language(b"into_iter"));
        let iterator = D_PARENT.at(language(b"next"));
        require(into, list_of(of));
        let iter = normalize(new_type(Y_ASSOCIATED, member_of(into, intern(b"IntoIter"), TYPES), list_of(of), 0));
        let item = normalize(new_type(Y_ASSOCIATED, member_of(iterator, intern(b"Item"), TYPES), list_of(iter), 0));
        let u = new_use(A_DEFINITION, into, list_of_two(of, iter));
        N_INFO.put(e, u);
        settle();
        enter_loop(e, N_D.at(e), unit());
        check_new_pattern(N_A.at(e), item);
        check_to(N_C.at(e), unit());
        DIVERGES.set(start);
    }
    LOOPS.set(LOOPS.get() - 1);
    SCOPES.set(scope);
    t
}

// A trait of core without a name of its own for the language
fn check_break(e: usize) -> usize {
    let l = find_loop(N_A.at(e), N_TOKEN.at(e));
    N_INFO.put(e, LOOP_NODE.at(l));
    let first = LOOP_BREAKS.at(l) == 0;
    LOOP_BREAKS.put(l, 1);
    if N_B.at(e) != 0 {
        let before = LOOP_TYPE.at(l);
        if before != 0 && !(is_open(before) && first) {
            check_to(N_B.at(e), before);
        } else {
            let t = check(N_B.at(e), before, FREE);
            // the value may hold a break itself
            if LOOP_TYPE.at(l) != 0 {
                convert_value(N_B.at(e), t, LOOP_TYPE.at(l));
            } else {
                LOOP_TYPE.put(l, t);
            }
        }
    } else if LOOP_TYPE.at(l) == 0 {
        LOOP_TYPE.put(l, unit());
    } else {
        unify(LOOP_TYPE.at(l), unit());
    }
    Y_NEVER
}

// ------ Calls

// Checks the arguments against the inputs of a function: closures last, since the others tell their types
fn check_arguments(arguments: usize, inputs: usize, hints: usize, skip: usize, more: bool) {
    let total = list_count(inputs) - skip;
    let given = count(arguments);
    if given < total || given > total && !more {
        fail(b"wrong number of arguments");
    }
    for closures in 0..2 {
        settle();
        let mut a = arguments;
        let mut i = 0;
        while a != 0 {
            let is_closure = node(a) == E_CLOSURE;
            if is_closure == (closures == 1) {
                if i >= total {
                    let t = check(a, 0, FREE);
                    let of = shallow(t);
                    if kind_of(of) == Y_ITEM {
                        call_inputs(of);
                    }
                } else {
                    let formal = list_at(inputs, i + skip);
                    let mut hint = formal;
                    if hints != 0 {
                        hint = list_at(hints, i + skip);
                    }
                    let known_hint = shallow(hint);
                    if kind_of(known_hint) == Y_STR || kind_of(known_hint) == Y_SLICE || kind_of(known_hint) == Y_OBJECT && !is_closure {
                        hint = formal;
                    }
                    let t = check(a, hint, TARGET);
                    if has_open(resolved(formal)) {
                        settle(); // what the arguments before say
                    }
                    if hint == formal || !try_convert(a, t, hint) {
                        convert_value(a, t, formal);
                    } else if !unify(hint, formal) {
                        mismatch(a, hint, formal);
                    }
                }
            }
            a = N_NEXT.at(a);
            i += 1;
        }
    }
}

// What the inputs would be if the result had the expected type
fn expected_inputs(inputs: usize, result: usize, hint: usize, mode: usize) -> usize {
    if mode != TARGET || hint == 0 || is_open(hint) {
        return 0;
    }
    let mark = mark_trail();
    let mut l = 0;
    if unify(result, hint) {
        l = resolved_list(inputs);
    }
    forget(mark);
    l
}

// f(a, 4, b) for a function that wants f::<4>(a, b), an older way that the functions for processor instructions still allow
fn move_constants(e: usize, d: usize) {
    let t = attribute(d, b"rustc_legacy_const_generics");
    let s = last_segment(N_A.at(N_A.at(e)));
    let mut constants = 0;
    let mut others = 0;
    let mut i = 0;
    let mut one = N_B.at(e);
    while one != 0 {
        let after = N_NEXT.at(one);
        N_NEXT.put(one, 0);
        let mut moved = false;
        for n in t + 1..K_VALUE.at(t) {
            moved = moved || K_KIND.at(n) as usize == INTEGER && L_LOW.at(K_VALUE.at(n)) == i;
        }
        if moved {
            constants = join(constants, new_node(E_BLOCK, new_node(S_VALUE, one, 0, 0, N_TOKEN.at(one)), 0, 0, N_TOKEN.at(one)));
        } else {
            others = join(others, one);
        }
        one = after;
        i += 1;
    }
    N_B.put(s, constants);
    N_C.put(s, 1);
    N_B.put(e, others);
}

fn check_call(e: usize, hint: usize, mode: usize) -> usize {
    let f = N_A.at(e);
    let checks = CHECKS.get();
    let mut t = check(f, 0, FREE);
    if node(f) == E_PATH && kind_of(t) == Y_ITEM && attribute(first_of(t), b"rustc_legacy_const_generics") != 0 && N_B.at(last_segment(N_A.at(f))) == 0 {
        move_constants(e, first_of(t));
        CHECKS.set(checks);
        t = check(f, 0, FREE);
    }
    let mut of = known(t);
    let mut derefs = 0;
    let mut k = kind_of(of);
    loop {
        k = kind_of(of);
        if k == Y_ITEM || k == Y_FUNCTION || k == Y_CLOSURE {
            if derefs > 0 {
                add_changes(f, deref_changes(t, derefs));
            }
            break;
        }
        if k == Y_OPEN {
            fail_at(N_TOKEN.at(e), b"type of the function must be known here");
        }
        let mut inputs = 0;
        if k != Y_REFER || derefs > 0 {
            // &f of a function f can be called as well, but f itself comes first
            inputs = overloaded_call(e, f, t, of, derefs);
        }
        if inputs != 0 {
            let result = CALL_RESULT.get();
            check_arguments(N_B.at(e), second_of(inputs), 0, 0, false);
            return result;
        }
        let to = dereferred(of);
        if to == 0 {
            say_type(resolved(of));
            fail_at(N_TOKEN.at(e), b" cannot be called");
        }
        of = known(to);
        derefs += 1;
    }
    let inputs = call_inputs(of);
    if inputs == 0 {
        fail_at(N_TOKEN.at(e), b"closure calls itself");
    }
    let result = CALL_RESULT.get();
    let mut more = false;
    if k == Y_FUNCTION {
        more = first_of(of) >= 2;
    } else if k == Y_ITEM && definition(first_of(of)) == FUNCTION {
        more = N_C.at(D_NODE.at(first_of(of))) != 0;
    }
    let hints = expected_inputs(second_of(inputs), result, hint, mode);
    place(e);
    check_arguments(N_B.at(e), second_of(inputs), hints, 0, more);
    result
}

// A call through Fn, FnMut or FnOnce. Returns the inputs, 0 if the type has none of them
fn overloaded_call(e: usize, f: usize, t: usize, of: usize, derefs: usize) -> usize {
    let words: [&[u8]; 3] = [b"fn", b"fn_mut", b"fn_once"];
    for i in 0..3 {
        let of_trait = language(words[i]);
        let m = mark_list();
        for _a in 0..count(N_B.at(e)) {
            push(open_type(ANY));
        }
        let inputs = tuple(new_list(m));
        let arguments = list_of_two(of, inputs);
        if evaluate(of_trait, arguments) != NOTHING {
            require(of_trait, arguments);
            settle();
            let output = member_of(language(b"fn_once"), intern(b"Output"), TYPES);
            let result = normalize(new_type(Y_ASSOCIATED, output, resolved_list(arguments), 0));
            CALL_RESULT.set(result);
            N_D.put(e, of_trait);
            add_changes(f, deref_changes(t, derefs));
            if i < 2 {
                add_change(f, BORROW, i, refer(of, i));
            }
            return inputs;
        }
    }
    0
}

fn check_method(e: usize, hint: usize, mode: usize) -> usize {
    let object = N_A.at(e);
    let s = N_B.at(e);
    let t = check(object, 0, FREE);
    place(e);
    let of = known(t);
    if !probe_method(of, segment_name(s)) {
        // a field that is a function is not meant: that is written (x.f)()
        settle();
        if !probe_method(of, segment_name(s)) {
            say_context(K_CONTEXT.at(N_TOKEN.at(e)));
            say_type(resolved(of));
            say(b".");
            say_name(segment_name(s));
            fail_at(N_A.at(s), b": unknown method");
        }
    }
    let d = PICK_ITEM.get();
    let picked = PICK_LIST.get();
    let of_self = PICK_SELF.get();
    add_changes(object, PICK_CHANGES.get());
    let owner = D_PARENT.at(d);
    let outer = list_before(picked, parameter_count(owner));
    let arguments = lower_arguments(d, s, outer);
    N_INFO.put(e, new_use(A_DEFINITION, d, arguments));
    let signature = normal_list(put_in_list(signature_of(d), arguments));
    if !unify(list_at(signature, 0), of_self) {
        mismatch(e, of_self, list_at(signature, 0));
    }
    require_owner(owner, outer);
    require_conditions(d, arguments);
    let last = list_count(signature) - 1;
    let result = list_at(signature, last);
    let inputs = list_before(signature, last);
    let hints = expected_inputs(inputs, result, hint, mode);
    check_arguments(N_C.at(e), inputs, hints, 1, false);
    result
}

// ------ Operators

fn is_scalar(t: usize) -> bool {
    let of = shallow(t);
    of <= LAST_SIMPLE && of != Y_STR && of != Y_NEVER || kind_of(of) == Y_OPEN && open_kind(of) != ANY
}

fn is_whole(t: usize) -> bool {
    let of = shallow(t);
    is_integer(of) || kind_of(of) == Y_OPEN && open_kind(of) == AN_INTEGER
}

fn is_numeric(t: usize) -> bool {
    let of = shallow(t);
    is_number(of) || kind_of(of) == Y_OPEN && open_kind(of) != ANY
}

pub fn operator_trait(operator: usize, assigns: bool) -> usize {
    if operator == EQUAL || operator == NOT_EQUAL {
        return language(b"eq");
    }
    if operator == LESS || operator == GREATER || operator == LESS_EQUAL || operator == GREATER_EQUAL {
        return language(b"partial_ord");
    }
    let words: [&[u8]; 10] = [b"add", b"sub", b"mul", b"div", b"rem", b"bitxor", b"bitand", b"bitor", b"shl", b"shr"];
    let mut i = 0;
    if operator >= ADD && operator <= XOR {
        i = operator - ADD;
    } else if operator == AND {
        i = 6;
    } else if operator == OR {
        i = 7;
    } else if operator == SHL {
        i = 8;
    } else {
        i = 9;
    }
    name_text(words[i]);
    if assigns {
        name_text(b"_assign");
    }
    let name = name_done();
    language_named(name)
}

pub fn is_comparison(operator: usize) -> bool {
    operator >= EQUAL && operator <= GREATER_EQUAL || operator == LESS || operator == GREATER
}

// Whether the processor does it by itself for these types
pub fn is_builtin(operator: usize, a: usize, b: usize) -> bool {
    if operator == SHL || operator == SHR {
        return is_whole(a) && is_whole(b);
    }
    if operator == AND || operator == OR || operator == XOR {
        return is_whole(a) && is_whole(b) || shallow(a) == Y_BOOL && shallow(b) == Y_BOOL;
    }
    if is_comparison(operator) {
        return is_scalar(a) && is_scalar(b);
    }
    is_numeric(a) && is_numeric(b)
}

fn check_binary(e: usize, hint: usize, mode: usize) -> usize {
    let operator = N_C.at(e);
    let a = N_A.at(e);
    let b = N_B.at(e);
    if operator == AND_AND || operator == OR_OR {
        check_to(a, Y_BOOL);
        let start = DIVERGES.get();
        check_to(b, Y_BOOL);
        DIVERGES.set(start);
        return Y_BOOL;
    }
    let mut own_hint = 0;
    let mut own_mode = FREE;
    if !is_comparison(operator) && mode != FREE && is_simple(shallow(hint)) {
        own_hint = hint; // for the numbers in it
        own_mode = HINT;
    }
    let left = check(a, own_hint, own_mode);
    let of = known(left);
    let comparison = is_comparison(operator);
    let of_trait = operator_trait(operator, false);
    if !comparison && kind_of(of) == Y_REFER && second_of(of) == 1 {
        // x + y borrows x anew
        add_change(a, DEREFER, 0, first_of(of));
        add_change(a, BORROW, 1, of);
    }
    if is_scalar(of) && of != Y_BOOL || is_simple(of) {
        // numbers: mostly both sides have the same type
        let right_hint = of;
        let shift = operator == SHL || operator == SHR;
        let mut right = 0;
        if shift {
            right = check(b, 0, FREE);
        } else {
            right = check(b, right_hint, HINT);
        }
        let other = known(right);
        if is_builtin(operator, of, other) {
            if !shift {
                if !unify(of, other) {
                    mismatch(b, other, of);
                }
            }
            if comparison {
                return Y_BOOL;
            }
            return of;
        }
        return overloaded_binary(e, of_trait, of, other, comparison);
    }
    let right = open_type(ANY);
    if comparison {
        require(of_trait, list_of_two(of, right));
        settle();
        let t = check(b, right, TARGET);
        convert_value(b, t, right);
        return Y_BOOL;
    }
    let output = overloaded_binary(e, of_trait, of, right, false);
    settle();
    let t = check(b, right, TARGET);
    convert_value(b, t, right);
    settle();
    // For numbers, also behind a reference, the type of the result is clear before that of 3 in  *x << 3  is
    let one = number_behind(of);
    let other = number_behind(right);
    if is_builtin(operator, one, other) && is_scalar(one) {
        if operator != SHL && operator != SHR {
            unify(one, other);
        }
        unify(output, one);
    }
    output
}

fn number_behind(t: usize) -> usize {
    let of = shallow(t);
    if kind_of(of) == Y_REFER {
        return shallow(first_of(of));
    }
    of
}

fn overloaded_binary(e: usize, of_trait: usize, a: usize, b: usize, comparison: bool) -> usize {
    let arguments = list_of_two(a, b);
    place(e);
    require(of_trait, arguments);
    if comparison {
        return Y_BOOL;
    }
    normalize(new_type(Y_ASSOCIATED, member_of(of_trait, intern(b"Output"), TYPES), arguments, 0))
}

fn check_assign(e: usize) -> usize {
    let a = N_A.at(e);
    let b = N_B.at(e);
    let operator = N_C.at(e);
    if operator == 0 {
        if node(a) == E_PATH && N_A.at(a) == 0 {
            return check_unpacking(e);
        }
        let t = check(a, 0, FREE);
        check_to(b, t);
        return unit();
    }
    // the right side first, as for overloaded operators
    let left = check(a, 0, FREE);
    let of = known(left);
    let of_trait = operator_trait(operator, true);
    if is_scalar(of) {
        let shift = operator == SHL || operator == SHR;
        let mut right = 0;
        if shift {
            right = check(b, 0, FREE);
        } else {
            right = check(b, of, HINT);
        }
        let other = known(right);
        if is_builtin(operator, of, other) {
            if !shift && !unify(of, other) {
                mismatch(b, other, of);
            }
            N_INFO.put(e, 1);
            return unit();
        }
        require(of_trait, list_of_two(of, other));
        return unit();
    }
    let right = open_type(ANY);
    require(of_trait, list_of_two(of, right));
    settle();
    let t = check(b, right, TARGET);
    convert_value(b, t, right);
    unit()
}

// _ = value
fn check_unpacking(e: usize) -> usize {
    set_type(N_A.at(e), unit());
    check(N_B.at(e), 0, FREE);
    unit()
}

fn check_unary(e: usize, hint: usize, mode: usize) -> usize {
    let operator = N_B.at(e);
    let a = N_A.at(e);
    if operator == MUL {
        let t = check(a, 0, FREE);
        let of = known(t);
        let to = dereferred(of);
        if to == 0 {
            say_type(resolved(of));
            fail_at(N_TOKEN.at(e), b" cannot be dereferenced");
        }
        return to;
    }
    let mut own_mode = mode;
    if mode == TARGET {
        own_mode = HINT;
    }
    let t = check(a, hint, own_mode);
    let of = known(t);
    if is_numeric(of) || operator == NOT && of == Y_BOOL {
        return of;
    }
    if kind_of(of) == Y_NEVER {
        return of;
    }
    let mut of_trait = language(b"not");
    if operator == SUB {
        of_trait = language(b"neg");
    }
    require(of_trait, list_of(of));
    normalize(new_type(Y_ASSOCIATED, member_of(of_trait, intern(b"Output"), TYPES), list_of(of), 0))
}

fn check_index(e: usize) -> usize {
    let a = N_A.at(e);
    let t = check(a, 0, FREE);
    let index = check(N_B.at(e), 0, FREE);
    let mut i = known(index);
    let mut of = known(t);
    let mut derefs = 0;
    let of_trait = language(b"index");
    let mut exact = true;
    loop {
        let k = kind_of(of);
        if (k == Y_ARRAY || k == Y_SLICE) && (i == Y_USIZE || is_whole(i) && kind_of(i) == Y_OPEN) {
            unify(i, Y_USIZE);
            add_changes(a, deref_changes(t, derefs));
            N_INFO.put(e, 1);
            return first_of(of);
        }
        let mark = mark_trail();
        // the type of the index may still be open
        if evaluate(of_trait, list_of_two(of, i)) != NOTHING {
            add_changes(a, deref_changes(t, derefs));
            require(of_trait, list_of_two(of, i));
            if !exact {
                settle();
                convert_value(N_B.at(e), index, i);
            }
            N_INFO.put(e, 2);
            let output = new_type(Y_ASSOCIATED, member_of(of_trait, intern(b"Output"), TYPES), list_of_two(of, i), 0);
            return normalize(output);
        }
        forget(mark);
        let to = dereferred(of);
        if to != 0 {
            of = known(to);
            derefs += 1;
        } else if exact {
            // once more for an index that is converted
            exact = false;
            i = open_type(ANY);
            of = known(t);
            derefs = 0;
        } else {
            break;
        }
    }
    say_type(resolved(t));
    say(b" with ");
    say_type(resolved(i));
    fail_at(N_TOKEN.at(e), b" cannot be indexed")
}

fn check_field(e: usize) -> usize {
    let a = N_A.at(e);
    let name = token_name(N_B.at(e));
    let t = check(a, 0, FREE);
    let mut of = known(t);
    let mut derefs = 0;
    loop {
        let k = kind_of(of);
        if k == Y_TUPLE {
            for i in 0..list_count(second_of(of)) {
                if is_number_name(name, i) {
                    add_changes(a, deref_changes(t, derefs));
                    N_INFO.put(e, i + 1);
                    return list_at(second_of(of), i);
                }
            }
        }
        if k == Y_DEFINED && definition(first_of(of)) != ENUM && definition(first_of(of)) != FOREIGN_TYPE {
            let f = field_named(first_of(of), name);
            if f != 0 && is_visible(f, HERE.get()) {
                add_changes(a, deref_changes(t, derefs));
                N_INFO.put(e, D_INDEX.at(f) + 1);
                return field_type(f, second_of(of));
            }
        }
        let to = dereferred(of);
        if to == 0 {
            break;
        }
        of = known(to);
        derefs += 1;
    }
    say_context(K_CONTEXT.at(N_TOKEN.at(e)));
    say_type(resolved(t));
    say(b".");
    say_name(name);
    fail_at(N_TOKEN.at(e), b": unknown field")
}

fn is_number_name(name: usize, n: usize) -> bool {
    name_number(n);
    name_done() == name
}

fn check_struct(e: usize, hint: usize, mode: usize) -> usize {
    let u = case_of(N_A.at(e), TYPES);
    N_INFO.put(e, u);
    let t = type_of_use(u);
    if mode == TARGET && !is_open(hint) {
        let mark = mark_trail();
        if !unify(t, hint) {
            forget(mark);
        }
    }
    let d = N_A.at(u);
    require_conditions(d, N_B.at(u));
    let mut one = N_B.at(e);
    while one != 0 {
        let f = field_named(d, token_name(N_A.at(one)));
        if f == 0 {
            fail_at(N_A.at(one), b"unknown field");
        }
        N_INFO.put(one, D_INDEX.at(f) + 1);
        check_to(N_B.at(one), field_type(f, N_B.at(u)));
        one = N_NEXT.at(one);
    }
    if N_C.at(e) != 0 && node(N_C.at(e)) == P_REST {
        N_C.put(e, 0);
        add_usual_values(e, d, N_B.at(u));
    }
    if N_C.at(e) != 0 {
        check_to(N_C.at(e), t);
    }
    t
}

// The constant in x: T = value of a struct
fn usual_value(f: usize) -> usize {
    if D_OTHER.at(f) == 0 {
        let c = new_definition(CONSTANT, 0, 0);
        let owner = D_PARENT.at(f);
        D_PARENT.put(c, owner);
        D_MODULE.put(c, D_MODULE.at(f));
        D_CRATE.put(c, D_CRATE.at(owner));
        D_MACROS.put(c, D_MACROS.at(f));
        D_TOKEN.put(c, D_TOKEN.at(f));
        D_NODE.put(c, D_NODE.at(f));
        D_BODY.put(c, D_BODY.at(f));
        D_OTHER.put(f, c);
    }
    D_OTHER.at(f)
}

// S { a: b, .. }: what is not given has the value in the struct
fn add_usual_values(e: usize, d: usize, arguments: usize) {
    let mut f = D_FIRST.at(d);
    while f != 0 {
        let mut one = N_B.at(e);
        while one != 0 && N_INFO.at(one) != D_INDEX.at(f) + 1 {
            one = N_NEXT.at(one);
        }
        if one == 0 {
            if D_BODY.at(f) == 0 {
                fail_name(b"field without a value", D_NAME.at(f));
            }
            let token = D_TOKEN.at(f);
            let value = new_node(E_PATH, path_of_token(token), 0, 0, token);
            set_type(value, finish_use(value, usual_value(f), arguments));
            let given = new_node(E_INITIAL, token, value, 0, token);
            N_INFO.put(given, D_INDEX.at(f) + 1);
            N_B.put(e, join(N_B.at(e), given));
        }
        f = D_NEXT.at(f);
    }
}

fn range_type(e: usize, of: usize) -> usize {
    let a = N_A.at(e);
    let b = N_B.at(e);
    if a == 0 && b == 0 {
        return defined(language(b"RangeFull"), 0);
    }
    let l = list_of(of);
    if N_C.at(e) != 0 {
        if a == 0 {
            return defined(language(b"RangeToInclusive"), l);
        }
        // its fields are private: it is made by a function
        return defined(language(b"RangeInclusive"), l);
    }
    if a == 0 {
        return defined(language(b"RangeTo"), l);
    }
    if b == 0 {
        return defined(language(b"RangeFrom"), l);
    }
    defined(language(b"Range"), l)
}

fn check_range(e: usize, hint: usize) -> usize {
    let a = N_A.at(e);
    let b = N_B.at(e);
    let mut of = 0;
    let mut expected = 0;
    if hint != 0 {
        let h = shallow(hint);
        if kind_of(h) == Y_DEFINED && list_count(second_of(h)) == 1 {
            expected = list_at(second_of(h), 0);
        }
    }
    let mut mode = TARGET;
    if expected == 0 {
        mode = FREE;
    } else if !is_open(expected) && first_of(range_type(e, expected)) == first_of(shallow(hint)) {
        if a != 0 {
            check_to(a, expected);
        }
        if b != 0 {
            check_to(b, expected);
        }
        return range_type(e, expected);
    }
    if a != 0 {
        of = check(a, expected, mode);
    }
    if b != 0 {
        if of == 0 {
            of = check(b, expected, mode);
        } else {
            let t = check(b, of, TARGET);
            of = merge(of, b, t, a);
        }
    }
    range_type(e, of)
}

fn check_array(e: usize, hint: usize) -> usize {
    let mut target = 0;
    if hint != 0 {
        let h = shallow(hint);
        if (kind_of(h) == Y_ARRAY || kind_of(h) == Y_SLICE) && !is_open(first_of(h)) {
            target = first_of(h);
        }
    }
    if node(e) == E_REPEAT {
        let mut of = target;
        if target != 0 {
            check_to(N_A.at(e), target);
        } else {
            of = check(N_A.at(e), 0, FREE);
        }
        let length = lower_constant(N_B.at(e), Y_USIZE);
        return new_type(Y_ARRAY, of, length, 0);
    }
    let mut of = 0;
    let mut one = N_A.at(e);
    let mut earlier = 0;
    while one != 0 {
        let mut one_mode = FREE;
        if of != 0 {
            one_mode = TARGET;
        }
        of = check_part(one, target, of, one_mode, of, earlier);
        earlier = one;
        one = N_NEXT.at(one);
    }
    if of == 0 {
        of = target;
        if of == 0 {
            of = open_type(ANY);
        }
    }
    new_type(Y_ARRAY, of, value_constant(count(N_A.at(e)), Y_USIZE), 0)
}

fn check_tuple(e: usize, hint: usize, mode: usize) -> usize {
    let mut hints = 0;
    if mode == TARGET && kind_of(shallow(hint)) == Y_TUPLE {
        hints = second_of(shallow(hint));
    }
    let m = mark_list();
    let mut one = N_A.at(e);
    let mut i = 0;
    while one != 0 {
        let mut t = 0;
        if i < list_count(hints) {
            t = list_at(hints, i);
            let from = check(one, t, TARGET);
            if !try_convert(one, from, t) {
                t = from;
            }
        } else {
            t = check(one, 0, FREE);
        }
        push(t);
        i += 1;
        one = N_NEXT.at(one);
    }
    tuple(new_list(m))
}

// x?
static TRY_RESULT: Number = Number::new(); // type of the innermost try block at work
static TRY_RESIDUAL: Number = Number::new(); // of the first ? in it

fn check_try(e: usize) -> usize {
    let t = check(N_A.at(e), 0, FREE);
    place(e);
    if N_B.at(e) == 1 {
        N_INFO.put(e, new_use(A_DEFINITION, language(b"from_yeet"), list_of_two(RESULT.get(), t)));
        return Y_NEVER;
    }
    let of = known(t);
    let of_try = language(b"Try");
    require(of_try, list_of(of));
    let output = normalize(new_type(Y_ASSOCIATED, member_of(of_try, intern(b"Output"), TYPES), list_of(of), 0));
    let residual = normalize(new_type(Y_ASSOCIATED, member_of(of_try, intern(b"Residual"), TYPES), list_of(of), 0));
    if RESULT.get() == TRY_RESULT.get() && TRY_RESIDUAL.get() == 0 {
        TRY_RESIDUAL.set(residual);
    }
    let from = D_PARENT.at(language(b"from_residual"));
    let arguments = list_of_two(RESULT.get(), residual);
    require(from, arguments);
    N_INFO.put(e, new_use(A_DEFINITION, from, arguments));
    if is_open(output) {
        unify(output, diverging_type()); // the way out by return is a branch too
    }
    output
}

fn check_refer(e: usize, hint: usize, mode: usize) -> usize {
    let mutable = N_B.at(e);
    let mut inner = 0;
    let mut inner_mode = FREE;
    if hint != 0 {
        let h = shallow(hint);
        if kind_of(h) == Y_REFER || kind_of(h) == Y_POINTER {
            let of = shallow(first_of(h));
            // an unsized type is only a hint, as [T] for an array
            inner = of;
            if mode != FREE && !ends_unsized(of) && is_value_expression(N_A.at(e)) {
                inner_mode = TARGET;
            } else if kind_of(of) != Y_SLICE && !(kind_of(of) == Y_OBJECT && node(N_A.at(e)) == E_CLOSURE) {
                inner = 0;
            }
        }
    }
    let t = check(N_A.at(e), inner, inner_mode);
    if N_C.at(e) != 0 {
        return pointer(t, mutable);
    }
    refer(t, mutable)
}

// [T], str, a dyn type, or something with one of them at its end
fn ends_unsized(t: usize) -> bool {
    let of = shallow(t);
    let k = kind_of(of);
    if k == Y_TUPLE && second_of(of) != 0 {
        return ends_unsized(list_at(second_of(of), list_count(second_of(of)) - 1));
    }
    if k == Y_DEFINED && definition(first_of(of)) == STRUCT && D_LAST.at(first_of(of)) != 0 {
        let last = type_of(D_LAST.at(first_of(of)));
        return kind_of(last) != Y_REFER && ends_unsized(put_in(last, second_of(of)));
    }
    k == Y_SLICE || k == Y_STR || k == Y_OBJECT
}

fn is_value_expression(e: usize) -> bool {
    let k = node(e);
    !(k == E_PATH || k == E_FIELD || k == E_INDEX || k == E_UNARY && N_B.at(e) == MUL)
}

// Which cast it is shows once the types around it are known
const MAX_CASTS: usize = 100000;
static CASTS: Number = Number::new();
static CAST_AT: Table<MAX_CASTS> = Table::new();

fn check_cast(e: usize) -> usize {
    let to = normalize(lower_type(N_B.at(e)));
    let a = N_A.at(e);
    let mut hint = 0;
    if is_numeric(shallow(to)) && node(a) == E_LITERAL || node(a) == E_CLOSURE {
        hint = to;
    }
    let from = check(a, hint, HINT);
    if has_open(resolved(from)) || has_open(resolved(to)) {
        N_INFO.put(e, to);
        limit(CASTS.get(), MAX_CASTS);
        CAST_AT.put(CASTS.next(), e);
    } else {
        finish_cast(e, to);
    }
    to
}

fn finish_cast(e: usize, to: usize) {
    let a = N_A.at(e);
    let mark = mark_trail();
    let of = known(N_TYPE.at(a));
    let target = known(to);
    let waits = WAITING.get();
    if !(is_numeric(of) && is_numeric(target)) && convert(of, target) {
        add_changes(a, CHANGED.get());
    } else {
        forget(mark);
        WAITING.set(waits);
        // pointers and numbers. *const [T] as *const _
        if kind_of(target) == Y_POINTER && is_open(shallow(first_of(target))) {
            unify(first_of(target), first_of(of));
        }
    }
}

fn finish_casts(first: usize) {
    for i in first..CASTS.get() {
        let e = CAST_AT.at(i);
        finish_cast(e, N_INFO.at(e));
        N_INFO.put(e, 0);
    }
    CASTS.set(first);
    settle();
}

// ------ Closures

pub static CLOSURES: Number = Number::new();
static D_CLOSURE_NODE: Table<MAX_DEFINITIONS> = Table::new();
pub static CL_SIGNATURE: Table<MAX_DEFINITIONS> = Table::new();
pub static CL_YIELD: Table<MAX_DEFINITIONS> = Table::new(); // type of the values of yield, 0: no generator

pub fn closure_node(d: usize) -> usize {
    D_CLOSURE_NODE.at(d)
}

// Inputs and result of a closure type
pub fn closure_signature(t: usize) -> usize {
    let l = CL_SIGNATURE.at(first_of(t));
    if CL_YIELD.at(first_of(t)) != 0 {
        return 0;
    }
    normal_list(put_in_list(l, second_of(t)))
}

pub fn generator_value(t: usize, yields: bool) -> usize {
    let d = first_of(t);
    if yields {
        return normalize(put_in(CL_YIELD.at(d), second_of(t)));
    }
    let l = CL_SIGNATURE.at(d);
    normalize(put_in(list_at(l, list_count(l) - 1), second_of(t)))
}

static WANTED_RESULT: Number = Number::new();

// The inputs that the context expects of a closure, 0 if nothing is known
fn wanted_inputs(hint: usize) -> usize {
    WANTED_RESULT.set(0);
    if hint == 0 {
        return 0;
    }
    let of = shallow(hint);
    let k = kind_of(of);
    if k == Y_FUNCTION {
        let l = second_of(of);
        WANTED_RESULT.set(list_at(l, list_count(l) - 1));
        return tuple(list_before(l, list_count(l) - 1));
    }
    if k == Y_OBJECT {
        if !is_fn_trait(first_of(of)) {
            return 0;
        }
        WANTED_RESULT.set(object_value(of, 0));
        return list_at(second_of(of), 0);
    }
    let mut inputs = 0;
    if k == Y_OPEN {
        for o in FIRST_WAIT.get()..WAITING.get() {
            if is_waiting(o) && shallow(first_part(O_LIST.at(o))) == of {
                if is_fn_trait(O_TRAIT.at(o)) {
                    inputs = normalize(resolved(list_at(O_LIST.at(o), 1)));
                    if O_ITEM.at(o) != 0 {
                        WANTED_RESULT.set(normalize(resolved(O_VALUE.at(o))));
                    }
                } else if O_ITEM.at(o) == 0 && inputs == 0 {
                    // a trait whose bounds contain Fn
                    inputs = inputs_in_bounds(traits_above(O_TRAIT.at(o)), O_LIST.at(o));
                }
            }
        }
    } else if k == Y_OPAQUE {
        inputs = inputs_in_bounds(traits_above(first_of(of)), second_of(of));
    }
    inputs
}

fn inputs_in_bounds(list: usize, inside: usize) -> usize {
    let mut inputs = 0;
    let mut q = list;
    while q > 1 {
        if is_fn_trait(Q_TRAIT.at(q)) {
            inputs = normalize(put_in(list_at(Q_LIST.at(q), 1), inside));
            if Q_ITEM.at(q) != 0 {
                WANTED_RESULT.set(normalize(put_in(Q_VALUE.at(q), inside)));
            }
        }
        q = Q_NEXT.at(q);
    }
    inputs
}

fn check_closure(e: usize, hint: usize) -> usize {
    let d = new_definition(CLOSURE, 0, 0);
    D_PARENT.put(d, OWNER.get());
    D_MODULE.put(d, HERE.get());
    D_CRATE.put(d, CRATE.get());
    D_TOKEN.put(d, N_TOKEN.at(e));
    D_CLOSURE_NODE.put(d, e);
    N_INFO.put(e, d);
    D_INDEX.put(d, BODY.get());
    let wanted = wanted_inputs(hint);
    let wanted_result = WANTED_RESULT.get();
    let mut parts = 0;
    if wanted != 0 && kind_of(shallow(wanted)) == Y_TUPLE {
        parts = second_of(shallow(wanted));
    }
    let m = mark_list();
    let mut a = N_A.at(e);
    let mut i = 0;
    while a != 0 {
        let mut t = 0;
        if i < list_count(parts) && list_count(parts) == count(N_A.at(e)) {
            t = list_at(parts, i);
        }
        if N_B.at(a) != 0 {
            let written = normalize(lower_type(N_B.at(a)));
            if t != 0 && !unify(written, t) {
                mismatch(a, t, written);
            }
            t = written;
        }
        if t == 0 {
            t = open_type(ANY);
        }
        push(t);
        i += 1;
        a = N_NEXT.at(a);
    }
    let mut result = 0;
    if N_B.at(e) != 0 {
        result = normalize(lower_type(N_B.at(e)));
        if wanted_result != 0 {
            unify(result, wanted_result);
        }
    } else if wanted_result != 0 {
        result = wanted_result;
    } else {
        result = open_type(ANY);
    }
    let inputs = new_list(m);
    CL_SIGNATURE.put(d, with_result(inputs, result));
    limit(CLOSURES.get(), MAX_DEFINITIONS);
    CLOSURE_AT.put(CLOSURES.next(), d);
    // the body, with everything of the function around it still in scope
    let scope = SCOPES.get();
    let body = BODY.get();
    let outer_result = RESULT.get();
    let outer_diverges = DIVERGES.get();
    let outer_loops = LOOP_START.get();
    BODY.set(d);
    RESULT.set(result);
    DIVERGES.set(0);
    LOOP_START.set(LOOPS.get());
    a = N_A.at(e);
    i = 0;
    while a != 0 {
        check_new_pattern(N_A.at(a), list_at(inputs, i));
        i += 1;
        a = N_NEXT.at(a);
    }
    check_to(N_C.at(e), result);
    if kind_of(shallow(N_TYPE.at(N_C.at(e)))) == Y_NEVER && is_open(result) {
        unify(result, diverging_type());
    }
    BODY.set(body);
    RESULT.set(outer_result);
    DIVERGES.set(outer_diverges);
    LOOP_START.set(outer_loops);
    SCOPES.set(scope);
    new_type(Y_CLOSURE, d, identity(d), 0)
}

static CLOSURE_AT: Table<MAX_DEFINITIONS> = Table::new();

// Whether there is a closure in these types whose inputs or result are not known yet
pub fn any_open_closure(l: usize) -> bool {
    if CLOSURES.get() == 0 {
        return false;
    }
    for i in 0..list_count(l) {
        if has_open_closure(list_at(l, i)) {
            return true;
        }
    }
    false
}

fn has_open_closure(t: usize) -> bool {
    let k = kind_of(t);
    if k == Y_REFER || k == Y_POINTER || k == Y_SLICE || k == Y_ARRAY {
        return has_open_closure(first_of(t));
    }
    k == Y_CLOSURE && list_has(resolved_list(CL_SIGNATURE.at(first_of(t))), HAS_OPEN) || (k == Y_DEFINED || k == Y_TUPLE) && any_open_closure(second_of(t))
}

fn check_yield(e: usize) -> usize {
    let d = BODY.get();
    if CL_YIELD.at(d) == 0 {
        CL_YIELD.put(d, open_type(ANY));
    }
    if N_A.at(e) != 0 {
        check_to(N_A.at(e), CL_YIELD.at(d));
    } else {
        unify(CL_YIELD.at(d), unit());
    }
    // what resume passes in
    let l = CL_SIGNATURE.at(d);
    if list_count(l) > 1 {
        return list_at(l, 0);
    }
    unit()
}

// ------

fn check(e: usize, hint: usize, mode: usize) -> usize {
    place(e);
    let t = check_kind(e, hint, mode);
    if kind_of(shallow(t)) == Y_NEVER {
        DIVERGES.set(1);
    }
    set_type(e, t);
    t
}

fn check_kind(e: usize, hint: usize, mode: usize) -> usize {
    let k = node(e);
    if k == E_LITERAL {
        return check_literal(e, hint);
    }
    if k == E_PATH {
        return check_path(e);
    }
    if k == E_UNARY {
        return check_unary(e, hint, mode);
    }
    if k == E_BINARY {
        return check_binary(e, hint, mode);
    }
    if k == E_ASSIGN {
        return check_assign(e);
    }
    if k == E_CAST {
        return check_cast(e);
    }
    if k == E_REFER {
        return check_refer(e, hint, mode);
    }
    if k == E_CALL {
        return check_call(e, hint, mode);
    }
    if k == E_METHOD {
        return check_method(e, hint, mode);
    }
    if k == E_FIELD {
        return check_field(e);
    }
    if k == E_INDEX {
        return check_index(e);
    }
    if k == E_RANGE {
        return check_range(e, hint);
    }
    if k == E_TUPLE {
        return check_tuple(e, hint, mode);
    }
    if k == E_ARRAY || k == E_REPEAT {
        return check_array(e, hint);
    }
    if k == E_STRUCT {
        return check_struct(e, hint, mode);
    }
    if k == E_BLOCK {
        return check_block(e, hint, mode);
    }
    if k == E_IF {
        return check_if(e, hint, mode);
    }
    if k == E_LET {
        check_condition(e);
        return Y_BOOL;
    }
    if k == E_WHILE || k == E_LOOP || k == E_FOR {
        return check_loop(e, hint, mode);
    }
    if k == E_MATCH {
        return check_match(e, hint, mode);
    }
    if k == E_CLOSURE {
        return check_closure(e, hint);
    }
    if k == E_RETURN {
        if N_A.at(e) != 0 {
            check_to(N_A.at(e), RESULT.get());
        } else {
            unify(RESULT.get(), unit());
        }
        return Y_NEVER;
    }
    if k == E_BREAK {
        return check_break(e);
    }
    if k == E_CONTINUE {
        N_INFO.put(e, LOOP_NODE.at(find_loop(N_A.at(e), N_TOKEN.at(e))));
        return Y_NEVER;
    }
    if k == E_TRY {
        return check_try(e);
    }
    if k == E_YIELD {
        return check_yield(e);
    }
    if k == E_BOX {
        let mut inner = 0;
        if hint != 0 && is_box(shallow(hint)) {
            inner = shallow(list_at(second_of(shallow(hint)), 0));
            let of_parts = node(N_A.at(e)) == E_ARRAY || node(N_A.at(e)) == E_REPEAT;
            if kind_of(inner) == Y_OBJECT || kind_of(inner) == Y_STR || kind_of(inner) == Y_SLICE && !of_parts {
                inner = 0;
            }
        }
        let mut own_mode = TARGET;
        if inner == 0 {
            own_mode = FREE;
        }
        let of = check(N_A.at(e), inner, own_mode);
        return defined(language(b"owned_box"), list_of_two(of, default_type(language(b"owned_box"), D_NEXT.at(own_parameters(language(b"owned_box"))))));
    }
    if k == E_BUILTIN && is_name(K_VALUE.at(N_A.at(e)), b"offset_of") {
        set_type(N_C.at(e), lower_type(N_B.at(e)));
        return Y_USIZE;
    }
    fail_at(N_TOKEN.at(e), b"expression not supported")
}

// ------ Bodies

pub static B_STATE: Bytes<MAX_DEFINITIONS> = Bytes::new(); // 1: at work, 2: checked

fn finish_types(first: usize, first_local: usize) {
    for i in first..CHECKS.get() {
        let n = CHECKED.at(i);
        if node(n) == USE {
            let l = normal_list(resolved_list(N_B.at(n)));
            if list_has(l, HAS_OPEN) {
                say_definition(N_A.at(n));
                say_types(l);
                fail(b": arguments could not be found");
            }
            N_B.put(n, l);
        } else {
            let t = normalize(resolved(N_TYPE.at(n)));
            if has_open(t) {
                place(n);
                say_context(K_CONTEXT.at(N_TOKEN.at(n)));
                say_type(t);
                fail(b": type could not be found");
            }
            N_TYPE.put(n, t);
        }
    }
    for l in first_local + 1..LOCALS.get() + 1 {
        LO_TYPE.put(l, normalize(resolved(LO_TYPE.at(l))));
    }
}

// Numbers without a known type are i32 and f64, what never comes to be is ()
fn use_defaults(first_open: usize) {
    for v in first_open..OPENS.get() {
        let t = new_type(Y_OPEN, v, 0, 0);
        if shallow(t) == t {
            let kind = open_kind(t);
            if kind == AN_INTEGER {
                unify(t, Y_I32);
            } else if kind == A_REAL {
                unify(t, Y_F64);
            }
        }
    }
    settle();
    for v in first_open..OPENS.get() {
        let t = new_type(Y_OPEN, v, 0, 0);
        if shallow(t) == t && diverges(t) {
            if EDITION.get() < 2024 {
                unify(t, unit());
            } else {
                unify(t, Y_NEVER);
            }
        }
    }
}

fn read_tree(d: usize) {
    if D_TREE.at(d) == 0 {
        if D_BODY.at(d) == 0 {
            say_definition(d);
            fail(b" has no body");
        }
        P.set(D_BODY.at(d));
        SPLIT.set(0);
        if definition(d) == FUNCTION {
            let block = read_block();
            D_TREE.put(d, block);
        } else {
            let e = expression();
            D_TREE.put(d, e);
        }
        HERE.set(D_MODULE.at(d));
    }
}

// The bodies that hold impl blocks are read before any other is checked
static EARLY_DONE: Number = Number::new();

pub fn read_early_bodies() {
    while EARLY_DONE.get() < EARLY.get() {
        let d = EARLY_AT.at(EARLY_DONE.next());
        go_to(d);
        read_tree(d);
        go_back();
    }
}

// Reads and checks the body of a function, constant or static. Its tree with types is D_TREE
pub fn check_body(d: usize) {
    if B_STATE.at(d) == 2 {
        return;
    }
    if B_STATE.at(d) == 1 {
        say_definition(d);
        fail(b" needs itself");
    }
    B_STATE.put(d, 1);
    let worked = work_on(d);
    go_to(d);
    read_tree(d);
    read_early_bodies();
    IN_BODY.set(1);
    let environment = ENVIRONMENT.get();
    let exact = EXACT.get();
    let opens = OPENS.get();
    let trail = mark_trail();
    let first_wait = FIRST_WAIT.get();
    let scope_start = SCOPE_START.get();
    let checks = CHECKS.get();
    let casts = CASTS.get();
    let body = BODY.get();
    let result = RESULT.get();
    let diverging = DIVERGES.get();
    let loop_start = LOOP_START.get();
    let closures = CLOSURES.get();
    let first_local = LOCALS.get();
    let pattern_start = PATTERN_START.get();
    EXACT.set(0);
    ENVIRONMENT.set(environment_of(d));
    FIRST_WAIT.set(WAITING.get());
    SCOPE_START.set(SCOPES.get());
    LOOP_START.set(LOOPS.get());
    BODY.set(d);
    DIVERGES.set(0);
    if definition(d) == FUNCTION {
        let l = normal_list(signature_of(d));
        let last = list_count(l) - 1;
        RESULT.set(open_result(d, list_at(l, last)));
        let mut a = N_A.at(D_NODE.at(d));
        let mut i = 0;
        let defines = attribute(d, b"define_opaque") != 0 || definition(D_PARENT.at(d)) == IMPL;
        while a != 0 {
            let mut t = list_at(l, i);
            if defines {
                t = open_result(d, t);
            }
            check_new_pattern(N_A.at(a), t);
            i += 1;
            a = N_NEXT.at(a);
        }
    } else {
        RESULT.set(normalize(type_of(d)));
    }
    check_to(D_TREE.at(d), RESULT.get());
    settle();
    use_defaults(opens);
    finish_casts(casts);
    use_defaults(opens);
    // the inner closures come last
    let mut i = CLOSURES.get();
    while i > closures {
        i -= 1;
        find_captures(CLOSURE_AT.at(i));
    }
    settle();
    let waits = settle_waiting(FIRST_WAIT.get(), true);
    if waits == UNCLEAR {
        for o in FIRST_WAIT.get()..WAITING.get() {
            if is_waiting(o) {
                say_condition(o);
                fail(b": could not be decided");
            }
        }
    }
    finish_types(checks, first_local);
    for i in closures..CLOSURES.get() {
        let c = CLOSURE_AT.at(i);
        CL_SIGNATURE.put(c, normal_list(resolved_list(CL_SIGNATURE.at(c))));
        if CL_YIELD.at(c) != 0 {
            CL_YIELD.put(c, normalize(resolved(CL_YIELD.at(c))));
        }
    }
    keep_hidden_types(d, RESULT.get());
    WAITING.set(FIRST_WAIT.get());
    CLOSURES.set(closures);
    PATTERN_START.set(pattern_start);
    LOOP_START.set(loop_start);
    DIVERGES.set(diverging);
    RESULT.set(result);
    BODY.set(body);
    CHECKS.set(checks);
    SCOPES.set(SCOPE_START.get());
    SCOPE_START.set(scope_start);
    FIRST_WAIT.set(first_wait);
    forget(trail);
    OPENS.set(opens);
    EXACT.set(exact);
    ENVIRONMENT.set(environment);
    go_back();
    work_on(worked);
    B_STATE.put(d, 2);
}

// ------ impl Trait as result: an open type in the body of its function

const MAX_HIDDEN: usize = 1000;
static HIDDEN: Number = Number::new();
static HIDDEN_AT: Table<MAX_HIDDEN> = Table::new();
static HIDDEN_OPEN: Table<MAX_HIDDEN> = Table::new();
static HIDDEN_OF: Table<MAX_HIDDEN> = Table::new();
static HIDDEN_LIST: Table<MAX_HIDDEN> = Table::new(); // the arguments it has in the function
static D_HIDDEN: Table<MAX_DEFINITIONS> = Table::new();

fn opaque_owner(d: usize) -> usize {
    let mut owner = D_PARENT.at(d);
    while definition(owner) == OPAQUE {
        owner = D_PARENT.at(owner);
    }
    if definition(owner) == ALIAS && definition(D_PARENT.at(owner)) == IMPL {
        // the first function of the impl with this type in its inputs or result
        let exact = EXACT.get();
        EXACT.set(0);
        let mut f = D_FIRST.at(D_PARENT.at(owner));
        while f != 0 && !(definition(f) == FUNCTION && any_mentions(normal_list(signature_of(f)), d)) {
            f = D_NEXT.at(f);
        }
        EXACT.set(exact);
        return f;
    }
    if definition(owner) == ALIAS {
        // the first function of its module with define_opaque(name)
        return definer(D_MODULE.at(owner), owner);
    }
    owner
}

fn definer(place: usize, alias: usize) -> usize {
    let mut f = D_FIRST.at(place);
    while f != 0 && !defines(f, alias) {
        let mut inside = 0;
        if definition(f) == IMPL {
            inside = definer(f, alias);
        }
        if inside != 0 {
            return inside;
        }
        f = D_NEXT.at(f);
    }
    f
}

fn defines(f: usize, alias: usize) -> bool {
    let t = attribute(f, b"define_opaque");
    if t == 0 || D_MODULE.at(f) != D_MODULE.at(alias) {
        return false;
    }
    for i in t..K_VALUE.at(t) {
        if K_KIND.at(i) as usize == NAME && K_VALUE.at(i) == D_NAME.at(alias) {
            return true;
        }
    }
    false
}

// Whether the opaque type d is a part of the type
fn mentions(t: usize, d: usize) -> bool {
    if !has_associated(t) {
        return false;
    }
    let k = kind_of(t);
    if k == Y_REFER || k == Y_POINTER || k == Y_SLICE || k == Y_ARRAY || k == Y_LIMITED {
        return mentions(first_of(t), d);
    }
    k == Y_OPAQUE && first_of(t) == d || any_mentions(second_of(t), d)
}

fn any_mentions(l: usize, d: usize) -> bool {
    for i in 0..list_count(l) {
        if mentions(list_at(l, i), d) {
            return true;
        }
    }
    false
}

fn hides(f: usize, d: usize) -> bool {
    let owner = D_PARENT.at(d);
    if definition(owner) == ALIAS && definition(D_PARENT.at(owner)) == IMPL {
        return D_PARENT.at(f) == D_PARENT.at(owner);
    }
    opaque_owner(d) == f || definition(owner) == ALIAS && defines(f, owner)
}

// A type of the function in the parameters of the opaque type
fn from_inside(t: usize, h: usize) -> usize {
    let own = identity(HIDDEN_AT.at(h));
    let given = HIDDEN_LIST.at(h);
    if given == own {
        return t;
    }
    let all = identity(HIDDEN_OF.at(h));
    let m = mark_list();
    for i in 0..list_count(all) {
        let mut one = list_at(all, i);
        for j in 0..list_count(given) {
            if resolved(list_at(given, j)) == one {
                one = list_at(own, j);
                break;
            }
        }
        push(one);
    }
    put_in(t, new_list(m))
}

fn open_result(d: usize, t: usize) -> usize {
    if !has_associated(t) {
        return t;
    }
    let k = kind_of(t);
    if k == Y_OPAQUE && hides(d, first_of(t)) {
        for i in 0..HIDDEN.get() {
            if HIDDEN_AT.at(i) == first_of(t) && HIDDEN_OF.at(i) == d {
                return HIDDEN_OPEN.at(i);
            }
        }
        let open = open_type(ANY);
        let h = HIDDEN.next();
        HIDDEN_AT.put(h, first_of(t));
        HIDDEN_OPEN.put(h, open);
        HIDDEN_OF.put(h, d);
        HIDDEN_LIST.put(h, second_of(t));
        let mut q = traits_above(first_of(t));
        while q > 1 {
            // Self is the open type
            let bound = put_in_list(Q_LIST.at(q), second_of(t));
            let m = mark_list();
            for i in 0..list_count(bound) {
                push(open_result(d, list_at(bound, i)));
            }
            let l = new_list(m);
            if Q_ITEM.at(q) == 0 {
                require(Q_TRAIT.at(q), l);
            } else {
                require_item(Q_ITEM.at(q), l, open_result(d, put_in(Q_VALUE.at(q), second_of(t))));
            }
            q = Q_NEXT.at(q);
        }
        return open;
    }
    if k == Y_ASSOCIATED {
        let m = mark_list();
        for i in 0..list_count(second_of(t)) {
            let part = open_result(d, list_at(second_of(t), i));
            push(part);
        }
        return normalize(new_type(k, first_of(t), new_list(m), 0));
    }
    if k == Y_REFER || k == Y_POINTER || k == Y_SLICE || k == Y_ARRAY || k == Y_LIMITED {
        return new_type(k, open_result(d, first_of(t)), second_of(t), 0);
    }
    if k == Y_DEFINED || k == Y_TUPLE || k == Y_FUNCTION || k == Y_OBJECT {
        let m = mark_list();
        for i in 0..list_count(second_of(t)) {
            let part = open_result(d, list_at(second_of(t), i));
            push(part);
        }
        return new_type(k, first_of(t), new_list(m), third_of(t));
    }
    t
}

fn keep_hidden_types(d: usize, _result: usize) {
    while HIDDEN.get() > 0 && HIDDEN_OF.at(HIDDEN.get() - 1) == d {
        let h = HIDDEN.get() - 1;
        D_HIDDEN.put(HIDDEN_AT.at(h), from_inside(normalize(resolved(HIDDEN_OPEN.at(h))), h));
        HIDDEN.set(h);
    }
}

fn general_result(l: usize) -> usize {
    list_at(l, list_count(l) - 1)
}

// What stands in the type t at the place where the type with the opaque type d has it, 0 if d is not there
fn part_at(with: usize, t: usize, d: usize) -> usize {
    let k = kind_of(with);
    if k == Y_OPAQUE && first_of(with) == d {
        return t;
    }
    if k != kind_of(t) {
        return 0;
    }
    if k == Y_REFER || k == Y_POINTER || k == Y_SLICE || k == Y_ARRAY || k == Y_LIMITED {
        return part_at(first_of(with), first_of(t), d);
    }
    let l = second_of(with);
    if (k == Y_DEFINED || k == Y_TUPLE || k == Y_FUNCTION) && list_count(l) == list_count(second_of(t)) {
        for i in 0..list_count(l) {
            let part = part_at(list_at(l, i), list_at(second_of(t), i), d);
            if part != 0 {
                return part;
            }
        }
    }
    0
}

// The type behind impl Trait
pub fn hidden_type(d: usize, arguments: usize) -> usize {
    let owner = opaque_owner(d);
    if owner != 0 && definition(D_PARENT.at(owner)) == TRAIT && definition(owner) == FUNCTION {
        // the function of the impl says it
        let f = target_of(owner, arguments);
        if FUN_KIND.at(f) as usize == F_BODY && FUN_OF.at(f) != owner {
            let l = signature_types(f);
            let general = signature_of(owner);
            let t = part_at(general_result(general), general_result(l), d);
            if t != 0 {
                return t;
            }
        }
    }
    if D_HIDDEN.at(d) == 0 {
        check_body(opaque_owner(d));
    }
    if D_HIDDEN.at(d) == 0 {
        say_definition(d);
        fail(b": type behind impl Trait is unknown");
    }
    put_in(D_HIDDEN.at(d), arguments)
}
