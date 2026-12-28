// Which impl belongs to a type
use crate::*;

// Result of a choice
pub const NOTHING: usize = 0;
pub const UNCLEAR: usize = 1; // more has to be found out first
pub const BY_IMPL: usize = 2;
pub const BY_BOUND: usize = 3; // a condition of the function at work, or a bound of an associated type
pub const BY_LANGUAGE: usize = 4;
pub const BY_OBJECT: usize = 5;

pub static ENVIRONMENT: Number = Number::new(); // bounds that hold in the function at work, 1: none
pub static EXACT: Number = Number::new(); // 1: all types are known, so impl Trait shows what it is and default items count

pub static CHOSEN_IMPL: Number = Number::new();
pub static CHOSEN_LIST: Number = Number::new(); // arguments of the impl

static T_SIZED: Number = Number::new();
static T_COPY: Number = Number::new();
static T_CLONE: Number = Number::new();
static T_FN: Number = Number::new();
static T_FN_MUT: Number = Number::new();
static T_FN_ONCE: Number = Number::new();
static T_POINTEE: Number = Number::new();
static T_FREEZE: Number = Number::new();
static T_DISCRIMINANT: Number = Number::new();
static T_GENERATOR: Number = Number::new();
static T_UNSIZE: Number = Number::new();
static T_COERCE: Number = Number::new();
static T_ANY_SIZE: Number = Number::new();
static T_SIZE_AT_WORK: Number = Number::new();
static T_ENDS: Number = Number::new();
static T_AS_TUPLE: Number = Number::new();
static T_FUNCTION_POINTER: Number = Number::new();

pub fn start_traits() {
    T_SIZED.set(language(b"sized"));
    T_COPY.set(language(b"copy"));
    T_CLONE.set(language(b"clone"));
    T_FN.set(language(b"fn"));
    T_FN_MUT.set(language(b"fn_mut"));
    T_FN_ONCE.set(language(b"fn_once"));
    T_POINTEE.set(language(b"pointee_trait"));
    T_FREEZE.set(language(b"freeze"));
    T_DISCRIMINANT.set(language(b"discriminant_kind"));
    T_GENERATOR.set(language(b"coroutine"));
    T_UNSIZE.set(language(b"unsize"));
    T_COERCE.set(language(b"coerce_unsized"));
    T_ANY_SIZE.set(language(b"pointee_sized"));
    T_SIZE_AT_WORK.set(language(b"meta_sized"));
    T_ENDS.set(language(b"destruct"));
    T_AS_TUPLE.set(language(b"tuple_trait"));
    T_FUNCTION_POINTER.set(language(b"fn_ptr_trait"));
}

pub fn is_fn_trait(d: usize) -> bool {
    d == T_FN.get() || d == T_FN_MUT.get() || d == T_FN_ONCE.get()
}

// ------ Bounds that hold here

fn already(list: usize, of_trait: usize, arguments: usize, item: usize) -> bool {
    let mut q = list;
    while q > 1 {
        if Q_TRAIT.at(q) == of_trait && Q_LIST.at(q) == arguments && Q_ITEM.at(q) == item {
            return true;
        }
        q = Q_NEXT.at(q);
    }
    false
}

// The bound and all that follow from the traits above
fn with_above(list: usize, of_trait: usize, arguments: usize, item: usize, value: usize) -> usize {
    if already(list, of_trait, arguments, item) {
        return list;
    }
    let mut result = new_bound(of_trait, arguments, item, value, list);
    if item == 0 {
        let mut q = traits_above(of_trait);
        while q > 1 {
            result = with_above(result, Q_TRAIT.at(q), put_in_list(Q_LIST.at(q), arguments), Q_ITEM.at(q), put_in(Q_VALUE.at(q), arguments));
            q = Q_NEXT.at(q);
        }
        // conditions of the trait itself, as where Self::Item: B
        q = bounds_of(of_trait);
        while q > 1 {
            if kind_of(first_part(Q_LIST.at(q))) != Y_PARAMETER {
                result = with_above(result, Q_TRAIT.at(q), put_in_list(Q_LIST.at(q), arguments), Q_ITEM.at(q), put_in(Q_VALUE.at(q), arguments));
            }
            q = Q_NEXT.at(q);
        }
    }
    result
}

// The list with its associated types replaced, unless that leaves something open
fn settled_list(l: usize) -> usize {
    let mark = mark_trail();
    let opens = OPENS.get();
    let waits = WAITING.get();
    let mut result = normal_list(l);
    settle_waiting(waits, false);
    result = normal_list(resolved_list(result));
    if list_has(result, HAS_OPEN) {
        result = l;
    }
    WAITING.set(waits);
    forget(mark);
    OPENS.set(opens);
    result
}

static D_ENVIRONMENT: Table<MAX_DEFINITIONS> = Table::new();

pub fn environment_of(d: usize) -> usize {
    if D_ENVIRONMENT.at(d) != 0 {
        return D_ENVIRONMENT.at(d);
    }
    let mut list = 1;
    let mut owner = d;
    while owner != 0 {
        if definition(owner) == TRAIT {
            list = with_above(list, owner, identity(owner), 0, 0);
        }
        let mut q = bounds_of(owner);
        while q > 1 {
            list = with_above(list, Q_TRAIT.at(q), Q_LIST.at(q), Q_ITEM.at(q), Q_VALUE.at(q));
            q = Q_NEXT.at(q);
        }
        owner = generic_parent(owner);
    }
    let before = ENVIRONMENT.get();
    let mut plain = true;
    let mut q = list;
    while q > 1 {
        plain = plain && !list_has(Q_LIST.at(q), HAS_ASSOCIATED);
        q = Q_NEXT.at(q);
    }
    if !plain {
        // T::Item: B, where T::Item is fixed by another bound
        ENVIRONMENT.set(list);
        let mut changed = 1;
        q = list;
        while q > 1 {
            changed = new_bound(Q_TRAIT.at(q), settled_list(Q_LIST.at(q)), Q_ITEM.at(q), Q_VALUE.at(q), changed);
            q = Q_NEXT.at(q);
        }
        list = changed;
    }
    ENVIRONMENT.set(before);
    D_ENVIRONMENT.put(d, list);
    list
}

// ------ Choosing

const MAX_CANDIDATES: usize = 100000;
static CANDIDATE: Table<MAX_CANDIDATES> = Table::new();
static SURE: Table<MAX_CANDIDATES> = Table::new(); // UNCLEAR: it depends on what is still open
static CANDIDATES: Number = Number::new();
static TRAIT_DEPTH: Number = Number::new();
const DEEPEST: usize = 60;
static ASKED: Table<1000> = Table::new(); // arguments at each depth, against circles
static ASKED_TRAIT: Table<1000> = Table::new();

// The conditions of the function at work hold for its own parameters: nothing is put in
pub fn placed_list(l: usize, inside: usize) -> usize {
    if inside == 0 {
        return l;
    }
    put_in_list(l, inside)
}

// Whether the bound list of the function at work has a fitting one. Keeps what it finds
fn choose_bound(list: usize, inside: usize, of_trait: usize, arguments: usize) -> usize {
    let mut found = 0;
    let mut found_list = 0;
    let mut q = list;
    while q > 1 {
        if Q_TRAIT.at(q) == of_trait && Q_ITEM.at(q) == 0 {
            let given = placed_list(Q_LIST.at(q), inside);
            let mark = mark_trail();
            let waits = WAITING.get();
            let same = unify_bounds(given, arguments, inside != 0);
            WAITING.set(waits);
            forget(mark);
            if same {
                if given == arguments {
                    return BY_BOUND;
                }
                if found != 0 && resolved_list(found_list) != resolved_list(given) {
                    return UNCLEAR;
                }
                found = q;
                found_list = given;
            }
        }
        q = Q_NEXT.at(q);
    }
    if found == 0 {
        return NOTHING;
    }
    unify_bounds(found_list, arguments, inside != 0);
    BY_BOUND
}

// Self is an associated or opaque type: its own bounds, and what follows from them
static ABOVE: Table<MAX_DEFINITIONS> = Table::new();

pub fn bounds_above(d: usize) -> usize {
    if ABOVE.at(d) == 0 {
        let mut list = 1;
        let mut q = traits_above(d);
        while q > 1 {
            list = with_above(list, Q_TRAIT.at(q), Q_LIST.at(q), Q_ITEM.at(q), Q_VALUE.at(q));
            q = Q_NEXT.at(q);
        }
        ABOVE.put(d, list);
    }
    ABOVE.at(d)
}

// T: Sized, or what demands it, among the bounds at work
fn is_known_sized(t: usize) -> bool {
    let mut q = ENVIRONMENT.get();
    while q > 1 {
        if Q_TRAIT.at(q) == T_SIZED.get() && resolved(first_part(Q_LIST.at(q))) == resolved(t) {
            return true;
        }
        q = Q_NEXT.at(q);
    }
    false
}

pub fn has_size(t: usize) -> bool {
    let of = shallow(t);
    let k = kind_of(of);
    if k == Y_STR || k == Y_SLICE || k == Y_OBJECT {
        return false;
    }
    if k == Y_PARAMETER {
        if !may_be_unsized(second_of(of)) {
            return true;
        }
        return is_known_sized(of);
    }
    if k == Y_ASSOCIATED {
        return !has_maybe_bound(first_of(of)) || is_known_sized(of);
    }
    if k == Y_DEFINED {
        let d = first_of(of);
        if definition(d) == FOREIGN_TYPE {
            return false;
        }
        if definition(d) != STRUCT || D_LAST.at(d) == 0 {
            return true;
        }
        let last = type_of(D_LAST.at(d));
        if !has_parameter(last) && kind_of(last) != Y_STR && kind_of(last) != Y_SLICE && kind_of(last) != Y_OBJECT && kind_of(last) != Y_DEFINED {
            return true;
        }
        let part = put_in(last, second_of(of));
        if kind_of(shallow(part)) == Y_ASSOCIATED {
            return true;
        }
        return has_size(part);
    }
    if k == Y_TUPLE && second_of(of) != 0 {
        let l = second_of(of);
        return has_size(list_at(l, list_count(l) - 1));
    }
    true
}

fn has_maybe_bound(item: usize) -> bool {
    let mut b = D_OTHER.at(item);
    while b != 0 {
        if N_B.at(b) != 0 {
            return true;
        }
        b = N_NEXT.at(b);
    }
    false
}

fn all_have(l: usize, of_trait: usize) -> usize {
    let mut result = BY_LANGUAGE;
    for i in 0..list_count(l) {
        let r = holds_for(list_at(l, i), of_trait);
        if r == NOTHING {
            return NOTHING;
        }
        if r == UNCLEAR {
            result = UNCLEAR;
        }
    }
    result
}

// Copy and Clone of types without an impl
fn copy_by_language(of: usize, of_trait: usize) -> usize {
    let k = kind_of(of);
    if k == Y_TUPLE {
        return all_have(second_of(of), of_trait);
    }
    if k == Y_ARRAY {
        return all_have(list_of(first_of(of)), of_trait);
    }
    if k == Y_ITEM || k == Y_FUNCTION {
        return BY_LANGUAGE;
    }
    if is_generator(of) {
        return NOTHING;
    }
    if k == Y_CLOSURE {
        return captures_have(of, of_trait);
    }
    if of_trait == T_COPY.get() && k == Y_NEVER {
        return BY_LANGUAGE;
    }
    NOTHING
}

pub fn holds_for(t: usize, of_trait: usize) -> usize {
    evaluate(of_trait, list_of(t))
}

pub fn is_copy(t: usize) -> bool {
    let of = resolved(t);
    let k = kind_of(of);
    if k <= LAST_SIMPLE && k != Y_STR || k == Y_POINTER || k == Y_LIMITED || k == Y_ITEM || k == Y_FUNCTION || k == Y_REFER && second_of(of) == 0 {
        return true;
    }
    if k == Y_REFER {
        return false;
    }
    if k == Y_OPEN {
        return open_kind(of) != ANY;
    }
    holds_for(of, T_COPY.get()) >= BY_IMPL
}

// Inputs as a tuple and result of a type that can be called, 0 if it cannot
pub static CALL_RESULT: Number = Number::new();

pub fn call_inputs(t: usize) -> usize {
    let of = shallow(t);
    let k = kind_of(of);
    let mut l = 0;
    if k == Y_ITEM {
        l = normal_list(put_in_list(signature_of(first_of(of)), second_of(of)));
    } else if k == Y_FUNCTION {
        l = second_of(of);
    } else if k == Y_CLOSURE {
        l = closure_signature(of);
        if l == 0 {
            return 0;
        }
    } else {
        return 0;
    }
    let last = list_count(l) - 1;
    CALL_RESULT.set(list_at(l, last));
    tuple(list_before(l, last))
}

fn choose_by_language(of_trait: usize, of: usize, arguments: usize) -> usize {
    if of_trait == T_SIZED.get() {
        if has_size(of) {
            return BY_LANGUAGE;
        }
        return NOTHING;
    }
    if of_trait == T_AS_TUPLE.get() || of_trait == T_FUNCTION_POINTER.get() {
        let k = kind_of(of);
        if of_trait == T_AS_TUPLE.get() && k == Y_TUPLE || of_trait == T_FUNCTION_POINTER.get() && k == Y_FUNCTION {
            return BY_LANGUAGE;
        }
        return NOTHING;
    }
    if of_trait == T_FREEZE.get() && has_inner_change(of) {
        return NOTHING;
    }
    if is_auto(of_trait) || of_trait == T_POINTEE.get() || of_trait == T_DISCRIMINANT.get() {
        return BY_LANGUAGE;
    }
    if of_trait == T_COPY.get() || of_trait == T_CLONE.get() {
        return copy_by_language(of, of_trait);
    }
    if is_fn_trait(of_trait) {
        let inputs = call_inputs(of);
        if inputs != 0 && unify(inputs, list_at(arguments, 1)) {
            return BY_LANGUAGE;
        }
        return NOTHING;
    }
    if of_trait == T_GENERATOR.get() && kind_of(of) == Y_CLOSURE {
        return BY_LANGUAGE;
    }
    if of_trait == T_UNSIZE.get() {
        if kind_of(shallow(list_at(arguments, 1))) == Y_OPEN {
            return UNCLEAR;
        }
        if can_unsize(of, list_at(arguments, 1)) {
            return BY_LANGUAGE;
        }
        return NOTHING;
    }
    NOTHING
}

// dyn A to dyn B with a trait B above A
fn goes_up(a: usize, b: usize) -> bool {
    if first_of(a) == 0 {
        return false;
    }
    let mut q = bounds_above(first_of(a));
    while q > 1 {
        if Q_TRAIT.at(q) == first_of(b) && Q_ITEM.at(q) == 0 {
            let own = normal_list(put_in_list(Q_LIST.at(q), object_arguments(a, a)));
            if !unify_lists(own, object_arguments(b, a)) {
                return false;
            }
            for i in 0..object_items(b) {
                require_item(object_item(b, i), item_arguments(b, i, a), object_value(b, i));
            }
            return true;
        }
        q = Q_NEXT.at(q);
    }
    false
}

// T: Unsize<U>
pub fn can_unsize(from: usize, to: usize) -> bool {
    let a = shallow(from);
    let b = shallow(to);
    let k = kind_of(a);
    let l = kind_of(b);
    if k == Y_ARRAY && l == Y_SLICE {
        return unify(first_of(a), first_of(b));
    }
    if l == Y_OBJECT {
        if k == Y_OBJECT {
            if first_of(b) == 0 {
                return true; // only auto traits, which are not checked
            }
            if first_of(a) != first_of(b) {
                return goes_up(a, b);
            }
            return unify_lists(second_of(a), second_of(b));
        }
        if k == Y_OPEN && open_kind(a) == ANY || !has_size(a) {
            return false;
        }
        if first_of(b) == 0 {
            return true;
        }
        // the given arguments of the trait and associated types hold as conditions
        require(first_of(b), object_arguments(b, a));
        for i in 0..object_items(b) {
            require_item(object_item(b, i), item_arguments(b, i, a), object_value(b, i));
        }
        return true;
    }
    if k == Y_DEFINED && l == Y_DEFINED && first_of(a) == first_of(b) && definition(first_of(a)) == STRUCT && D_LAST.at(first_of(a)) != 0 {
        // the last field changes, the arguments that it does not use stay
        let last = type_of(D_LAST.at(first_of(a)));
        let x = normalize(put_in(last, second_of(a)));
        let y = normalize(put_in(last, second_of(b)));
        if x == y || !can_unsize(x, y) {
            return false;
        }
        for i in 0..list_count(second_of(a)) {
            if !uses_parameter(last, i) && !unify(list_at(second_of(a), i), list_at(second_of(b), i)) {
                return false;
            }
        }
        return true;
    }
    let x = second_of(a);
    let y = second_of(b);
    let last = list_count(x);
    if k == Y_TUPLE && l == Y_TUPLE && last > 0 && list_count(y) == last {
        return can_unsize(list_at(x, last - 1), list_at(y, last - 1)) && unify_lists(list_before(x, last - 1), list_before(y, last - 1));
    }
    false
}

fn uses_parameter(t: usize, index: usize) -> bool {
    if !has_parameter(t) {
        return false;
    }
    let k = kind_of(t);
    if k == Y_PARAMETER {
        return first_of(t) == index;
    }
    if k == Y_REFER || k == Y_POINTER || k == Y_SLICE || k == Y_LIMITED {
        return uses_parameter(first_of(t), index);
    }
    if k == Y_ARRAY {
        return uses_parameter(first_of(t), index) || uses_parameter(second_of(t), index);
    }
    for i in 0..list_count(second_of(t)) {
        if uses_parameter(list_at(second_of(t), i), index) {
            return true;
        }
    }
    false
}

// Arguments of the trait that has the i-th associated type of a dyn type
fn item_arguments(object: usize, i: usize, of: usize) -> usize {
    let item = object_item(object, i);
    let arguments = object_arguments(object, of);
    let l = arguments_above(first_of(object), arguments, D_PARENT.at(item));
    if l == 0 {
        return arguments;
    }
    l
}

fn push_above(of_trait: usize, arguments: usize, wanted: usize) {
    if of_trait == wanted {
        push(arguments);
        return;
    }
    let mut q = traits_above(of_trait);
    while q > 1 {
        if Q_ITEM.at(q) == 0 {
            push_above(Q_TRAIT.at(q), put_in_list(Q_LIST.at(q), arguments), wanted);
        }
        q = Q_NEXT.at(q);
    }
}

// A dyn type may have a trait several times with different arguments
fn choose_in_object(of: usize, of_trait: usize, arguments: usize) -> usize {
    let m = mark_list();
    push_above(first_of(of), object_arguments(of, of), of_trait);
    let end = mark_list();
    let mut found = 0;
    let mut clear = true;
    for i in m..end {
        let l = normal_list(stack_at(i));
        let mark = mark_trail();
        if l != found && unify_lists(l, arguments) {
            clear = found == 0;
            found = l;
        }
        forget(mark);
    }
    while mark_list() > m {
        drop_last();
    }
    if found == 0 {
        return NOTHING;
    }
    if !clear {
        return UNCLEAR;
    }
    unify_lists(found, arguments);
    BY_OBJECT
}

// Arguments of a trait above, 0 if it is none
pub fn arguments_above(of_trait: usize, arguments: usize, wanted: usize) -> usize {
    if of_trait == wanted {
        return arguments;
    }
    let mut q = traits_above(of_trait);
    while q > 1 {
        if Q_ITEM.at(q) == 0 {
            let l = arguments_above(Q_TRAIT.at(q), put_in_list(Q_LIST.at(q), arguments), wanted);
            if l != 0 {
                return l;
            }
        }
        q = Q_NEXT.at(q);
    }
    0
}

fn try_impl(v: usize, arguments: usize) {
    let d = entered_impl(v);
    let mark = mark_trail();
    let opens = OPENS.get();
    let waits = WAITING.get();
    if impl_fits(d, arguments) {
        limit(CANDIDATES.get(), MAX_CANDIDATES);
        CANDIDATE.put(CANDIDATES.next(), d);
    }
    WAITING.set(waits);
    forget(mark);
    OPENS.set(opens);
}

static IMPL_LIST: Number = Number::new();

fn impl_fits(d: usize, arguments: usize) -> bool {
    let own = open_arguments(d, 0);
    let q = impl_bound(d);
    let mut given = put_in_list(Q_LIST.at(q), own);
    if list_has(given, HAS_ASSOCIATED) {
        given = normal_list(given);
    }
    let fits = unify_lists(given, arguments);
    IMPL_LIST.set(own); // last, since the steps before may try other impls
    fits
}

fn try_impls(of_trait: usize, head: usize, arguments: usize) {
    let mut v = first_impl(of_trait, head);
    while v != 0 {
        // a crate knows only the impls of the crates that it uses
        if EXACT.get() != 0 || uses_crate(CRATE.get(), D_CRATE.at(entered_impl(v))) {
            try_impl(v, arguments);
        }
        v = next_impl(v);
    }
}

// Whether the conditions of an impl can hold for these arguments: NOTHING, UNCLEAR or more
fn impl_holds(d: usize, arguments: usize) -> usize {
    let mark = mark_trail();
    let opens = OPENS.get();
    let waits = WAITING.get();
    let mut result = BY_IMPL;
    if impl_fits(d, arguments) {
        result = conditions_hold(d, IMPL_LIST.get());
    } else {
        result = NOTHING;
    }
    WAITING.set(waits);
    forget(mark);
    OPENS.set(opens);
    result
}

// Of a definition with these arguments
pub fn conditions_hold(d: usize, own: usize) -> usize {
    let first_wait = WAITING.get();
    let mut result = BY_IMPL;
    let mut owner = d;
    while owner != 0 {
        if definition(owner) != TRAIT {
            // sizes first: they decide often and need nothing
            let mut p = own_parameters(owner);
            while p != 0 {
                if !has(p, IS_CONST) && !may_be_unsized(p) {
                    let t = shallow(list_at(own, D_INDEX.at(p)));
                    if kind_of(t) != Y_OPEN && !has_size(t) {
                        return NOTHING;
                    }
                }
                p = D_NEXT.at(p);
            }
            let mut q = bounds_of(owner);
            // all conditions in turn, since one may find out what another one needs
            while q > 1 {
                wait_for(Q_TRAIT.at(q), put_in_list(Q_LIST.at(q), own), Q_ITEM.at(q), put_in(Q_VALUE.at(q), own));
                q = Q_NEXT.at(q);
            }
        }
        owner = generic_parent(owner);
    }
    result = settle_waiting(first_wait, false);
    WAITING.set(first_wait);
    result
}

// Whether type arguments a are a special case of the impl b
fn is_special_case(a: usize, b: usize) -> bool {
    let q = impl_bound(a);
    let mark = mark_trail();
    let opens = OPENS.get();
    let waits = WAITING.get();
    let before = ENVIRONMENT.get();
    ENVIRONMENT.set(environment_of(a));
    let mut result = impl_fits(b, Q_LIST.at(q));
    if result {
        result = conditions_hold(b, IMPL_LIST.get()) >= BY_IMPL;
    }
    WAITING.set(waits);
    ENVIRONMENT.set(before);
    forget(mark);
    OPENS.set(opens);
    result
}

fn drop_candidates(of_trait: usize, first: usize, arguments: usize) {
    if TRAIT_DEPTH.get() >= DEEPEST {
        return;
    }
    ASKED.put(TRAIT_DEPTH.get(), arguments);
    ASKED_TRAIT.put(TRAIT_DEPTH.get(), of_trait);
    TRAIT_DEPTH.next();
    let mut kept = first;
    for i in first..CANDIDATES.get() {
        let d = CANDIDATE.at(i);
        let r = impl_holds(d, arguments);
        if r != NOTHING {
            CANDIDATE.put(kept, d);
            SURE.put(kept, r);
            kept += 1;
        }
    }
    CANDIDATES.set(kept);
    TRAIT_DEPTH.set(TRAIT_DEPTH.get() - 1);
}

fn choose_impl(of_trait: usize, of: usize, arguments: usize) -> usize {
    let first = CANDIDATES.get();
    if kind_of(of) == Y_OPEN {
        if open_kind(of) == AN_INTEGER {
            for head in Y_U8..Y_ISIZE + 1 {
                try_impls(of_trait, head, arguments);
            }
        } else {
            for head in Y_F16..Y_F128 + 1 {
                try_impls(of_trait, head, arguments);
            }
        }
    } else {
        let head = head_of(of);
        if head != 0 {
            try_impls(of_trait, head, arguments);
        }
    }
    try_impls(of_trait, 0, arguments);
    if CANDIDATES.get() > first + 1 {
        drop_candidates(of_trait, first, arguments);
    }
    let count = CANDIDATES.get() - first;
    CANDIDATES.set(first);
    if count == 0 {
        return NOTHING;
    }
    let mut best = first;
    if count > 1 {
        let open = list_has(resolved_list(arguments), HAS_OPEN);
        CANDIDATES.set(first + count);
        for i in first + 1..first + count {
            if is_special_case(CANDIDATE.at(i), CANDIDATE.at(best)) && !is_special_case(CANDIDATE.at(best), CANDIDATE.at(i)) {
                best = i;
            }
        }
        let mut clear = !open || SURE.at(best) != UNCLEAR;
        if open {
            for i in first..first + count {
                clear = clear && (i == best || is_special_case(CANDIDATE.at(best), CANDIDATE.at(i)));
            }
        }
        CANDIDATES.set(first);
        if !clear {
            return UNCLEAR;
        }
    }
    CHOSEN_IMPL.set(CANDIDATE.at(best));
    BY_IMPL
}

// The choice for a trait with these arguments, Self first. Keeps what it finds out about open types.
// For BY_IMPL the impl is in CHOSEN_IMPL, its conditions are still to be required
pub fn choose(of_trait: usize, given: usize) -> usize {
    let arguments = resolved_list(given);
    let of = first_part(arguments);
    let k = kind_of(of);
    if k == Y_OPEN && open_kind(of) == ANY {
        if is_taken_for_granted(of_trait) {
            return BY_LANGUAGE;
        }
        return UNCLEAR;
    }
    if ENVIRONMENT.get() > 1 {
        let r = choose_bound(ENVIRONMENT.get(), 0, of_trait, arguments);
        if r != NOTHING {
            return r;
        }
    }
    // its own bounds and those of the types inside, as in impl Trait<Item: Copy> and type Id: Trait<Item: Copy>
    let mut above = of;
    while kind_of(above) == Y_ASSOCIATED || kind_of(above) == Y_OPAQUE {
        let r = choose_bound(bounds_above(first_of(above)), second_of(above), of_trait, arguments);
        if r != NOTHING {
            return r;
        }
        if second_of(above) == 0 {
            break;
        }
        above = shallow(first_part(second_of(above)));
    }
    if k == Y_OBJECT && first_of(of) != 0 {
        let r = choose_in_object(of, of_trait, arguments);
        if r != NOTHING {
            return r;
        }
    }
    if of_trait == T_ANY_SIZE.get() || of_trait == T_SIZE_AT_WORK.get() || of_trait == T_ENDS.get() {
        return BY_LANGUAGE; // every type
    }
    if k != Y_OPEN || of_trait == T_UNSIZE.get() || of_trait == T_DISCRIMINANT.get() || of_trait == T_POINTEE.get() {
        let mark = mark_trail();
        let r = choose_by_language(of_trait, of, arguments);
        if r != NOTHING {
            return r;
        }
        forget(mark);
    }
    if of_trait == T_SIZED.get() {
        if k == Y_OPEN {
            return BY_LANGUAGE; // a number of a type that is still open
        }
        return NOTHING;
    }
    choose_impl(of_trait, of, arguments)
}

// Takes the chosen impl: its arguments are in CHOSEN_LIST, its conditions wait
pub fn take_impl(arguments: usize) {
    let d = CHOSEN_IMPL.get();
    impl_fits(d, arguments);
    let own = IMPL_LIST.get();
    require_conditions(d, own);
    CHOSEN_LIST.set(own);
    CHOSEN_IMPL.set(d);
}

// ------ What was found out for arguments without open types stays known

const MAX_KNOWN: usize = 20000000;
const KNOWN_HASHES: usize = 1048576;
static KNOWN_HASH: Table<KNOWN_HASHES> = Table::new();
static KN_NEXT: Table<MAX_KNOWN> = Table::new();
static KN_OF: Table<MAX_KNOWN> = Table::new(); // trait, or associated type
static KN_LIST: Table<MAX_KNOWN> = Table::new();
static KN_ENVIRONMENT: Table<MAX_KNOWN> = Table::new();
static KN_EXACT: Bytes<MAX_KNOWN> = Bytes::new();
static KN_RESULT: Table<MAX_KNOWN> = Table::new();
static KNOWN: Number = Number::new();
const AT_WORK: usize = 1 << 31;

fn known_hash(of: usize, list: usize) -> usize {
    (list * 1000003 + of * 31 + ENVIRONMENT.get()) % KNOWN_HASHES
}

// 0 if nothing is known, else its entry
fn find_known(of: usize, list: usize) -> usize {
    let mut n = KNOWN_HASH.at(known_hash(of, list));
    while n != 0 {
        if KN_OF.at(n) == of && KN_LIST.at(n) == list && KN_ENVIRONMENT.at(n) == ENVIRONMENT.get() && KN_EXACT.at(n) as usize == EXACT.get() {
            return n;
        }
        n = KN_NEXT.at(n);
    }
    0
}

fn keep_known(of: usize, list: usize, result: usize) -> usize {
    let n = KNOWN.next() + 1;
    limit(n, MAX_KNOWN);
    let h = known_hash(of, list);
    KN_OF.put(n, of);
    KN_LIST.put(n, list);
    KN_ENVIRONMENT.put(n, ENVIRONMENT.get());
    KN_EXACT.put(n, EXACT.get() as u8);
    KN_RESULT.put(n, result);
    KN_NEXT.put(n, KNOWN_HASH.at(h));
    KNOWN_HASH.put(h, n);
    n
}

// Whether the trait holds. Nothing that was found out is kept
pub fn evaluate(of_trait: usize, arguments: usize) -> usize {
    let asked = resolved_list(arguments);
    let closed = !list_has(asked, HAS_OPEN);
    if closed {
        let n = find_known(of_trait, asked);
        if n != 0 {
            return KN_RESULT.at(n);
        }
    }
    let r = evaluate_new(of_trait, asked);
    // no inside of another question can be due to a circle
    if closed && (r > UNCLEAR || r == NOTHING && TRAIT_DEPTH.get() == 0) {
        keep_known(of_trait, asked, r);
    }
    r
}

// Whether two types differ only in their open types
fn same_shape(a: usize, b: usize) -> bool {
    if a == b {
        return true;
    }
    let k = kind_of(a);
    if k != kind_of(b) || !has_open(a) || !has_open(b) {
        return false;
    }
    if k == Y_OPEN {
        return open_kind(a) == open_kind(b);
    }
    if k == Y_ARRAY {
        return same_shape(first_of(a), first_of(b)) && same_shape(second_of(a), second_of(b));
    }
    if k == Y_REFER || k == Y_POINTER || k == Y_SLICE || k == Y_LIMITED {
        return same_shape(first_of(a), first_of(b)) && second_of(a) == second_of(b);
    }
    first_of(a) == first_of(b) && third_of(a) == third_of(b) && same_shapes(second_of(a), second_of(b))
}

fn same_shapes(a: usize, b: usize) -> bool {
    let n = list_count(a);
    for i in 0..n {
        if n != list_count(b) || !same_shape(list_at(a, i), list_at(b, i)) {
            return false;
        }
    }
    n == list_count(b)
}

fn evaluate_new(of_trait: usize, asked: usize) -> usize {
    if TRAIT_DEPTH.get() >= DEEPEST {
        return UNCLEAR;
    }
    for i in 0..TRAIT_DEPTH.get() {
        if ASKED.at(i) == asked && ASKED_TRAIT.at(i) == of_trait {
            if is_auto(of_trait) {
                return BY_LANGUAGE;
            }
            return NOTHING;
        }
        if ASKED_TRAIT.at(i) == of_trait && list_has(asked, HAS_OPEN) && same_shapes(ASKED.at(i), asked) {
            return UNCLEAR; // the same question again, about another open type
        }
    }
    ASKED.put(TRAIT_DEPTH.get(), asked);
    ASKED_TRAIT.put(TRAIT_DEPTH.get(), of_trait);
    TRAIT_DEPTH.next();
    let mark = mark_trail();
    let opens = OPENS.get();
    let first = WAITING.get();
    let mut r = choose(of_trait, asked);
    if r == BY_IMPL {
        r = impl_holds(CHOSEN_IMPL.get(), asked);
    } else if r > UNCLEAR && WAITING.get() > first {
        if settle_waiting(first, false) == NOTHING {
            r = NOTHING;
        }
    }
    WAITING.set(first);
    forget(mark);
    OPENS.set(opens);
    TRAIT_DEPTH.set(TRAIT_DEPTH.get() - 1);
    r
}

// ------ Conditions that wait until they can be decided

const MAX_WAITING: usize = 1000000;
pub static WAITING: Number = Number::new();
pub static O_TRAIT: Table<MAX_WAITING> = Table::new();
pub static O_LIST: Table<MAX_WAITING> = Table::new();
pub static O_ITEM: Table<MAX_WAITING> = Table::new();
pub static O_VALUE: Table<MAX_WAITING> = Table::new();
static O_PLACE: Table<MAX_WAITING> = Table::new();
static O_ENVIRONMENT: Table<MAX_WAITING> = Table::new();
static O_DONE: Bytes<MAX_WAITING> = Bytes::new();

// Send, Sync and the like change nothing in a program. By Freeze the library chooses how it sorts
fn is_taken_for_granted(of_trait: usize) -> bool {
    is_auto(of_trait) && of_trait != T_FREEZE.get()
}

fn wait_for(of_trait: usize, arguments: usize, item: usize, value: usize) {
    if item == 0 && is_taken_for_granted(of_trait) {
        return;
    }
    let o = WAITING.next();
    limit(o, MAX_WAITING);
    O_TRAIT.put(o, of_trait);
    O_LIST.put(o, arguments);
    O_ITEM.put(o, item);
    O_VALUE.put(o, value);
    O_PLACE.put(o, MESSAGE_PLACE.get());
    O_ENVIRONMENT.put(o, ENVIRONMENT.get() * 2 + EXACT.get());
    O_DONE.put(o, 0);
}

pub fn is_waiting(o: usize) -> bool {
    O_DONE.at(o) == 0
}

pub fn require(of_trait: usize, arguments: usize) {
    wait_for(of_trait, arguments, 0, 0);
}

pub fn require_item(item: usize, arguments: usize, value: usize) {
    wait_for(D_PARENT.at(item), arguments, item, value);
}

pub fn require_conditions(d: usize, own: usize) {
    let mut owner = d;
    while owner != 0 {
        if definition(owner) != TRAIT {
            let mut q = bounds_of(owner);
            while q > 1 {
                wait_for(Q_TRAIT.at(q), put_in_list(Q_LIST.at(q), own), Q_ITEM.at(q), put_in(Q_VALUE.at(q), own));
                q = Q_NEXT.at(q);
            }
        }
        owner = generic_parent(owner);
    }
}

// The last condition with these contents
const MAX_DECIDED: usize = 65536;
static DECIDED: Table<MAX_DECIDED> = Table::new();
const AS_ANOTHER: u8 = 2; // done, since another one says the same
const FOUND: u8 = 3; // done, the type of an item

fn decided_hash(of: usize, l: usize) -> usize {
    (l * 31 + of * 7) % MAX_DECIDED
}

// The last condition with these contents that is still there, or 0
fn same_condition(of_trait: usize, l: usize, item: usize) -> usize {
    let o = DECIDED.at(decided_hash(of_trait + item, l));
    if o != 0 && o < WAITING.get() && O_DONE.at(o) != AS_ANOTHER && O_LIST.at(o) == l && O_TRAIT.at(o) == of_trait && O_ITEM.at(o) == item && O_ENVIRONMENT.at(o) == ENVIRONMENT.get() * 2 + EXACT.get() {
        return o;
    }
    0
}

// The same condition as o since first, or 0
fn same_before(o: usize, first: usize) -> usize {
    let other = same_condition(O_TRAIT.at(o), O_LIST.at(o), O_ITEM.at(o));
    if other >= first && other != o {
        return other;
    }
    DECIDED.put(decided_hash(O_TRAIT.at(o) + O_ITEM.at(o), O_LIST.at(o)), o);
    0
}

fn settle_one(o: usize, from: usize) -> usize {
    let first = first_part(O_LIST.at(o));
    let of = shallow(first);
    if kind_of(of) == Y_OPEN && open_kind(of) == ANY {
        return UNCLEAR;
    }
    // what stands for an associated type is kept, since more conditions tell what it is
    let arguments = normal_list(resolved_list(O_LIST.at(o)));
    O_LIST.put(o, arguments);
    let before = same_before(o, from);
    if before != 0 {
        O_DONE.put(o, AS_ANOTHER);
        if O_ITEM.at(o) == 0 || unify(normal(resolved(O_VALUE.at(before))), normal(resolved(O_VALUE.at(o)))) {
            return BY_IMPL;
        }
        return NOTHING;
    }
    if O_ITEM.at(o) != 0 {
        let t = project(O_ITEM.at(o), arguments);
        if t == 0 {
            return UNCLEAR;
        }
        if unify(t, normal(resolved(O_VALUE.at(o)))) {
            return BY_IMPL;
        }
        return NOTHING;
    }
    if TRAIT_DEPTH.get() >= DEEPEST {
        return UNCLEAR;
    }
    for i in 0..TRAIT_DEPTH.get() {
        if ASKED.at(i) == arguments && ASKED_TRAIT.at(i) == O_TRAIT.at(o) {
            return NOTHING;
        }
        if ASKED_TRAIT.at(i) == O_TRAIT.at(o) && list_has(arguments, HAS_OPEN) && same_shapes(ASKED.at(i), arguments) {
            return UNCLEAR;
        }
    }
    // a closure that becomes an object learns its result from it, so that is done although the answer is known
    let of_trait = O_TRAIT.at(o);
    if !list_has(arguments, HAS_OPEN) && of_trait != T_UNSIZE.get() && of_trait != T_COERCE.get() {
        let n = find_known(of_trait, arguments);
        if n != 0 && !any_open_closure(arguments) {
            return KN_RESULT.at(n);
        }
    }
    let r = choose(O_TRAIT.at(o), arguments);
    if r == BY_IMPL {
        take_impl(arguments);
    }
    r
}

// Decides the conditions from first on, as far as possible, with those that arise from them. Returns NOTHING if one cannot hold,
// UNCLEAR if some still wait
pub fn settle_waiting(first: usize, complain: bool) -> usize {
    let mut goes_on = true;
    let mut waits = false;
    while goes_on {
        goes_on = false;
        waits = false;
        let mut o = first;
        while o < WAITING.get() {
            if O_DONE.at(o) == 0 {
                let mark = mark_trail();
                let r = settle_one(o, first);
                if r == NOTHING {
                    if complain {
                        MESSAGE_PLACE.set(O_PLACE.at(o));
                        say_condition(o);
                        fail(b" does not hold");
                    }
                    return NOTHING;
                }
                if r == UNCLEAR {
                    waits = true;
                    if found_since(mark) {
                        goes_on = true;
                    }
                } else {
                    if O_DONE.at(o) == 0 {
                        O_DONE.put(o, 1);
                    }
                    goes_on = true;
                }
            }
            o += 1;
            if o - first > 200000 {
                return UNCLEAR; // endless
            }
        }
    }
    if waits {
        return UNCLEAR;
    }
    BY_IMPL
}

pub fn say_condition(o: usize) {
    say_type(resolved(first_part(O_LIST.at(o))));
    say(b": ");
    say_definition(O_TRAIT.at(o));
    say_types(resolved_list(O_LIST.at(o)));
    if O_ITEM.at(o) != 0 {
        say(b" with ");
        say_name(D_NAME.at(O_ITEM.at(o)));
        say(b" = ");
        say_type(resolved(O_VALUE.at(o)));
    }
}

// ------ Associated types

pub fn normal_list(l: usize) -> usize {
    if !list_has(l, HAS_ASSOCIATED) {
        return l;
    }
    let m = mark_list();
    for i in 0..list_count(l) {
        let t = normal(list_at(l, i));
        push(t);
    }
    new_list(m)
}

pub fn normalize(t: usize) -> usize {
    normal(t)
}

// Replaces the associated types in a type by what they are here. What is still unknown becomes an open type with a condition
pub fn normal(t: usize) -> usize {
    if !has_associated(t) {
        return t;
    }
    let k = kind_of(t);
    if k == Y_ASSOCIATED {
        let arguments = normal_list(resolved_list(second_of(t)));
        let of = project(first_of(t), arguments);
        if of != 0 {
            return of;
        }
        let open = open_type(ANY);
        require_item(first_of(t), arguments, open);
        return open;
    }
    if k == Y_CONSTANT {
        return compute(new_type(k, first_of(t), normal_list(second_of(t)), 0));
    }
    if k == Y_OPAQUE && EXACT.get() != 0 {
        return normal(hidden_type(first_of(t), normal_list(second_of(t))));
    }
    rebuild(t, 0, NORMAL)
}

// 0 also when it depends on what is still open, as with Shl<i32> and Shl<u32>
fn value_in_bounds(list: usize, inside: usize, item: usize, arguments: usize) -> usize {
    for i in 0..LOOKING.get() {
        if LOOKED_ITEM.at(i) == item && LOOKED_ARGUMENTS.at(i) == arguments && LOOKED_LIST.at(i) == list {
            return 0; // Item<Self>: Iterator is among its own bounds
        }
    }
    let l = LOOKING.next();
    limit(l, MAX_LOOKING);
    LOOKED_ITEM.put(l, item);
    LOOKED_ARGUMENTS.put(l, arguments);
    LOOKED_LIST.put(l, list);
    let t = value_among(list, inside, item, arguments);
    LOOKING.set(l);
    t
}

const MAX_LOOKING: usize = 10000;
static LOOKING: Number = Number::new();
static LOOKED_ITEM: Table<MAX_LOOKING> = Table::new();
static LOOKED_ARGUMENTS: Table<MAX_LOOKING> = Table::new();
static LOOKED_LIST: Table<MAX_LOOKING> = Table::new();

fn value_among(list: usize, inside: usize, item: usize, arguments: usize) -> usize {
    let mut found = 0;
    let mut found_list = 0;
    let mut q = list;
    while q > 1 {
        if Q_ITEM.at(q) == item {
            let given = placed_list(Q_LIST.at(q), inside);
            let mark = mark_trail();
            let waits = WAITING.get();
            let same = unify_bounds(given, arguments, inside != 0);
            WAITING.set(waits);
            forget(mark);
            if same {
                if found == 0 {
                    found = q;
                    found_list = given;
                } else if resolved_list(found_list) != resolved_list(given) {
                    return 0;
                }
                if given == arguments {
                    q = 0;
                }
            }
        }
        q = Q_NEXT.at(q);
    }
    if found == 0 {
        return 0;
    }
    unify_bounds(found_list, arguments, inside != 0);
    if inside == 0 {
        return Q_VALUE.at(found);
    }
    put_in(Q_VALUE.at(found), inside)
}

fn value_by_language(of_trait: usize, of: usize, item: usize) -> usize {
    if of_trait == T_FN_ONCE.get() {
        call_inputs(of);
        return CALL_RESULT.get();
    }
    if of_trait == T_POINTEE.get() {
        return metadata_type(of, item);
    }
    if of_trait == T_DISCRIMINANT.get() {
        if is_unknown(of) {
            return new_type(Y_ASSOCIATED, item, list_of(of), 0);
        }
        return discriminant_type(of);
    }
    if of_trait == T_GENERATOR.get() {
        return generator_value(of, is_name(D_NAME.at(item), b"Yield"));
    }
    0
}

// Something of which a generic body does not know what it is
fn is_unknown(t: usize) -> bool {
    let k = kind_of(t);
    k == Y_PARAMETER || k == Y_ASSOCIATED || k == Y_OPAQUE
}

fn metadata_type(of: usize, item: usize) -> usize {
    if is_unknown(of) && !has_size(of) {
        return new_type(Y_ASSOCIATED, item, list_of(of), 0);
    }
    let k = kind_of(of);
    if k == Y_STR || k == Y_SLICE {
        return Y_USIZE;
    }
    if k == Y_OBJECT {
        return defined(language(b"dyn_metadata"), list_of(of));
    }
    if k == Y_DEFINED && !has_size(of) && D_LAST.at(first_of(of)) != 0 {
        return metadata_type(normalize(put_in(type_of(D_LAST.at(first_of(of))), second_of(of))), item);
    }
    if k == Y_TUPLE && second_of(of) != 0 {
        return metadata_type(shallow(list_at(second_of(of), list_count(second_of(of)) - 1)), item);
    }
    unit()
}

// The associated type item with these arguments. 0: not yet known
pub fn project(item: usize, given: usize) -> usize {
    let arguments = resolved_list(given);
    if list_has(arguments, HAS_OPEN) {
        // what was found is kept as a condition that is done, for as long as the conditions from it
        let before = same_condition(D_PARENT.at(item), arguments, item);
        if before != 0 && O_DONE.at(before) == FOUND {
            return resolved(O_VALUE.at(before));
        }
        let t = project_new(item, arguments);
        if t != 0 {
            let o = WAITING.get();
            require_item(item, arguments, t);
            O_DONE.put(o, FOUND);
            DECIDED.put(decided_hash(D_PARENT.at(item) + item, arguments), o);
        }
        return t;
    }
    let mut n = find_known(item, arguments);
    if n != 0 && KN_RESULT.at(n) != AT_WORK {
        return KN_RESULT.at(n);
    }
    if n != 0 {
        return project_new(item, arguments);
    }
    n = keep_known(item, arguments, AT_WORK);
    let waits = WAITING.get();
    let t = project_new(item, arguments);
    let mut settled = WAITING.get() == waits;
    if !settled && t != 0 {
        settled = settle_waiting(waits, false) > UNCLEAR;
    }
    let of = resolved(t);
    if t == 0 || has_open(of) || !settled {
        KN_OF.put(n, 0);
        return t;
    }
    WAITING.set(waits);
    KN_RESULT.put(n, of);
    of
}

fn project_new(item: usize, arguments: usize) -> usize {
    let of_trait = D_PARENT.at(item);
    let count = parameter_count(of_trait);
    let of = shallow(first_part(arguments));
    let k = kind_of(of);
    if k == Y_OPEN && open_kind(of) == ANY {
        return 0;
    }
    let trait_arguments = list_before(arguments, count);
    if ENVIRONMENT.get() > 1 {
        let t = value_in_bounds(ENVIRONMENT.get(), 0, item, trait_arguments);
        if t != 0 {
            if has_associated(t) && t != new_type(Y_ASSOCIATED, item, arguments, 0) {
                return normal(t);
            }
            return t;
        }
    }
    let mut above = of;
    while kind_of(above) == Y_ASSOCIATED || kind_of(above) == Y_OPAQUE {
        let t = value_in_bounds(bounds_above(first_of(above)), second_of(above), item, trait_arguments);
        if t != 0 {
            return normal(t);
        }
        if second_of(above) == 0 {
            break;
        }
        above = shallow(first_part(second_of(above)));
    }
    if k == Y_OBJECT {
        for i in 0..object_items(of) {
            if object_item(of, i) == item {
                return object_value(of, i);
            }
        }
        let mut q = traits_above(first_of(of));
        while q > 1 {
            if Q_ITEM.at(q) == item {
                return normal(put_in(Q_VALUE.at(q), object_arguments(of, of)));
            }
            q = Q_NEXT.at(q);
        }
    }
    let r = choose(of_trait, trait_arguments);
    if r == UNCLEAR {
        return 0;
    }
    if r == NOTHING || r == BY_BOUND || r == BY_OBJECT {
        return new_type(Y_ASSOCIATED, item, arguments, 0);
    }
    if r == BY_LANGUAGE {
        return value_by_language(of_trait, of, item);
    }
    take_impl(trait_arguments);
    let d = CHOSEN_IMPL.get();
    let own = CHOSEN_LIST.get();
    let mut member = member_of(d, D_NAME.at(item), TYPES);
    if EXACT.get() == 0 && member != 0 && has(member, DEFAULT) {
        return new_type(Y_ASSOCIATED, item, arguments, 0);
    }
    let mut inside = own;
    if member == 0 {
        let general = general_member(d, item);
        if general != 0 {
            member = general;
            inside = CHOSEN_LIST.get();
        } else {
            member = item;
            inside = trait_arguments;
            if D_NODE.at(item) == 0 {
                say_definition(d);
                say_name(D_NAME.at(item));
                fail(b" is missing in the impl");
            }
        }
    }
    if list_count(arguments) > count {
        let m = mark_list();
        push_list(inside);
        for i in count..list_count(arguments) {
            push(list_at(arguments, i));
        }
        inside = new_list(m);
    }
    normal(put_in(type_of(member), inside))
}

// The member of a more general impl that this one leaves out. Its arguments go to CHOSEN_LIST
pub fn general_member(d: usize, item: usize) -> usize {
    let q = impl_bound(d);
    let mut head = head_of(first_part(Q_LIST.at(q)));
    let own = CHOSEN_LIST.get();
    loop {
        let mut v = first_impl(Q_TRAIT.at(q), head);
        while v != 0 {
            let other = entered_impl(v);
            if other != d && is_special_case(d, other) {
                let member = member_with_kind(other, D_NAME.at(item), definition(item));
                if member != 0 {
                    let arguments = put_in_list(Q_LIST.at(q), own);
                    impl_fits(other, normal_list(arguments));
                    CHOSEN_LIST.set(IMPL_LIST.get());
                    require_conditions(other, IMPL_LIST.get());
                    return member;
                }
            }
            v = next_impl(v);
        }
        if head == 0 {
            return 0;
        }
        head = 0;
    }
}

pub fn member_with_kind(owner: usize, name: usize, kind: usize) -> usize {
    let mut d = first_named(owner, name);
    while d != 0 && definition(d) != kind {
        d = next_named(d);
    }
    d
}
