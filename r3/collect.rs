// What definitions mean: parameters, types, signatures, bounds, impl blocks
use crate::*;

// ------ Where the compiler is at work: names are looked up from here

pub static OWNER: Number = Number::new(); // definition whose parameters are known
pub static IN_BODY: Number = Number::new(); // 1: what is missing in a type is to be found
const MAX_SAVED: usize = 100000;
static SAVED: Table<MAX_SAVED> = Table::new();
static SAVES: Number = Number::new();

fn save(n: usize) {
    limit(SAVES.get(), MAX_SAVED);
    SAVED.put(SAVES.next(), n);
}

fn restore() -> usize {
    SAVES.set(SAVES.get() - 1);
    SAVED.at(SAVES.get())
}

pub fn go_to(d: usize) {
    save(OWNER.get());
    save(HERE.get());
    save(CRATE.get());
    save(EDITION.get());
    save(IN_BODY.get());
    save(MACROS.get());
    save(MESSAGE_PLACE.get());
    save(P.get());
    save(SPLIT.get());
    save(OWN_MODULE.get());
    OWNER.set(d);
    HERE.set(D_MODULE.at(d));
    CRATE.set(D_CRATE.at(d));
    EDITION.set(C_EDITION.at(D_CRATE.at(d)));
    MACROS.set(D_MACROS.at(d));
    IN_BODY.set(0);
    OWN_MODULE.set(0);
}

pub fn go_back() {
    OWN_MODULE.set(restore());
    SPLIT.set(restore());
    P.set(restore());
    MESSAGE_PLACE.set(restore());
    MACROS.set(restore());
    IN_BODY.set(restore());
    EDITION.set(restore());
    CRATE.set(restore());
    HERE.set(restore());
    OWNER.set(restore());
}

fn work_at(n: usize) {
    if n != 0 && N_TOKEN.at(n) != 0 {
        MESSAGE_PLACE.set(K_PLACE.at(N_TOKEN.at(n)));
    }
}

// ------ Parameters of generics. Those of a function in an impl or trait follow the ones of the impl or trait, whose first one is Self

static G_READY: Bytes<MAX_DEFINITIONS> = Bytes::new();
static G_COUNT: Table<MAX_DEFINITIONS> = Table::new();
static G_FIRST: Table<MAX_DEFINITIONS> = Table::new();
static G_LAST: Table<MAX_DEFINITIONS> = Table::new();
static G_IDENTITY: Table<MAX_DEFINITIONS> = Table::new();
pub static G_UNSIZED: Bytes<MAX_DEFINITIONS> = Bytes::new(); // a parameter with ?Sized

pub fn generic_parent(d: usize) -> usize {
    let k = definition(d);
    let parent = D_PARENT.at(d);
    if k == VARIANT || k == CLOSURE || k == OPAQUE || k == FIELD || k == PARAMETER {
        return parent;
    }
    if parent != 0 && (definition(parent) == IMPL || definition(parent) == TRAIT || k == CONSTANT && definition(parent) != MODULE) {
        return parent;
    }
    0
}

fn new_parameter(d: usize, name: usize, node: usize) -> usize {
    let p = new_definition(PARAMETER, name, 0);
    D_PARENT.put(p, d);
    D_MODULE.put(p, D_MODULE.at(d));
    D_CRATE.put(p, D_CRATE.at(d));
    D_MACROS.put(p, D_MACROS.at(d));
    D_NODE.put(p, node);
    D_INDEX.put(p, G_COUNT.at(d));
    G_COUNT.put(d, G_COUNT.at(d) + 1);
    if G_LAST.at(d) == 0 {
        G_FIRST.put(d, p);
    } else {
        D_NEXT.put(G_LAST.at(d), p);
    }
    G_LAST.put(d, p);
    p
}

// impl Trait among the types of the arguments is a parameter without a name
fn find_impl_types(d: usize, list: usize) {
    let mut n = list;
    while n != 0 {
        let k = node(n);
        if k == T_IMPL {
            let p = new_parameter(d, 0, 0);
            D_OTHER.put(p, N_A.at(n));
            N_B.put(n, p);
            let mut b = N_A.at(n);
            while b != 0 {
                let mut s = N_A.at(N_A.at(b));
                while s != 0 && N_B.at(b) == 0 {
                    find_impl_types(d, N_B.at(s));
                    s = N_NEXT.at(s);
                }
                b = N_NEXT.at(b);
            }
        } else if k == T_BINDING {
            find_impl_types(d, N_B.at(n));
        } else if k == T_REFER || k == T_POINTER || k == T_SLICE || k == T_ARRAY || k == T_LIMITED {
            find_impl_types(d, N_A.at(n));
        } else if k == T_TUPLE {
            find_impl_types(d, N_A.at(n));
        } else if k == T_PATH {
            let mut s = N_A.at(N_A.at(n));
            while s != 0 {
                find_impl_types(d, N_B.at(s));
                s = N_NEXT.at(s);
            }
        } else if k == A_ARGUMENT {
            let of = N_B.at(n);
            let after = N_NEXT.at(of);
            N_NEXT.put(of, 0);
            find_impl_types(d, of);
            N_NEXT.put(of, after);
        }
        n = N_NEXT.at(n);
    }
}

pub fn read_parameters(d: usize) {
    if G_READY.at(d) != 0 {
        return;
    }
    G_READY.put(d, 1);
    let parent = generic_parent(d);
    if parent != 0 {
        read_parameters(parent);
        G_COUNT.put(d, G_COUNT.at(parent));
    }
    if definition(d) == TRAIT || definition(d) == TRAIT_ALIAS {
        let p = new_parameter(d, W_SELF_TYPE, 0);
        G_UNSIZED.put(p, 1);
    }
    if definition(d) == IMPORT || definition(d) == MODULE || definition(d) == VARIANT {
        return;
    }
    if D_GENERICS.at(d) != 0 {
        let mut n = N_A.at(D_GENERICS.at(d));
        while n != 0 {
            let p = new_parameter(d, K_VALUE.at(N_A.at(n)), n);
            D_OTHER.put(p, N_B.at(n));
            if N_D.at(n) != 0 {
                set_flag(p, IS_CONST);
            }
            n = N_NEXT.at(n);
        }
    }
    if definition(d) == FUNCTION {
        find_impl_types(d, N_A.at(D_NODE.at(d)));
    }
}

pub fn parameter_count(d: usize) -> usize {
    read_parameters(d);
    G_COUNT.at(d)
}

pub fn own_parameters(d: usize) -> usize {
    read_parameters(d);
    G_FIRST.at(d)
}

pub fn parameter_type(p: usize) -> usize {
    new_type(Y_PARAMETER, D_INDEX.at(p), p, 0)
}

fn push_parameters(d: usize) {
    let parent = generic_parent(d);
    if parent != 0 {
        push_parameters(parent);
    }
    let mut p = own_parameters(d);
    while p != 0 {
        push(parameter_type(p));
        p = D_NEXT.at(p);
    }
}

// The parameters as their own arguments
pub fn identity(d: usize) -> usize {
    read_parameters(d);
    if G_COUNT.at(d) == 0 {
        return 0;
    }
    if G_IDENTITY.at(d) == 0 {
        let m = mark_list();
        push_parameters(d);
        G_IDENTITY.put(d, new_list(m));
    }
    G_IDENTITY.at(d)
}

pub fn find_parameter(d: usize, name: usize) -> usize {
    let mut owner = d;
    while owner != 0 {
        let mut p = own_parameters(owner);
        while p != 0 {
            if D_NAME.at(p) == name && name != 0 {
                return p;
            }
            p = D_NEXT.at(p);
        }
        owner = generic_parent(owner);
    }
    0
}

// The impl, trait, struct or enum in which Self has a meaning
pub fn self_owner(d: usize) -> usize {
    let mut owner = d;
    while owner != 0 {
        let k = definition(owner);
        if k == IMPL || k == TRAIT || k == STRUCT || k == ENUM || k == UNION {
            return owner;
        }
        owner = generic_parent(owner);
    }
    0
}

pub fn self_type(d: usize) -> usize {
    let owner = self_owner(d);
    if owner == 0 {
        fail(b"Self outside of impl and trait");
    }
    let k = definition(owner);
    if k == IMPL {
        return type_of(owner);
    }
    if k == TRAIT {
        return parameter_type(own_parameters(owner));
    }
    defined(owner, identity(owner))
}

// ------ Types as written

fn is_open_type(n: usize) -> bool {
    node(n) == T_OPEN || node(n) == E_PATH && N_A.at(n) == 0
}

fn lower_list(list: usize) -> usize {
    let m = mark_list();
    let mut n = list;
    while n != 0 {
        let t = lower_type(n);
        push(t);
        n = N_NEXT.at(n);
    }
    new_list(m)
}

pub fn is_binding(n: usize) -> bool {
    node(n) == T_BINDING
}

// A constant among the arguments or the length of an array
pub fn lower_constant(n: usize, of: usize) -> usize {
    let mut e = n;
    let k = node(n);
    if is_open_type(n) {
        return open_type(0);
    }
    if k == E_LITERAL && K_KIND.at(N_A.at(n)) as usize == INTEGER {
        return value_constant(L_LOW.at(K_VALUE.at(N_A.at(n))), of);
    }
    if k == E_BLOCK && N_A.at(n) != 0 && node(N_A.at(n)) == S_VALUE && node(N_A.at(N_A.at(n))) == E_PATH && N_D.at(n) == 0 {
        e = N_A.at(N_A.at(n));
    }
    if node(e) == T_PATH || node(e) == E_PATH {
        let s = N_A.at(N_A.at(e));
        if N_NEXT.at(s) == 0 && N_B.at(N_A.at(e)) == 0 {
            let p = find_parameter(OWNER.get(), segment_name(s));
            if p != 0 {
                return parameter_type(p);
            }
        }
    }
    if node(e) == T_PATH {
        e = new_node(E_PATH, N_A.at(e), 0, 0, N_TOKEN.at(e));
    }
    if N_INFO.at(n) == 0 {
        let d = new_definition(CONSTANT, 0, 0);
        D_PARENT.put(d, OWNER.get());
        D_MODULE.put(d, HERE.get());
        D_CRATE.put(d, CRATE.get());
        D_MACROS.put(d, MACROS.get());
        D_TOKEN.put(d, N_TOKEN.at(e));
        D_TREE.put(d, e);
        keep_type(d, of);
        N_INFO.put(n, d);
    }
    // it cannot use the parameters around it
    compute(new_type(Y_CONSTANT, N_INFO.at(n), 0, 0))
}

// Arguments of a definition from those written in a segment. first: arguments of the definition around it, with Self for a trait
pub static AS_WRITTEN: Number = Number::new(); // 1: in a type, where missing arguments are the usual ones

pub fn lower_arguments(d: usize, segment: usize, first: usize) -> usize {
    let written = AS_WRITTEN.get() != 0;
    AS_WRITTEN.set(0);
    let m = mark_list();
    push_list(first);
    let mut p = own_parameters(d);
    let mut n = 0;
    let mut any = false;
    if segment != 0 {
        n = N_B.at(segment);
        any = N_C.at(segment) == 1 && n != 0 && !is_binding(n);
    }
    let mut done = list_count(first);
    if generic_parent(d) == 0 || definition(d) == TRAIT {
        for _i in 0..done {
            p = D_NEXT.at(p);
        }
    }
    if segment != 0 && N_C.at(segment) == 2 {
        // Fn(A, B)
        let inputs = lower_list(n);
        push(tuple(inputs));
        done += 1;
        p = D_NEXT.at(p);
        n = 0;
    }
    while p != 0 {
        while n != 0 && is_binding(n) {
            n = N_NEXT.at(n);
        }
        let mut t = 0;
        if n != 0 && any && D_NAME.at(p) != 0 {
            if has(p, IS_CONST) {
                t = lower_constant(n, type_of(p));
            } else {
                t = lower_type(n);
            }
            n = N_NEXT.at(n);
        } else {
            let mut usual = 0;
            if D_NODE.at(p) != 0 {
                usual = N_C.at(D_NODE.at(p));
            }
            if usual != 0 && (IN_BODY.get() == 0 || written || any) {
                let before = list_so_far(m);
                t = put_in(default_type(d, p), before);
            } else if IN_BODY.get() != 0 {
                t = open_type(0);
            } else {
                say_definition(d);
                fail_at(token_for(segment), b" needs arguments");
            }
        }
        push(t);
        done += 1;
        p = D_NEXT.at(p);
    }
    while n != 0 && is_binding(n) {
        n = N_NEXT.at(n);
    }
    if n != 0 && any {
        say_definition(d);
        fail_at(N_TOKEN.at(n), b" has too many arguments");
    }
    new_list(m)
}

fn is_type_definition(d: usize) -> bool {
    let k = definition(d);
    k == STRUCT || k == ENUM || k == UNION || k == ALIAS || k == TRAIT
}

fn token_for(segment: usize) -> usize {
    if segment == 0 {
        return P.get();
    }
    N_TOKEN.at(segment)
}

fn list_so_far(m: usize) -> usize {
    // the list is built again, the stack stays as it is
    let end = mark_list();
    for i in m..end {
        push(stack_at(i));
    }
    new_list(end)
}

pub fn default_type(d: usize, p: usize) -> usize {
    if known_type(p) == 0 || has(p, IS_CONST) {
        go_to(d);
        let n = N_C.at(D_NODE.at(p));
        let mut t = 0;
        if has(p, IS_CONST) {
            t = lower_constant(n, type_of(p));
        } else {
            t = lower_type(n);
        }
        go_back();
        if has(p, IS_CONST) {
            return t;
        }
        keep_type(p, t);
    }
    known_type(p)
}

pub fn segment_before(path: usize, rest: usize) -> usize {
    let mut s = N_A.at(path);
    while N_NEXT.at(s) != rest {
        s = N_NEXT.at(s);
    }
    s
}

// T::Item, T::Item::Other
fn lower_rest(first: usize, rest: usize) -> usize {
    let mut t = first;
    let mut s = rest;
    while s != 0 {
        t = associated_of(t, segment_name(s), s);
        s = N_NEXT.at(s);
    }
    t
}

// <T as Trait>::Item
fn lower_qualified(path: usize) -> usize {
    let of = lower_type(N_B.at(path));
    if N_C.at(path) == 0 {
        return lower_rest(of, N_A.at(path));
    }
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
    let arguments = lower_arguments(d, last, list_of(of));
    let member = member_of(d, segment_name(item), TYPES);
    if member == 0 {
        fail_at(N_TOKEN.at(item), b"the trait has no such type");
    }
    let t = new_type(Y_ASSOCIATED, member, lower_arguments(member, item, arguments), 0);
    lower_rest(settle_type(t), N_NEXT.at(item))
}

pub fn path_without_self(path: usize) -> usize {
    let copy = new_node(A_PATH, N_A.at(path), 0, 0, N_TOKEN.at(path));
    N_D.put(copy, N_D.at(path));
    copy
}

// In a body an associated type is replaced at once
fn settle_type(t: usize) -> usize {
    if IN_BODY.get() != 0 {
        return normalize(t);
    }
    t
}

fn lower_path(path: usize) -> usize {
    if N_B.at(path) != 0 {
        return lower_qualified(path);
    }
    let first = N_A.at(path);
    let name = segment_name(first);
    if N_D.at(path) == 0 && K_KIND.at(N_A.at(first)) as usize == NAME {
        if name == W_SELF_TYPE {
            let t = settle_type(self_type(OWNER.get()));
            BY_SELF.set((N_NEXT.at(first) != 0) as usize);
            return lower_rest(t, N_NEXT.at(first));
        }
        let p = find_parameter(OWNER.get(), name);
        if p != 0 {
            return lower_rest(parameter_type(p), N_NEXT.at(first));
        }
    }
    let d = resolve(path, HERE.get(), TYPES);
    if d == 0 {
        say_path(path);
        fail_at(N_TOKEN.at(path), b": unknown type");
    }
    let rest = REST.get();
    let t = type_with_arguments(d, segment_before(path, rest), path);
    lower_rest(t, rest)
}

pub fn say_path(path: usize) {
    let mut s = N_A.at(path);
    while s != 0 {
        say_token(N_A.at(s));
        s = N_NEXT.at(s);
        if s != 0 {
            say(b"::");
        }
    }
}

pub fn type_with_arguments(d: usize, segment: usize, path: usize) -> usize {
    let k = definition(d);
    if k == PRIMITIVE {
        return primitive_number(d) + 1;
    }
    if k == MODULE && primitive(D_NAME.at(d)) != 0 {
        return primitive_number(primitive(D_NAME.at(d))) + 1; // the module char of core next to the type
    }
    if k == FOREIGN_TYPE {
        return defined(d, 0);
    }
    if k == STRUCT || k == ENUM || k == UNION {
        return defined(d, lower_arguments(d, segment, 0));
    }
    if k == ALIAS {
        let arguments = lower_arguments(d, segment, 0);
        return settle_type(put_in(type_of(d), arguments));
    }
    if k == TRAIT || k == TRAIT_ALIAS {
        let bound = new_node(A_BOUND, path, 0, 0, N_TOKEN.at(path));
        return lower_object(bound);
    }
    if k == VARIANT {
        return defined(D_PARENT.at(d), lower_arguments(D_PARENT.at(d), segment, 0));
    }
    say_definition(d);
    fail_at(N_TOKEN.at(path), b" is no type")
}

pub fn member_of(owner: usize, name: usize, space: usize) -> usize {
    let mut d = first_named(owner, name);
    while d != 0 {
        let k = definition(d);
        if space == TYPES && k == ALIAS || space == VALUES && (k == FUNCTION || k == CONSTANT) {
            return d;
        }
        d = next_named(d);
    }
    0
}

pub fn lower_form(signature: usize) -> usize {
    let mut form = 0;
    let abi = N_D.at(signature);
    if abi != 0 && !starts_with(abi, b"rust") && !is_name(abi, b"Rust") {
        form = 1;
    }
    if N_C.at(signature) != 0 {
        form += 2;
    }
    form
}

fn lower_signature(signature: usize) -> usize {
    let m = mark_list();
    let mut a = N_A.at(signature);
    while a != 0 {
        let t = lower_type(N_B.at(a));
        push(t);
        a = N_NEXT.at(a);
    }
    if N_B.at(signature) == 0 {
        push(unit());
    } else {
        let t = lower_type(N_B.at(signature));
        push(t);
    }
    new_list(m)
}

// The number at one end of a range, or of all numbers of the type
fn limit_at(n: usize, of: usize, usual: usize) -> usize {
    if n == 0 {
        return usual;
    }
    constant_value(compute(lower_constant(n, of)))
}

// pattern_type!(T is pattern): !null, a range or a | b, which ends at the end of a and goes on where b starts
fn lower_limits(pattern: usize, of: usize) -> usize {
    if node(pattern) == P_NOT {
        return new_limits(1, 0);
    }
    let mut first = pattern;
    let mut last = pattern;
    if node(pattern) == P_OR {
        last = N_A.at(pattern);
        first = N_NEXT.at(last);
    }
    let width = size_of(of);
    let mut least = 0;
    if is_signed(of) && width < 16 {
        least = 1 << (width * 8 - 1);
    }
    let low = limit_at(N_A.at(first), of, least);
    let mut high = limit_at(N_B.at(last), of, least.wrapping_sub(1));
    if N_B.at(last) != 0 && N_C.at(last) == 0 {
        high = high.wrapping_sub(1);
    }
    new_limits(low & greatest(width), high & greatest(width))
}

pub fn lower_type(n: usize) -> usize {
    let k = node(n);
    work_at(n);
    if k == T_PATH {
        AS_WRITTEN.set(1);
        let of = lower_path(N_A.at(n));
        AS_WRITTEN.set(0);
        return of;
    }
    if k == T_REFER || k == T_POINTER {
        let of = lower_type(N_A.at(n));
        if k == T_REFER {
            return refer(of, N_B.at(n));
        }
        return pointer(of, N_B.at(n));
    }
    if k == T_SLICE {
        return slice(lower_type(N_A.at(n)));
    }
    if k == T_ARRAY {
        let of = lower_type(N_A.at(n));
        return new_type(Y_ARRAY, of, lower_constant(N_B.at(n), Y_USIZE), 0);
    }
    if k == T_LIMITED {
        let of = lower_type(N_A.at(n));
        return new_type(Y_LIMITED, of, lower_limits(N_B.at(n), of), 0);
    }
    if k == T_TUPLE {
        return tuple(lower_list(N_A.at(n)));
    }
    if k == T_NEVER {
        return Y_NEVER;
    }
    if k == T_FUNCTION {
        let l = lower_signature(N_A.at(n));
        return new_type(Y_FUNCTION, lower_form(N_A.at(n)), l, 0);
    }
    if k == T_OBJECT {
        return lower_object(N_A.at(n));
    }
    if k == T_IMPL {
        if N_B.at(n) == 0 {
            let d = new_definition(OPAQUE, 0, 0);
            D_PARENT.put(d, OWNER.get());
            D_MODULE.put(d, HERE.get());
            D_CRATE.put(d, CRATE.get());
            D_MACROS.put(d, MACROS.get());
            D_OTHER.put(d, N_A.at(n));
            N_B.put(n, d);
        }
        let d = N_B.at(n);
        if definition(d) == PARAMETER {
            return parameter_type(d);
        }
        return new_type(Y_OPAQUE, d, identity(d), 0);
    }
    if k == T_OPEN {
        if IN_BODY.get() == 0 {
            fail_at(N_TOKEN.at(n), b"_ outside of a function");
        }
        return open_type(0);
    }
    fail_at(N_TOKEN.at(n), b"type expected")
}

// ------ Types of definitions

static D_TYPE: Table<MAX_DEFINITIONS> = Table::new();
static D_SIGNATURE: Table<MAX_DEFINITIONS> = Table::new();

pub fn known_type(d: usize) -> usize {
    D_TYPE.at(d)
}

pub fn keep_type(d: usize, t: usize) {
    D_TYPE.put(d, t);
}

// Of a field, constant, static, alias, constant parameter, or the type of an impl
pub fn type_of(d: usize) -> usize {
    if D_TYPE.at(d) != 0 && !has(d, IS_CONST) {
        return D_TYPE.at(d);
    }
    let k = definition(d);
    let mut owner = d;
    if k == FIELD {
        owner = D_PARENT.at(d);
    }
    go_to(owner);
    let mut t = 0;
    if k == IMPL {
        t = lower_type(D_OTHER.at(d));
    } else if k == PARAMETER {
        t = lower_type(N_D.at(D_NODE.at(d)));
    } else if D_NODE.at(d) == 0 {
        say_definition(d);
        fail(b" has no type");
    } else {
        t = lower_type(D_NODE.at(d));
    }
    go_back();
    if k != PARAMETER {
        D_TYPE.put(d, t);
    }
    t
}

// The enum of a variant or the struct itself
pub fn type_definition(d: usize) -> usize {
    if definition(d) == VARIANT {
        return D_PARENT.at(d);
    }
    d
}

// Inputs and result of a function or of the function that builds a struct or variant
pub fn signature_of(d: usize) -> usize {
    if D_SIGNATURE.at(d) == 0 {
        let mut l = 0;
        if definition(d) == FUNCTION {
            read_parameters(d);
            go_to(d);
            l = lower_signature(D_NODE.at(d));
            go_back();
        } else {
            let m = mark_list();
            let mut f = D_FIRST.at(d);
            while f != 0 {
                push(type_of(f));
                f = D_NEXT.at(f);
            }
            let owner = type_definition(d);
            push(defined(owner, identity(owner)));
            l = new_list(m);
        }
        D_SIGNATURE.put(d, l);
    }
    D_SIGNATURE.at(d)
}

// ------ Bounds

const MAX_BOUNDS: usize = 20000000;
pub static BOUNDS: Number = Number::new();
pub static Q_TRAIT: Table<MAX_BOUNDS> = Table::new();
pub static Q_LIST: Table<MAX_BOUNDS> = Table::new(); // arguments of the trait, Self first
pub static Q_ITEM: Table<MAX_BOUNDS> = Table::new(); // the associated type that is Q_VALUE, or 0
pub static Q_VALUE: Table<MAX_BOUNDS> = Table::new();
pub static Q_NEXT: Table<MAX_BOUNDS> = Table::new();
static D_BOUNDS: Table<MAX_DEFINITIONS> = Table::new(); // 1: none
static D_SUPER: Table<MAX_DEFINITIONS> = Table::new();

pub fn new_bound(of_trait: usize, arguments: usize, item: usize, value: usize, after: usize) -> usize {
    let q = BOUNDS.next() + 2;
    limit(q, MAX_BOUNDS);
    Q_TRAIT.put(q, of_trait);
    Q_LIST.put(q, arguments);
    Q_ITEM.put(q, item);
    Q_VALUE.put(q, value);
    Q_NEXT.put(q, after);
    q
}

fn trait_of_bound(path: usize) -> usize {
    let d = resolve(path, HERE.get(), TYPES);
    if d == 0 || definition(d) != TRAIT && definition(d) != TRAIT_ALIAS {
        say_path(path);
        fail_at(N_TOKEN.at(path), b": unknown trait");
    }
    d
}

pub fn last_segment(path: usize) -> usize {
    let mut s = N_A.at(path);
    while N_NEXT.at(s) != 0 {
        s = N_NEXT.at(s);
    }
    s
}

// The trait among this one and those above it that has the associated type. Its arguments are kept in FOUND_LIST
static FOUND_LIST: Number = Number::new();

fn trait_with(of_trait: usize, arguments: usize, name: usize) -> usize {
    let d = member_of(of_trait, name, TYPES);
    if d != 0 {
        FOUND_LIST.set(arguments);
        return d;
    }
    let mut q = traits_above(of_trait);
    while q > 1 {
        if Q_ITEM.at(q) == 0 {
            let above = put_in_list(Q_LIST.at(q), arguments);
            let d = trait_with(Q_TRAIT.at(q), above, name);
            if d != 0 {
                return d;
            }
        }
        q = Q_NEXT.at(q);
    }
    0
}

// Bounds of the type t as written, put before the list after
pub fn lower_bounds(t: usize, bounds: usize, after: usize) -> usize {
    let mut list = after;
    let mut b = bounds;
    while b != 0 {
        if N_B.at(b) == 0 {
            let path = N_A.at(b);
            work_at(b);
            let d = trait_of_bound(path);
            let s = last_segment(path);
            if definition(d) == TRAIT_ALIAS {
                let given = lower_arguments(d, s, list_of(t));
                let mut q = traits_above(d);
                while q > 1 {
                    list = new_bound(Q_TRAIT.at(q), put_in_list(Q_LIST.at(q), given), Q_ITEM.at(q), put_in(Q_VALUE.at(q), given), list);
                    q = Q_NEXT.at(q);
                }
                list = lower_bindings(d, given, N_B.at(s), list);
                b = N_NEXT.at(b);
                continue;
            }
            let arguments = lower_arguments(d, s, list_of(t));
            list = new_bound(d, arguments, 0, 0, list);
            if N_C.at(s) == 2 {
                let mut result = unit();
                if N_D.at(s) != 0 {
                    result = lower_type(N_D.at(s));
                }
                let item = trait_with(d, arguments, intern(b"Output"));
                list = new_bound(D_PARENT.at(item), FOUND_LIST.get(), item, result, list);
            } else {
                list = lower_bindings(d, arguments, N_B.at(s), list);
            }
        }
        b = N_NEXT.at(b);
    }
    list
}

// Item = T and Item: B among the arguments
fn lower_bindings(d: usize, arguments: usize, written: usize, after: usize) -> usize {
    let mut list = after;
    let mut n = written;
    while n != 0 {
        if is_binding(n) {
            let item = trait_with(d, arguments, K_VALUE.at(N_A.at(n)));
            if item == 0 {
                fail_at(N_TOKEN.at(n), b"the trait has no such type");
            }
            let of = FOUND_LIST.get();
            if N_B.at(n) != 0 {
                let value = lower_type(N_B.at(n));
                list = new_bound(D_PARENT.at(item), of, item, value, list);
            } else {
                list = lower_bounds(new_type(Y_ASSOCIATED, item, of, 0), N_C.at(n), list);
            }
        }
        n = N_NEXT.at(n);
    }
    list
}

fn has_maybe(bounds: usize) -> bool {
    let mut b = bounds;
    while b != 0 {
        let name = segment_name(last_segment(N_A.at(b)));
        if N_B.at(b) != 0 || is_name(name, b"PointeeSized") || is_name(name, b"MetaSized") {
            return true;
        }
        b = N_NEXT.at(b);
    }
    false
}

fn is_parameter_name(n: usize, p: usize) -> bool {
    if node(n) != T_PATH || N_B.at(N_A.at(n)) != 0 {
        return false;
    }
    let s = N_A.at(N_A.at(n));
    N_NEXT.at(s) == 0 && segment_name(s) == D_NAME.at(p)
}

static U_READY: Bytes<MAX_DEFINITIONS> = Bytes::new();

// Whether a parameter may stand for types without a size
pub fn may_be_unsized(p: usize) -> bool {
    if U_READY.at(p) == 0 {
        U_READY.put(p, 1);
        let d = D_PARENT.at(p);
        let mut maybe = has_maybe(D_OTHER.at(p));
        if D_GENERICS.at(d) != 0 && definition(d) != IMPORT {
            let mut c = N_B.at(D_GENERICS.at(d));
            while c != 0 {
                if is_parameter_name(N_A.at(c), p) && has_maybe(N_B.at(c)) {
                    maybe = true;
                }
                c = N_NEXT.at(c);
            }
        }
        if maybe {
            G_UNSIZED.put(p, 1);
        }
    }
    G_UNSIZED.at(p) != 0
}

// The bounds written at a definition itself, not at the one around it
pub fn bounds_of(d: usize) -> usize {
    if D_BOUNDS.at(d) == 0 {
        D_BOUNDS.put(d, 1);
        go_to(d);
        let mut list = 1;
        let mut p = own_parameters(d);
        while p != 0 {
            if D_OTHER.at(p) != 0 {
                list = lower_bounds(parameter_type(p), D_OTHER.at(p), list);
            }
            p = D_NEXT.at(p);
        }
        if D_GENERICS.at(d) != 0 && definition(d) != IMPORT {
            let mut c = N_B.at(D_GENERICS.at(d));
            while c != 0 {
                let of = lower_type(N_A.at(c));
                list = lower_bounds(of, N_B.at(c), list);
                c = N_NEXT.at(c);
            }
        }
        go_back();
        D_BOUNDS.put(d, list);
    }
    D_BOUNDS.at(d)
}

// The bounds of Self in a trait, or of an associated or opaque type
pub fn traits_above(d: usize) -> usize {
    if D_SUPER.at(d) == 0 {
        D_SUPER.put(d, 1);
        read_parameters(d);
        go_to(d);
        let mut t = 0;
        let k = definition(d);
        if k == TRAIT || k == TRAIT_ALIAS {
            t = parameter_type(own_parameters(d));
        } else if k == ALIAS {
            t = new_type(Y_ASSOCIATED, d, identity(d), 0);
        } else {
            t = new_type(Y_OPAQUE, d, identity(d), 0);
        }
        // first only the bounds written behind the name: the conditions may need them
        let first = lower_bounds(t, D_OTHER.at(d), 1);
        D_SUPER.put(d, first);
        if k == TRAIT && D_GENERICS.at(d) != 0 {
            let mut c = N_B.at(D_GENERICS.at(d));
            let mut list = first;
            while c != 0 {
                if is_parameter_name(N_A.at(c), own_parameters(d)) {
                    list = lower_bounds(t, N_B.at(c), list);
                }
                c = N_NEXT.at(c);
            }
            D_SUPER.put(d, list);
        }
        go_back();
    }
    D_SUPER.at(d)
}

// ------ T::Item without its trait

static ITEM_LIST: Number = Number::new();

fn item_in_bounds(t: usize, bounds: usize, name: usize) -> usize {
    let mut b = bounds;
    while b != 0 {
        if N_B.at(b) == 0 {
            let path = N_A.at(b);
            let d = trait_of_bound(path);
            if definition(d) == TRAIT && may_have(d, name) {
                let arguments = lower_arguments(d, last_segment(path), list_of(t));
                let item = trait_with(d, arguments, name);
                if item != 0 {
                    ITEM_LIST.set(FOUND_LIST.get());
                    return item;
                }
            }
        }
        b = N_NEXT.at(b);
    }
    0
}

// Whether a trait or one above it has a type with this name, without looking at arguments
fn may_have(d: usize, name: usize) -> bool {
    if member_of(d, name, TYPES) != 0 {
        return true;
    }
    go_to(d);
    let mut result = false;
    let mut b = D_OTHER.at(d);
    while b != 0 && !result {
        if N_B.at(b) == 0 {
            let above = trait_of_bound(N_A.at(b));
            result = definition(above) == TRAIT && may_have(above, name);
        }
        b = N_NEXT.at(b);
    }
    if D_GENERICS.at(d) != 0 {
        let mut c = N_B.at(D_GENERICS.at(d));
        while c != 0 && !result {
            if is_parameter_name(N_A.at(c), own_parameters(d)) {
                b = N_B.at(c);
                while b != 0 && !result {
                    let above = trait_of_bound(N_A.at(b));
                    result = definition(above) == TRAIT && may_have(above, name);
                    b = N_NEXT.at(b);
                }
            }
            c = N_NEXT.at(c);
        }
    }
    go_back();
    result
}

fn item_of_parameter(p: usize, t: usize, name: usize) -> usize {
    let mut owner = OWNER.get();
    let here = HERE.get();
    while owner != 0 {
        HERE.set(D_MODULE.at(owner));
        let mut found = 0;
        if owner == D_PARENT.at(p) {
            found = item_in_bounds(t, D_OTHER.at(p), name);
        }
        if found == 0 && D_GENERICS.at(owner) != 0 && definition(owner) != IMPORT {
            let mut c = N_B.at(D_GENERICS.at(owner));
            while c != 0 && found == 0 {
                if is_parameter_name(N_A.at(c), p) {
                    found = item_in_bounds(t, N_B.at(c), name);
                }
                c = N_NEXT.at(c);
            }
        }
        if found == 0 && owner == D_PARENT.at(p) && definition(owner) == TRAIT && D_NAME.at(p) == W_SELF_TYPE && may_have(owner, name) {
            found = trait_with(owner, identity(owner), name);
            ITEM_LIST.set(FOUND_LIST.get());
        }
        HERE.set(here);
        if found != 0 {
            return found;
        }
        owner = generic_parent(owner);
    }
    0
}

static BY_SELF: Number = Number::new(); // 1 if the type was written as Self

// Self::Item in an impl of a trait
fn item_of_impl(t: usize, name: usize) -> usize {
    let owner = self_owner(OWNER.get());
    let mut item = 0;
    if owner != 0 && definition(owner) == IMPL && D_NODE.at(owner) != 0 {
        let q = impl_bound(owner);
        if first_part(Q_LIST.at(q)) == t || IN_BODY.get() != 0 {
            item = trait_with(Q_TRAIT.at(q), Q_LIST.at(q), name);
            ITEM_LIST.set(FOUND_LIST.get());
        }
    }
    item
}

pub fn associated_of(t: usize, name: usize, segment: usize) -> usize {
    let mut item = 0;
    let k = kind_of(t);
    let by_self = BY_SELF.get();
    BY_SELF.set(0);
    if by_self != 0 {
        item = item_of_impl(t, name);
    }
    if item == 0 && k == Y_PARAMETER {
        item = item_of_parameter(second_of(t), t, name);
    }
    if item == 0 && by_self == 0 {
        item = item_of_impl(t, name);
    }
    if item == 0 && (k == Y_ASSOCIATED || k == Y_OPAQUE) {
        let mut q = traits_above(first_of(t));
        while q > 1 && item == 0 {
            if Q_ITEM.at(q) == 0 && may_have(Q_TRAIT.at(q), name) {
                item = trait_with(Q_TRAIT.at(q), put_in_list(Q_LIST.at(q), second_of(t)), name);
                ITEM_LIST.set(FOUND_LIST.get());
            }
            q = Q_NEXT.at(q);
        }
    }
    if item == 0 {
        // a condition of a function or impl for this very type
        let mut d = OWNER.get();
        while d != 0 && item == 0 {
            let mut q = bounds_of(d);
            while q > 1 && item == 0 {
                if Q_ITEM.at(q) == 0 && first_part(Q_LIST.at(q)) == t {
                    item = trait_with(Q_TRAIT.at(q), Q_LIST.at(q), name);
                    ITEM_LIST.set(FOUND_LIST.get());
                }
                q = Q_NEXT.at(q);
            }
            d = generic_parent(d);
        }
    }
    if item == 0 {
        say_type(t);
        say(b"::");
        say_name(name);
        fail_at(N_TOKEN.at(segment), b": unknown associated type");
    }
    let arguments = lower_arguments(item, segment, ITEM_LIST.get());
    settle_type(new_type(Y_ASSOCIATED, item, arguments, 0))
}

pub fn first_part(l: usize) -> usize {
    list_at(l, 0)
}

// ------ dyn

static OBJECT_AUTO: Table<100> = Table::new();

pub fn is_auto(d: usize) -> bool {
    has(d, AUTO)
}

fn sort_autos(count: usize) {
    for i in 1..count {
        let mut j = i;
        while j > 0 && OBJECT_AUTO.at(j - 1) > OBJECT_AUTO.at(j) {
            let d = OBJECT_AUTO.at(j);
            OBJECT_AUTO.put(j, OBJECT_AUTO.at(j - 1));
            OBJECT_AUTO.put(j - 1, d);
            j -= 1;
        }
    }
}

// The dyn type: arguments of the trait without Self, then the given associated types. Its third part is a list of numbers:
// auto traits, 0, definitions of the associated types
pub fn lower_object(bounds: usize) -> usize {
    let mut autos = 0;
    let mut main = 0;
    let mut path = 0;
    let mut b = bounds;
    while b != 0 {
        let d = trait_of_bound(N_A.at(b));
        if is_auto(d) {
            let mut known = false;
            for i in 0..autos {
                known = known || OBJECT_AUTO.at(i) == d;
            }
            if !known {
                OBJECT_AUTO.put(autos, d);
                autos += 1;
            }
        } else {
            main = d;
            path = N_A.at(b);
        }
        b = N_NEXT.at(b);
    }
    sort_autos(autos);
    let forms = mark_forms();
    for i in 0..autos {
        push_form(OBJECT_AUTO.at(i));
    }
    push_form(0);
    if main == 0 {
        return new_type(Y_OBJECT, 0, 0, form_list(forms));
    }
    let nobody = new_type(Y_ERROR, 0, 0, 0); // stands for Self
    let s = last_segment(path);
    let arguments = lower_arguments(main, s, list_of(nobody));
    let mut q = 1;
    if N_C.at(s) == 2 {
        let mut result = unit();
        if N_D.at(s) != 0 {
            result = lower_type(N_D.at(s));
        }
        let item = trait_with(main, arguments, intern(b"Output"));
        q = new_bound(D_PARENT.at(item), FOUND_LIST.get(), item, result, 1);
    } else {
        q = lower_bindings(main, arguments, N_B.at(s), 1);
    }
    object_type(main, list_behind(arguments, 1), q, forms)
}

// Associated types that the traits above fix are not written, so they are not kept here
fn object_type(main: usize, arguments: usize, bindings: usize, forms: usize) -> usize {
    let m = mark_list();
    push_list(arguments);
    // in the order of the definitions
    let mut last = 0;
    loop {
        let mut least = 0;
        let mut q = bindings;
        while q > 1 {
            if Q_ITEM.at(q) > last && (least == 0 || Q_ITEM.at(q) < Q_ITEM.at(least)) {
                least = q;
            }
            q = Q_NEXT.at(q);
        }
        if least == 0 {
            break;
        }
        last = Q_ITEM.at(least);
        push_form(last);
        push(Q_VALUE.at(least));
    }
    let parts = new_list(m);
    new_type(Y_OBJECT, main, parts, form_list(forms))
}

// Lists of definitions, equal ones have the same number: names made of their numbers
static FORM: Table<1000> = Table::new();
static FORM_TOP: Number = Number::new();
static FORM_START: Table<1000000> = Table::new();
static FORM_COUNT: Table<1000000> = Table::new();
static FORM_PART: Table<10000000> = Table::new();
static FORMS: Number = Number::new();
static FORM_PARTS: Number = Number::new();

fn mark_forms() -> usize {
    FORM_TOP.get()
}

fn push_form(d: usize) {
    FORM.put(FORM_TOP.next(), d);
}

fn form_list(mark: usize) -> usize {
    let count = FORM_TOP.get() - mark;
    FORM_TOP.set(mark);
    for f in 1..FORMS.get() + 1 {
        if FORM_COUNT.at(f) == count {
            let mut i = 0;
            while i < count && FORM_PART.at(FORM_START.at(f) + i) == FORM.at(mark + i) {
                i += 1;
            }
            if i == count {
                return f;
            }
        }
    }
    let f = FORMS.next() + 1;
    FORM_START.put(f, FORM_PARTS.get());
    FORM_COUNT.put(f, count);
    for i in 0..count {
        FORM_PART.put(FORM_PARTS.next(), FORM.at(mark + i));
    }
    f
}

pub fn object_autos(t: usize) -> usize {
    let f = third_of(t);
    let mut n = 0;
    while FORM_PART.at(FORM_START.at(f) + n) != 0 {
        n += 1;
    }
    n
}

pub fn object_items(t: usize) -> usize {
    FORM_COUNT.at(third_of(t)) - object_autos(t) - 1
}

pub fn object_item(t: usize, i: usize) -> usize {
    FORM_PART.at(FORM_START.at(third_of(t)) + object_autos(t) + 1 + i)
}

// Arguments of the trait of a dyn type with this Self
pub fn object_arguments(t: usize, of: usize) -> usize {
    list_with(of, list_before(second_of(t), list_count(second_of(t)) - object_items(t)))
}

pub fn object_value(t: usize, i: usize) -> usize {
    list_at(second_of(t), list_count(second_of(t)) - object_items(t) + i)
}

// A dyn type for the table of a trait with these arguments, of which the first one is Self. Tables do not name associated types
pub fn object_of(of_trait: usize, arguments: usize) -> usize {
    let forms = mark_forms();
    push_form(0);
    new_type(Y_OBJECT, of_trait, list_behind(arguments, 1), form_list(forms))
}

// The same type without its auto traits
pub fn plain_object(t: usize) -> usize {
    let forms = mark_forms();
    push_form(0);
    for i in 0..object_items(t) {
        push_form(object_item(t, i));
    }
    new_type(Y_OBJECT, first_of(t), second_of(t), form_list(forms))
}

// ------ impl blocks

static M_BOUND: Table<MAX_DEFINITIONS> = Table::new();

// Trait and arguments of an impl
pub fn impl_bound(d: usize) -> usize {
    if M_BOUND.at(d) == 0 {
        let of = type_of(d);
        go_to(d);
        let path = D_NODE.at(d);
        let of_trait = trait_of_bound(path);
        let arguments = lower_arguments(of_trait, last_segment(path), list_of(of));
        go_back();
        M_BOUND.put(d, new_bound(of_trait, arguments, 0, 0, 1));
    }
    M_BOUND.at(d)
}

const IMPL_HASHES: usize = 1048576;
static IMPL_HASH: Table<IMPL_HASHES> = Table::new();
static V_IMPL: Table<4000000> = Table::new();
static V_TRAIT: Table<4000000> = Table::new();
static V_HEAD: Table<4000000> = Table::new();
static V_NEXT: Table<4000000> = Table::new();
static ENTERED: Number = Number::new();
static IMPLS_DONE: Number = Number::new();

// What the outermost part of a type is, 0 if it can be anything
pub fn head_of(t: usize) -> usize {
    let k = kind_of(t);
    if k <= LAST_SIMPLE {
        return k;
    }
    if k == Y_DEFINED {
        return 1000 + first_of(t);
    }
    if k == Y_OBJECT {
        return 100000000 + first_of(t);
    }
    if k == Y_REFER || k == Y_POINTER {
        return k * 2 + second_of(t);
    }
    if k == Y_LIMITED {
        let head = head_of(first_of(t));
        if head == 0 {
            return 0;
        }
        return 500 + head;
    }
    if k == Y_TUPLE {
        return 100 + list_count(second_of(t));
    }
    if k == Y_SLICE || k == Y_ARRAY || k == Y_FUNCTION {
        return k + 200;
    }
    0
}

fn impl_hash(of_trait: usize, head: usize) -> usize {
    (of_trait * 40503 + head * 2654435) % IMPL_HASHES
}

fn enter_impl(d: usize, of_trait: usize, head: usize) {
    let v = ENTERED.next() + 1;
    let h = impl_hash(of_trait, head);
    V_IMPL.put(v, d);
    V_TRAIT.put(v, of_trait);
    V_HEAD.put(v, head);
    V_NEXT.put(v, IMPL_HASH.at(h));
    IMPL_HASH.put(h, v);
}

// The head of the type of an impl. A constant among its arguments can itself need the impls, so they are not looked at
fn own_head(d: usize) -> usize {
    let n = D_OTHER.at(d);
    if node(n) == T_ARRAY {
        return Y_ARRAY + 200;
    }
    if node(n) == T_PATH && N_B.at(N_A.at(n)) == 0 {
        let path = N_A.at(n);
        go_to(d);
        work_at(n);
        let mut of = 0;
        if N_NEXT.at(N_A.at(path)) != 0 || find_parameter(d, segment_name(N_A.at(path))) == 0 {
            of = resolve(path, HERE.get(), TYPES);
        }
        go_back();
        if of != 0 && REST.get() == 0 && (definition(of) == STRUCT || definition(of) == ENUM || definition(of) == UNION) {
            return 1000 + of;
        }
    }
    head_of(type_of(d))
}

// Enters all impl blocks read since the last time
pub fn enter_impls() {
    while IMPLS_DONE.get() < IMPLS.get() {
        let d = IMPL_AT.at(IMPLS_DONE.next());
        if has(d, NEGATIVE) || attribute(d, b"rustc_reservation_impl") != 0 {
            continue;
        }
        if D_NODE.at(d) == 0 {
            enter_impl(d, 0, own_head(d));
        } else {
            go_to(d);
            work_at(D_NODE.at(d));
            let of_trait = trait_of_bound(D_NODE.at(d));
            go_back();
            enter_impl(d, of_trait, own_head(d));
        }
    }
}

// The entries for a trait (0: impl without trait) and a head
pub fn first_impl(of_trait: usize, head: usize) -> usize {
    if IMPLS_DONE.get() < IMPLS.get() {
        enter_impls();
    }
    let mut v = IMPL_HASH.at(impl_hash(of_trait, head));
    while v != 0 && (V_TRAIT.at(v) != of_trait || V_HEAD.at(v) != head) {
        v = V_NEXT.at(v);
    }
    v
}

pub fn next_impl(before: usize) -> usize {
    let mut v = V_NEXT.at(before);
    while v != 0 && (V_TRAIT.at(v) != V_TRAIT.at(before) || V_HEAD.at(v) != V_HEAD.at(before)) {
        v = V_NEXT.at(v);
    }
    v
}

pub fn entered_impl(v: usize) -> usize {
    V_IMPL.at(v)
}

// ------ Definitions the language itself knows: #[lang = "..."]

static LANGUAGE: Table<2000000> = Table::new(); // by name

pub fn enter_language_items() {
    for d in 1..DEFINITIONS.get() {
        let name = attribute_text(d, b"lang");
        if name != 0 && definition(d) != IMPL {
            LANGUAGE.put(name, d);
        }
    }
}

pub fn language(name: &[u8]) -> usize {
    LANGUAGE.at(intern(name))
}

pub fn language_named(name: usize) -> usize {
    LANGUAGE.at(name)
}
