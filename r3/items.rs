// Attributes, crates, modules and their items
use crate::*;

pub const MAX_CRATES: usize = 1000;
const MAX_SETTINGS: usize = 100000;

pub static CRATES: Number = Number::new();
pub static CRATE: Number = Number::new(); // at work
pub static C_ID: Table<MAX_CRATES> = Table::new();
pub static C_NAME: Table<MAX_CRATES> = Table::new();
pub static C_ROOT: Table<MAX_CRATES> = Table::new(); // module
pub static C_FILE: Table<MAX_CRATES> = Table::new();
pub static C_EDITION: Table<MAX_CRATES> = Table::new();
pub static C_SETTINGS: Table<MAX_CRATES> = Table::new(); // list
pub static C_NO_CORE: Table<MAX_CRATES> = Table::new(); // 1 for no_std, 2 for no_core

// Settings of a crate: cfg name[=value], env name=value, extern name crate
pub static SETTINGS: Number = Number::new();
pub static SETTING_KIND: Table<MAX_SETTINGS> = Table::new(); // first letter
static X_NAME: Table<MAX_SETTINGS> = Table::new();
static X_VALUE: Table<MAX_SETTINGS> = Table::new();
pub static X_NEXT: Table<MAX_SETTINGS> = Table::new();
static X_CRATE: Table<MAX_SETTINGS> = Table::new(); // the crate of an extern, once it is known

pub static IMPLS: Number = Number::new(); // all impl blocks in the order in which they were read
pub static IMPL_AT: Table<2000000> = Table::new();

pub fn new_setting(crate_: usize, kind: usize, name: usize, value: usize) {
    let x = SETTINGS.next() + 1;
    limit(x, MAX_SETTINGS);
    SETTING_KIND.put(x, kind);
    X_NAME.put(x, name);
    X_VALUE.put(x, value);
    X_NEXT.put(x, C_SETTINGS.at(crate_));
    C_SETTINGS.put(crate_, x);
}

// The setting of this crate or of all (crate 0), 0 if there is none
pub fn setting(crate_: usize, kind: u8, name: usize) -> usize {
    let mut x = C_SETTINGS.at(crate_);
    while x != 0 {
        if X_NAME.at(x) == name && SETTING_KIND.at(x) == kind as usize {
            return x;
        }
        x = X_NEXT.at(x);
    }
    if crate_ != 0 {
        return setting(0, kind, name);
    }
    0
}

pub fn setting_value(x: usize) -> usize {
    X_VALUE.at(x)
}

// ------ Attributes

static CONDITION_END: Number = Number::new();

// cfg(...): the condition at token t
fn holds(t: usize) -> bool {
    let name = K_VALUE.at(t);
    let k = K_KIND.at(t + 1) as usize;
    if k == OPEN {
        let end = K_VALUE.at(t + 1);
        let mut i = t + 2;
        let all = is_name(name, b"all");
        if is_name(name, b"version") {
            CONDITION_END.set(end + 1);
            return true;
        }
        let mut result = all;
        while i < end {
            let one = holds(i);
            i = CONDITION_END.get();
            if K_KIND.at(i) as usize == COMMA {
                i += 1;
            }
            if is_name(name, b"not") {
                result = !one;
            } else if all {
                result = result && one;
            } else {
                result = result || one;
            }
        }
        CONDITION_END.set(end + 1);
        return result;
    }
    if k == ASSIGN {
        name_name(name);
        name_byte(b'=');
        name_name(K_VALUE.at(t + 2));
        CONDITION_END.set(t + 3);
        return setting(CRATE.get(), b'c', name_done()) != 0;
    }
    CONDITION_END.set(t + 1);
    if name == W_TRUE || name == W_FALSE {
        return name == W_TRUE;
    }
    setting(CRATE.get(), b'c', name) != 0
}

pub fn condition_holds(t: usize) -> bool {
    holds(t)
}

pub fn behind_condition() -> usize {
    CONDITION_END.get()
}

fn add_attribute(list: usize, start: usize, end: usize) -> usize {
    if K_KIND.at(start) as usize == NAME && is_name(K_VALUE.at(start), b"cfg_attr") {
        let mut result = list;
        if holds(start + 2) {
            let close = K_VALUE.at(start + 1);
            let mut i = CONDITION_END.get() + 1;
            while i < close {
                let first = i;
                while i < close && K_KIND.at(i) as usize != COMMA {
                    i = behind(i);
                }
                result = add_attribute(result, first, i);
                i += 1;
            }
        }
        return result;
    }
    if K_KIND.at(start) as usize == NAME && K_VALUE.at(start) == W_UNSAFE {
        // unsafe(no_mangle)
        return add_attribute(list, start + 2, end - 1);
    }
    if K_KIND.at(start) as usize == COLONS {
        // ::core::prelude::v1::derive(...)
        let mut last = start + 1;
        while K_KIND.at(last + 1) as usize == COLONS {
            last += 2;
        }
        return add_attribute(list, last, end);
    }
    join(list, new_node(A_ATTRIBUTE, start, end, 0, start))
}

pub fn read_attributes(list: usize) -> usize {
    let mut result = list;
    while is(HASH) && ahead(1) == OPEN_SQUARE {
        let open = P.get() + 1;
        result = add_attribute(result, open + 1, K_VALUE.at(open));
        P.set(K_VALUE.at(open) + 1);
    }
    result
}

fn read_inner_attributes(list: usize) -> usize {
    let mut result = list;
    while is(HASH) && ahead(1) == NOT && ahead(2) == OPEN_SQUARE {
        let open = P.get() + 2;
        result = add_attribute(result, open + 1, K_VALUE.at(open));
        P.set(K_VALUE.at(open) + 1);
    }
    result
}

pub fn skip_attributes() {
    while is(HASH) {
        let mut open = P.get() + 1;
        if ahead(1) == NOT {
            open += 1;
        }
        P.set(K_VALUE.at(open) + 1);
    }
}

pub fn skip_inner_attributes() {
    while is(HASH) && ahead(1) == NOT {
        P.set(K_VALUE.at(P.get() + 2) + 1);
    }
}

pub fn attributes_allow(list: usize) -> bool {
    let mut a = list;
    while a != 0 {
        let t = N_A.at(a);
        if K_KIND.at(t) as usize == NAME {
            let name = K_VALUE.at(t);
            if is_name(name, b"cfg") && !holds(t + 2) || is_name(name, b"test") || is_name(name, b"bench") {
                return false;
            }
        }
        a = N_NEXT.at(a);
    }
    true
}

// ------ Names of a module, enum, trait or impl

const SCOPE_HASHES: usize = 16777216;
static SCOPE_HASH: Table<SCOPE_HASHES> = Table::new();
static D_SAME: Table<MAX_DEFINITIONS> = Table::new();

fn scope_hash(owner: usize, name: usize) -> usize {
    (owner * 7919 + name * 104729 + owner / 65536) % SCOPE_HASHES
}

pub fn enter(d: usize) {
    let h = scope_hash(D_PARENT.at(d), D_NAME.at(d));
    D_SAME.put(d, SCOPE_HASH.at(h));
    SCOPE_HASH.put(h, d);
}

// The definitions with this name, one after the other
pub fn first_named(owner: usize, name: usize) -> usize {
    let mut d = SCOPE_HASH.at(scope_hash(owner, name));
    while d != 0 && (D_PARENT.at(d) != owner || D_NAME.at(d) != name) {
        d = D_SAME.at(d);
    }
    d
}

pub fn next_named(before: usize) -> usize {
    let mut d = D_SAME.at(before);
    while d != 0 && (D_PARENT.at(d) != D_PARENT.at(before) || D_NAME.at(d) != D_NAME.at(before)) {
        d = D_SAME.at(d);
    }
    d
}

pub fn crate_module() -> usize {
    C_ROOT.at(CRATE.get())
}

// The module, not the one of a block, that holds this one
pub fn real_module(module: usize) -> usize {
    let mut m = module;
    while has(m, ANONYMOUS) {
        m = D_PARENT.at(m);
    }
    m
}

// ------ Items

// Of pub, pub(crate) ...: the module that sees it, 0 for all
static IS_PUBLIC: Number = Number::new();

fn read_visibility() -> usize {
    IS_PUBLIC.set(0);
    if is_word(W_CRATE) && ahead(1) != COLONS {
        next();
        IS_PUBLIC.set(1);
        return crate_module();
    }
    if !take_word(W_PUB) {
        return real_module(HERE.get());
    }
    IS_PUBLIC.set(1);
    read_limits()
}

// Behind pub
fn read_limits() -> usize {
    if is(OPEN) && ahead(1) == NAME {
        let v = K_VALUE.at(P.get() + 1);
        let close = value();
        if v == W_CRATE || v == W_IN {
            P.set(close + 1);
            return crate_module();
        }
        if v == W_SUPER && P.get() + 2 == close {
            P.set(close + 1);
            return D_PARENT.at(real_module(HERE.get()));
        }
        if v == W_SELF && P.get() + 2 == close {
            P.set(close + 1);
            return real_module(HERE.get());
        }
    }
    0
}

// At a statement: attributes were read
pub fn is_item_start() -> bool {
    if kind() != NAME {
        return false;
    }
    let v = value();
    let k = ahead(1);
    let w = K_VALUE.at(P.get() + 1);
    if v == W_CONST {
        return k == NAME && w != W_MOVE && w != W_FOR && w != W_STATIC;
    }
    if v == W_SAFE || v == W_FINAL {
        return k == NAME && is_reserved(w) && w != W_AS;
    }
    if v == W_UNSAFE {
        return k == NAME;
    }
    if v == W_STATIC {
        return k == NAME && w != W_MOVE;
    }
    if v == W_ASYNC {
        return k == NAME && w == W_FN;
    }
    if v == W_UNION || v == W_AUTO {
        return k == NAME && !is_reserved(w) || v == W_AUTO && k == NAME && w == W_TRAIT;
    }
    if v == W_MACRO_RULES {
        return k == NOT;
    }
    if v == W_MACRO {
        return k == NAME;
    }
    if v == W_CRATE {
        return k != COLONS;
    }
    v == W_FN || v == W_STRUCT || v == W_ENUM || v == W_TRAIT || v == W_IMPL || v == W_TYPE || v == W_USE || v == W_MOD || v == W_EXTERN || v == W_PUB
}

// Without reading it: to its semicolon or brace
pub fn skip_item() {
    read_visibility();
    take_word(W_SAFE);
    take_word(W_FINAL);
    let mut to_semicolon = is_word(W_USE) || is_word(W_STATIC) || is_word(W_TYPE);
    if is_word(W_CONST) && !(ahead(1) == NAME && is_function_word(K_VALUE.at(P.get() + 1))) {
        to_semicolon = true;
    }
    loop {
        if is(END) || is(CLOSE_BRACE) {
            return;
        }
        if take(SEMICOLON) {
            return;
        }
        let k = kind();
        let after = behind(P.get());
        P.set(after);
        if k == OPEN_BRACE && !to_semicolon {
            return;
        }
    }
}

fn read_generics() -> usize {
    let t = P.get();
    let generics = new_node(A_GENERICS, 0, 0, 0, t);
    if !take_start(LESS) {
        return generics;
    }
    let mut list = 0;
    while !starts(GREATER) {
        let wanted = read_attributes(0);
        let name = P.get();
        if take_lifetime() {
            if take(COLON) {
                while is(LIFETIME) || is(ADD) {
                    next();
                }
            }
        } else if take_word(W_CONST) {
            let place = take_name();
            expect(COLON);
            let of = read_type();
            let mut usual = 0;
            if take(ASSIGN) {
                usual = read_type_or_constant();
            }
            let one = new_node(A_PARAMETER, place, 0, usual, place);
            N_D.put(one, of);
            list = join(list, one);
        } else {
            next();
            let mut bounds = 0;
            if take(COLON) {
                bounds = read_bounds();
            }
            let mut usual = 0;
            if take(ASSIGN) {
                usual = read_type();
            }
            let one = new_node(A_PARAMETER, name, bounds, usual, name);
            if attributes_allow(wanted) {
                list = join(list, one);
            }
        }
        if !starts(GREATER) {
            expect(COMMA);
        }
    }
    take_start(GREATER);
    N_A.put(generics, list);
    generics
}

fn read_conditions(generics: usize) {
    if !take_word(W_WHERE) {
        return;
    }
    let mut list = N_B.at(generics);
    while !is(OPEN_BRACE) && !is(SEMICOLON) && !is(ASSIGN) && !is(END) {
        let wanted = attributes_allow(read_attributes(0));
        let t = P.get();
        if take_lifetime() {
            expect(COLON);
            while is(LIFETIME) || is(ADD) {
                next();
            }
        } else {
            skip_for();
            let of = read_type();
            expect(COLON);
            let bounds = read_bounds();
            if wanted {
                list = join(list, new_node(A_CONDITION, of, bounds, 0, t));
            }
        }
        if !take(COMMA) {
            break;
        }
    }
    N_B.put(generics, list);
}

fn own_type(t: usize) -> usize {
    let name = new_token(NAME, W_SELF_TYPE, 0, K_PLACE.at(t));
    new_node(T_PATH, path_of_token(name), 0, 0, t)
}

// self, &self, &mut self, self: T
fn self_parameter() -> usize {
    let start = P.get();
    let mut refers = false;
    let mut mutable = 0;
    if is(AND) {
        next();
        take_lifetime();
        refers = true;
        if take_word(W_MUT) {
            mutable = 1;
        }
    } else if is_word(W_MUT) && ahead(1) == NAME && K_VALUE.at(P.get() + 1) == W_SELF {
        next();
        mutable = 2;
    }
    if !is_word(W_SELF) || ahead(1) == COLONS {
        P.set(start);
        return 0;
    }
    let name = P.get();
    next();
    let mut of = 0;
    if !refers && take(COLON) {
        of = read_type();
    } else {
        of = own_type(name);
        if refers {
            of = new_node(T_REFER, of, mutable, 0, name);
            mutable = 0;
        }
    }
    let pattern = new_node(P_BIND, name, mutable, 0, name);
    new_node(A_ARGUMENT, pattern, of, 0, name)
}

fn is_typed_pattern() -> bool {
    if EDITION.get() != 2015 {
        return true;
    }
    // without a name in traits of 2015
    if is(AND) || is_word(W_MUT) || is_word(W_UNDERSCORE) || is(OPEN) {
        let start = P.get();
        let nodes = NODES.get();
        if is(AND) && ahead(1) == LIFETIME {
            return false;
        }
        let skim = SKIM.get();
        SKIM.set(1);
        read_pattern();
        SKIM.set(skim);
        let result = is(COLON);
        P.set(start);
        SPLIT.set(0);
        NODES.set(nodes);
        return result;
    }
    is_free_name() && ahead(1) == COLON
}

fn read_function(d: usize, abi: usize) {
    let generics = read_generics();
    D_GENERICS.put(d, generics);
    let t = P.get();
    expect(OPEN);
    let mut list = 0;
    let signature = new_node(A_SIGNATURE, 0, 0, 0, t);
    let mut before = read_attributes(0); // of the first one
    let first = self_parameter();
    if first != 0 {
        set_flag(d, HAS_SELF);
        list = first;
        if !is(CLOSE) {
            expect(COMMA);
        }
        before = 0;
    }
    while !is(CLOSE) {
        let wanted = read_attributes(before);
        before = 0;
        let place = P.get();
        if take(DOTS3) {
            N_C.put(signature, 1);
        } else {
            let mut pattern = 0;
            if definition(D_PARENT.at(d)) != TRAIT || is_typed_pattern() {
                pattern = read_pattern();
                expect(COLON);
            } else {
                pattern = new_node(P_ANY, 0, 0, 0, place);
            }
            if take(DOTS3) {
                N_C.put(signature, 1);
            } else {
                let of = read_type();
                if attributes_allow(wanted) {
                    list = join(list, new_node(A_ARGUMENT, pattern, of, 0, place));
                }
            }
        }
        if !is(CLOSE) {
            expect(COMMA);
        }
    }
    next();
    N_A.put(signature, list);
    if take(ARROW) {
        let result = read_type();
        N_B.put(signature, result);
    }
    N_D.put(signature, abi);
    D_NODE.put(d, signature);
    read_conditions(generics);
    if is(OPEN_BRACE) {
        D_BODY.put(d, P.get());
        let first = P.get();
        P.set(value() + 1);
        find_impl(d, first, P.get());
        if attribute(d, b"target_feature") != 0 {
            D_BODY.put(d, stopping_body());
        }
    } else {
        expect(SEMICOLON);
    }
}

// Programs run functions for extensions of the processor only if there are some, and R3 always says that there are none
static STOPPING_BODY: Number = Number::new();

fn stopping_body() -> usize {
    if STOPPING_BODY.get() == 0 {
        STOPPING_BODY.set(TOKENS.get());
        emit(b"{ _core::intrinsics::abort() }", 0);
        finish_tokens(STOPPING_BODY.get());
    }
    STOPPING_BODY.get()
}

fn read_tuple_fields(d: usize) {
    next();
    let mut index = 0;
    while !is(CLOSE) {
        let attributes = read_attributes(0);
        let visible = read_visibility();
        let t = P.get();
        let of = read_type();
        if attributes_allow(attributes) {
            name_number(index);
            let f = new_definition(FIELD, name_done(), d);
            D_NODE.put(f, of);
            D_INDEX.put(f, index);
            D_VISIBLE.put(f, visible);
            D_ATTRIBUTES.put(f, attributes);
            D_TOKEN.put(f, t);
            D_MODULE.put(f, HERE.get());
            enter(f);
            index += 1;
        }
        if !is(CLOSE) {
            expect(COMMA);
        }
    }
    next();
}

pub fn skip_expression() {
    let skim = SKIM.get();
    let nodes = NODES.get();
    SKIM.set(1);
    expression();
    SKIM.set(skim);
    NODES.set(nodes);
}

fn read_named_fields(d: usize) {
    next();
    let mut index = 0;
    while !is(CLOSE_BRACE) {
        let attributes = read_attributes(0);
        let visible = read_visibility();
        let t = P.get();
        next();
        expect(COLON);
        let of = read_type();
        let mut usual = 0;
        if take(ASSIGN) {
            usual = P.get();
            skip_expression();
        }
        if attributes_allow(attributes) {
            let f = new_definition(FIELD, K_VALUE.at(t), d);
            D_BODY.put(f, usual);
            D_MACROS.put(f, MACROS.get());
            D_NODE.put(f, of);
            D_INDEX.put(f, index);
            D_VISIBLE.put(f, visible);
            D_ATTRIBUTES.put(f, attributes);
            D_TOKEN.put(f, t);
            D_MODULE.put(f, HERE.get());
            enter(f);
            index += 1;
        }
        if !is(CLOSE_BRACE) {
            expect(COMMA);
        }
    }
    next();
}

fn read_struct(d: usize) {
    let generics = read_generics();
    D_GENERICS.put(d, generics);
    read_conditions(generics);
    if is(OPEN_BRACE) {
        D_OTHER.put(d, NAMED_FORM);
        read_named_fields(d);
    } else if is(OPEN) {
        D_OTHER.put(d, TUPLE_FORM);
        read_tuple_fields(d);
        read_conditions(generics);
        expect(SEMICOLON);
    } else {
        expect(SEMICOLON);
    }
}

fn read_enum(d: usize) {
    let generics = read_generics();
    D_GENERICS.put(d, generics);
    read_conditions(generics);
    expect(OPEN_BRACE);
    let mut index = 0;
    while !is(CLOSE_BRACE) {
        let attributes = read_attributes(0);
        let wanted = attributes_allow(attributes);
        read_visibility();
        let t = P.get();
        next();
        let v = new_definition(VARIANT, K_VALUE.at(t), d);
        D_ATTRIBUTES.put(v, attributes);
        D_INDEX.put(v, index);
        D_TOKEN.put(v, t);
        D_MODULE.put(v, HERE.get());
        if is(OPEN) {
            D_OTHER.put(v, TUPLE_FORM);
            read_tuple_fields(v);
        } else if is(OPEN_BRACE) {
            D_OTHER.put(v, NAMED_FORM);
            read_named_fields(v);
        }
        if take(ASSIGN) {
            D_BODY.put(v, P.get());
            D_MACROS.put(v, MACROS.get());
            skip_expression();
        }
        let mut f = D_FIRST.at(v);
        while f != 0 {
            D_VISIBLE.put(f, 0);
            f = D_NEXT.at(f);
        }
        if wanted {
            enter(v);
            index += 1;
        } else {
            // it is the last one of its enum
            let mut before = 0;
            let mut one = D_FIRST.at(d);
            while one != v {
                before = one;
                one = D_NEXT.at(one);
            }
            if before == 0 {
                D_FIRST.put(d, 0);
            } else {
                D_NEXT.put(before, 0);
            }
            D_LAST.put(d, before);
        }
        if !is(CLOSE_BRACE) {
            expect(COMMA);
        }
    }
    next();
}

fn read_members(owner: usize) {
    expect(OPEN_BRACE);
    skip_inner_attributes();
    while !is(CLOSE_BRACE) {
        read_item(HERE.get(), owner);
    }
    next();
}

fn read_impl(d: usize) {
    let mut generics = 0;
    if starts(LESS) && ahead(1) != GREATER_EQUAL {
        generics = read_generics();
    } else {
        generics = new_node(A_GENERICS, 0, 0, 0, P.get());
    }
    D_GENERICS.put(d, generics);
    take_word(W_CONST);
    if is(NOT) && ahead(1) != OPEN_BRACE {
        next();
        set_flag(d, NEGATIVE);
    }
    let first = read_type();
    if take_word(W_FOR) {
        if node(first) != T_PATH {
            wrong(b"trait expected before for");
        }
        D_NODE.put(d, N_A.at(first));
        let of = read_type();
        D_OTHER.put(d, of);
    } else {
        D_OTHER.put(d, first);
    }
    read_conditions(generics);
    IMPL_AT.put(IMPLS.next(), d);
    read_members(d);
}

fn read_trait(d: usize) {
    let generics = read_generics();
    D_GENERICS.put(d, generics);
    if take(ASSIGN) {
        D_KIND.put(d, TRAIT_ALIAS as u8);
        let bounds = read_bounds();
        D_OTHER.put(d, bounds);
        read_conditions(generics);
        expect(SEMICOLON);
        return;
    }
    if take(COLON) {
        let bounds = read_bounds();
        D_OTHER.put(d, bounds);
    }
    read_conditions(generics);
    read_members(d);
}

// ------ use

fn copy_segments(list: usize) -> usize {
    let mut result = 0;
    let mut s = list;
    while s != 0 {
        result = join(result, new_node(A_SEGMENT, N_A.at(s), 0, 0, N_TOKEN.at(s)));
        s = N_NEXT.at(s);
    }
    result
}

fn new_import(prefix: usize, global: usize, name: usize, visible: usize, flags: usize, t: usize) {
    let d = new_definition(IMPORT, name, HERE.get());
    let path = new_path(prefix, t);
    N_D.put(path, global);
    D_NODE.put(d, path);
    D_VISIBLE.put(d, visible);
    D_FLAGS.put(d, flags);
    D_TOKEN.put(d, t);
    D_MACROS.put(d, MACROS.get());
    if flags & GLOB == 0 {
        enter(d);
    } else {
        D_INDEX.put(d, D_INDEX.at(HERE.get())); // the list of the globs of a module
        D_INDEX.put(HERE.get(), d);
    }
}

fn read_import(prefix: usize, global: usize, visible: usize) {
    let t = P.get();
    let mut list = prefix;
    let mut all = global;
    if take(COLONS) {
        if prefix == 0 {
            all = 1;
        }
    }
    loop {
        if take(MUL) {
            new_import(list, all, 0, visible, GLOB, t);
            return;
        }
        if take(OPEN_BRACE) {
            while !is(CLOSE_BRACE) {
                read_import(copy_segments(list), all, visible);
                if !is(CLOSE_BRACE) {
                    expect(COMMA);
                }
            }
            next();
            return;
        }
        take(OPEN_GROUP); // a type given to a macro
        let name = P.get();
        if kind() != NAME && kind() != DOLLAR_CRATE {
            wrong(b"name expected");
        }
        next();
        take(CLOSE_GROUP);
        let is_self = K_VALUE.at(name) == W_SELF && list != 0;
        if !is_self {
            list = join(list, new_node(A_SEGMENT, name, 0, 0, name));
        }
        if take(COLONS) {
            continue;
        }
        let mut last = list;
        while N_NEXT.at(last) != 0 {
            last = N_NEXT.at(last);
        }
        let mut called = K_VALUE.at(N_A.at(last));
        if take_word(W_AS) {
            called = value();
            next();
        }
        if called == W_UNDERSCORE {
            called = 0;
        }
        let mut flags = 0;
        if is_self {
            flags = HAS_SELF; // only what has type names
        }
        new_import(list, all, called, visible, flags, name);
        return;
    }
}

// ------ Files of modules

// Of the path a/b/c.rs, the length of a/b
fn folder_length(name: usize) -> usize {
    let mut n = NAME_LENGTH.at(name);
    while n > 0 && NAME_BYTES.at(NAME_START.at(name) + n - 1) != b'/' {
        n -= 1;
    }
    if n > 0 {
        n -= 1;
    }
    n
}

pub fn folder_of(name: usize) -> usize {
    let n = folder_length(name);
    for i in 0..n {
        name_byte(NAME_BYTES.at(NAME_START.at(name) + i));
    }
    name_done()
}

const MAX_PATH_PARTS: usize = 100;
static PART_START: Table<MAX_PATH_PARTS> = Table::new();

// folder/path with .. and . taken out
pub fn join_folder(folder: usize, path: usize) -> usize {
    if NAME_LENGTH.at(path) > 0 && NAME_BYTES.at(NAME_START.at(path)) == b'/' {
        return path;
    }
    name_name(folder);
    if NAME_LENGTH.at(folder) > 0 {
        name_byte(b'/');
    }
    name_name(path);
    let whole = name_done();
    let start = NAME_START.at(whole);
    let end = start + NAME_LENGTH.at(whole);
    let mut parts = 0;
    let mut at = start;
    while at < end {
        let mut stop_at = at;
        while stop_at < end && NAME_BYTES.at(stop_at) != b'/' {
            stop_at += 1;
        }
        if stop_at == at + 2 && NAME_BYTES.at(at) == b'.' && NAME_BYTES.at(at + 1) == b'.' && parts > 0 {
            parts -= 1;
        } else if !(stop_at == at + 1 && NAME_BYTES.at(at) == b'.') {
            PART_START.put(parts, at);
            parts += 1;
        }
        at = stop_at + 1;
    }
    for i in 0..parts {
        if i > 0 || NAME_BYTES.at(start) == b'/' {
            name_byte(b'/');
        }
        at = PART_START.at(i);
        while at < end && NAME_BYTES.at(at) != b'/' {
            name_byte(NAME_BYTES.at(at));
            at += 1;
        }
    }
    name_done()
}

// Folders of the present file and of its modules
static FILE_FOLDER: Number = Number::new();
static MODULE_FOLDER: Number = Number::new();

fn read_items(module: usize) {
    HERE.set(module);
    let attributes = read_inner_attributes(D_ATTRIBUTES.at(module));
    D_ATTRIBUTES.put(module, attributes);
    let wanted = attributes_allow(attributes);
    while !is(END) && !is(CLOSE_BRACE) {
        if wanted {
            read_item(module, 0);
        } else {
            let after = behind(P.get());
            P.set(after);
        }
    }
}

fn file_with(name: usize, end: &[u8]) -> usize {
    name_name(MODULE_FOLDER.get());
    name_byte(b'/');
    name_name(name);
    name_text(end);
    name_done()
}

fn plain(name: usize) -> usize {
    if starts_with(name, b"r#") {
        for i in 2..NAME_LENGTH.at(name) {
            name_byte(NAME_BYTES.at(NAME_START.at(name) + i));
        }
        return name_done();
    }
    name
}

// The file of a module: its tokens become its items
fn read_file(module: usize, name: usize) {
    let file = find_file(name);
    if file == 0 {
        fail_name(b"file is missing", name);
    }
    let at = P.get();
    let first = read_tokens(F_START.at(file), F_END.at(file));
    P.set(first);
    read_items(module);
    if !is(END) {
        wrong(b"item expected");
    }
    P.set(at);
}

fn read_module(d: usize) {
    let here = HERE.get();
    let macros = MACROS.get();
    let module_folder = MODULE_FOLDER.get();
    let file_folder = FILE_FOLDER.get();
    let own = OWN_MODULE.get();
    let mut name = plain(D_NAME.at(d));
    let path = attribute_text(d, b"path");
    if take(OPEN_BRACE) {
        if path != 0 {
            MODULE_FOLDER.set(join_folder(MODULE_FOLDER.get(), path));
        } else {
            MODULE_FOLDER.set(file_with(name, b""));
        }
        FILE_FOLDER.set(MODULE_FOLDER.get());
        read_items(d);
        expect(CLOSE_BRACE);
    } else {
        expect(SEMICOLON);
        if path != 0 {
            name = join_folder(file_folder, path);
            FILE_FOLDER.set(folder_of(name));
            MODULE_FOLDER.set(FILE_FOLDER.get());
        } else {
            let folder = file_with(name, b"");
            name = file_with(name, b".rs");
            if find_file(name) == 0 {
                name_name(folder);
                name_text(b"/mod.rs");
                name = name_done();
            }
            FILE_FOLDER.set(folder_of(name));
            MODULE_FOLDER.set(folder);
        }
        read_file(d, name);
    }
    HERE.set(here);
    OWN_MODULE.set(own);
    MODULE_FOLDER.set(module_folder);
    FILE_FOLDER.set(file_folder);
    if attribute(d, b"macro_use") == 0 {
        MACROS.set(macros);
    }
}

// ------ One item

fn read_macro(attributes: usize, visible: usize, rules: bool) {
    let t = P.get();
    next();
    let mut owner = HERE.get();
    if rules && attribute_in(attributes, b"macro_export") != 0 {
        owner = crate_module();
    }
    let d = new_definition(MACRO, K_VALUE.at(t), owner);
    D_ATTRIBUTES.put(d, attributes);
    D_VISIBLE.put(d, visible);
    D_TOKEN.put(d, t);
    D_MODULE.put(d, HERE.get());
    if rules {
        set_flag(d, RULES);
        if attribute_in(attributes, b"macro_export") != 0 {
            set_flag(d, EXPORTED);
            D_VISIBLE.put(d, 0);
        }
        add_macro(d);
    } else if is(OPEN) {
        D_NODE.put(d, P.get());
        P.set(value() + 1);
    }
    let braces = is(OPEN_BRACE);
    D_BODY.put(d, P.get());
    note_programs(D_NAME.at(d), P.get(), value());
    P.set(value() + 1);
    if rules && !braces {
        take(SEMICOLON);
    }
    enter(d);
    if attribute_in(attributes, b"rustc_builtin_macro") != 0 {
        D_BODY.put(d, 0);
    }
}

fn read_foreign(abi: usize, attributes: usize) {
    expect(OPEN_BRACE);
    skip_inner_attributes();
    while !is(CLOSE_BRACE) {
        let own = read_attributes(0);
        if !attributes_allow(own) {
            skip_item();
            continue;
        }
        let visible = read_visibility();
        let safe = take_word(W_SAFE);
        if !safe {
            take_word(W_UNSAFE);
        }
        if take_word(W_STATIC) {
            take_word(W_MUT);
            let t = take_name();
            let d = item(STATIC, t, HERE.get(), own, visible);
            set_flag(d, FOREIGN);
            expect(COLON);
            let of = read_type();
            D_NODE.put(d, of);
            expect(SEMICOLON);
        } else if take_word(W_TYPE) {
            let t = take_name();
            item(FOREIGN_TYPE, t, HERE.get(), own, visible);
            expect(SEMICOLON);
        } else if is_macro_call() {
            let path = read_path(true);
            next();
            let open = P.get();
            let end = K_VALUE.at(open) + 1;
            P.set(expand(path, open));
            while !is(END) {
                read_foreign_item(abi, attributes);
            }
            P.set(end);
            take(SEMICOLON);
        } else {
            read_foreign_function(abi, own, visible);
        }
    }
    next();
}

fn read_foreign_item(abi: usize, _attributes: usize) {
    let own = read_attributes(0);
    let visible = read_visibility();
    read_foreign_function(abi, own, visible);
}

fn read_foreign_function(abi: usize, own: usize, visible: usize) {
    take_word(W_SAFE);
    take_word(W_UNSAFE);
    expect_word(W_FN);
    let t = take_name();
    let d = item(FUNCTION, t, HERE.get(), own, visible);
    set_flag(d, FOREIGN + UNSAFE);
    read_function(d, abi);
}

fn item(kind: usize, name: usize, owner: usize, attributes: usize, visible: usize) -> usize {
    let mut called = 0;
    if name != 0 {
        called = K_VALUE.at(name);
        if called == W_UNDERSCORE {
            called = 0;
        }
    }
    let d = new_definition(kind, called, owner);
    D_ATTRIBUTES.put(d, attributes);
    D_VISIBLE.put(d, visible);
    D_TOKEN.put(d, name);
    D_MODULE.put(d, HERE.get());
    D_MACROS.put(d, MACROS.get());
    if name != 0 {
        D_CONTEXT.put(d, K_CONTEXT.at(name));
    }
    if called != 0 {
        enter(d);
    }
    d
}

fn is_macro_call() -> bool {
    if !is_path_start() || starts(LESS) || is(OPEN_GROUP) {
        return false;
    }
    let mut n = 0;
    if kind() == COLONS {
        n = 1;
    }
    while ahead(n + 1) == COLONS && ahead(n + 2) == NAME {
        n += 2;
    }
    ahead(n + 1) == NOT
}

fn skip_to_semicolon() {
    while !is(SEMICOLON) {
        let after = behind(P.get());
        P.set(after);
    }
    next();
}

// Bodies with impl blocks, which count everywhere, or with procedural macros
const MAX_EARLY: usize = 1000000;
pub static EARLY: Number = Number::new();
pub static EARLY_AT: Table<MAX_EARLY> = Table::new();

fn find_impl(d: usize, first: usize, end: usize) {
    // const _: () = { name! { ... } }: only for its impl blocks, which the macros may make
    let nameless = definition(d) == CONSTANT && D_NAME.at(d) == 0;
    for t in first..end {
        if K_KIND.at(t) as usize == NAME && (K_VALUE.at(t) == W_IMPL || is_program_name(K_VALUE.at(t)) || nameless && K_KIND.at(t + 1) as usize == NOT) {
            limit(EARLY.get(), MAX_EARLY);
            EARLY_AT.put(EARLY.next(), d);
            return;
        }
    }
}

pub fn read_item(module: usize, owner: usize) {
    let mut parent = owner;
    if owner == 0 {
        parent = module;
    }
    MESSAGE_PLACE.set(K_PLACE.at(P.get()));
    if take(SEMICOLON) {
        return;
    }
    if is(OPEN_GROUP) {
        next();
        while !is(CLOSE_GROUP) {
            read_item(module, owner);
        }
        next();
        return;
    }
    let attributes = read_attributes(0);
    if !attributes_allow(attributes) {
        skip_item();
        return;
    }
    if is(CLOSE_BRACE) || is(END) {
        return;
    }
    let program = attribute_program(attributes);
    if program != 0 {
        apply_attribute(program, attributes, owner);
        return;
    }
    let begin = P.get();
    let mut visible = read_visibility();
    if owner != 0 && (definition(owner) == TRAIT || D_NODE.at(owner) != 0) {
        visible = 0;
    }
    if is_word(W_IMPL) && ahead(1) == OPEN && K_KIND.at(K_VALUE.at(P.get() + 1) + 1) as usize == NAME && ahead(2) == NAME {
        // impl(crate) trait: who may implement it is not checked
        next();
        P.set(value() + 1);
    }
    let mut flags = 0;
    if is_word(W_FINAL) && ahead(1) == NAME {
        next();
    }
    if is_word(W_DEFAULT) && ahead(1) == NAME {
        next();
        flags |= DEFAULT;
    }
    if attribute_in(attributes, b"rustc_specialization_trait") != 0 {
        flags |= 0;
    }
    if is_word(W_CONST) && ahead(1) == NAME && is_function_word(K_VALUE.at(P.get() + 1)) {
        next();
        flags |= CONST;
    }
    if is_word(W_ASYNC) {
        // not supported: what uses the function does not find it
        skip_item();
        return;
    }
    if is_word(W_UNSAFE) {
        next();
        flags |= UNSAFE;
    }
    if is_word(W_AUTO) && ahead(1) == NAME && K_VALUE.at(P.get() + 1) == W_TRAIT {
        next();
        flags |= AUTO;
    }
    let mut abi = 0;
    if is_word(W_EXTERN) && ahead(1) != NAME || is_word(W_EXTERN) && ahead(1) == NAME && K_VALUE.at(P.get() + 1) != W_CRATE {
        next();
        abi = intern(b"C");
        if is(TEXT) {
            abi = value();
            next();
        }
        if is(OPEN_BRACE) {
            read_foreign(abi, attributes);
            return;
        }
    }
    if take_word(W_FN) {
        let t = P.get();
        next();
        let d = item(FUNCTION, t, parent, attributes, visible);
        set_flag(d, flags);
        read_function(d, abi);
    } else if take_word(W_STRUCT) {
        let d = item(STRUCT, take_name(), parent, attributes, visible);
        read_struct(d);
        derive(d, begin);
    } else if is_word(W_UNION) && ahead(1) == NAME {
        next();
        let d = item(UNION, take_name(), parent, attributes, visible);
        read_struct(d);
        derive(d, begin);
    } else if take_word(W_ENUM) {
        let d = item(ENUM, take_name(), parent, attributes, visible);
        read_enum(d);
        derive(d, begin);
    } else if take_word(W_TRAIT) {
        let d = item(TRAIT, take_name(), parent, attributes, visible);
        set_flag(d, flags);
        read_trait(d);
    } else if take_word(W_IMPL) {
        let d = item(IMPL, 0, parent, attributes, visible);
        set_flag(d, flags);
        read_impl(d);
    } else if take_word(W_TYPE) {
        let d = item(ALIAS, take_name(), parent, attributes, visible);
        set_flag(d, flags);
        let generics = read_generics();
        D_GENERICS.put(d, generics);
        if take(COLON) {
            let bounds = read_bounds();
            D_OTHER.put(d, bounds);
        }
        read_conditions(generics);
        if take(ASSIGN) {
            let of = read_type();
            D_NODE.put(d, of);
        }
        read_conditions(generics);
        expect(SEMICOLON);
    } else if is_word(W_CONST) || is_word(W_STATIC) {
        let is_static = is_word(W_STATIC);
        next();
        if take_word(W_MUT) {
            flags |= MUTABLE;
        }
        let t = P.get();
        next();
        let mut kind = CONSTANT;
        if is_static {
            kind = STATIC;
        }
        let d = item(kind, t, parent, attributes, visible);
        set_flag(d, flags);
        expect(COLON);
        let of = read_type();
        D_NODE.put(d, of);
        if take(ASSIGN) {
            D_BODY.put(d, P.get());
        }
        let first = P.get();
        skip_to_semicolon();
        find_impl(d, first, P.get());
    } else if take_word(W_USE) {
        read_import(0, 0, visible);
        expect(SEMICOLON);
    } else if take_word(W_EXTERN) {
        next();
        read_extern_crate(attributes, visible);
    } else if take_word(W_MOD) {
        let d = item(MODULE, take_name(), parent, attributes, visible);
        read_module(d);
        if !attributes_allow(D_ATTRIBUTES.at(d)) {
            D_NAME.put(d, 0);
        }
    } else if is_word(W_MACRO_RULES) && ahead(1) == NOT && ahead(2) == NAME {
        next();
        next();
        read_macro(attributes, visible, true);
    } else if is_word(W_MACRO) && ahead(1) == NAME {
        next();
        read_macro(attributes, visible, false);
    } else if is_macro_call() {
        read_macro_items(owner);
    } else {
        wrong(b"item expected");
    }
}

// Behind const
fn is_function_word(w: usize) -> bool {
    w == W_FN || w == W_UNSAFE || w == W_EXTERN || w == W_ASYNC || w == W_TRAIT || w == W_IMPL || w == W_AUTO
}

fn read_extern_crate(attributes: usize, visible: usize) {
    let t = P.get();
    let name = value();
    next();
    let mut called = name;
    if take_word(W_AS) {
        called = value();
        next();
    }
    expect(SEMICOLON);
    let mut other = 0;
    if name == W_SELF {
        other = CRATE.get();
    } else {
        other = extern_crate(CRATE.get(), name);
    }
    if other == 0 {
        fail_name(b"crate is not among the input", name);
    }
    if attribute_in(attributes, b"macro_use") != 0 {
        use_macros_of(other);
    }
    if called == W_UNDERSCORE {
        return;
    }
    let d = new_definition(IMPORT, called, HERE.get());
    D_OTHER.put(d, C_ROOT.at(other));
    D_VISIBLE.put(d, visible);
    D_TOKEN.put(d, t);
    set_flag(d, OUTER_CRATE);
    enter(d);
}

// The crate that this one knows by the name
pub fn extern_crate(crate_: usize, name: usize) -> usize {
    let x = setting(crate_, b'e', name);
    if x == 0 {
        return 0;
    }
    let mut i = 1;
    while X_CRATE.at(x) == 0 && i <= CRATES.get() {
        if C_ID.at(i) == X_VALUE.at(x) {
            X_CRATE.put(x, i);
        }
        i += 1;
    }
    X_CRATE.at(x)
}

static USES_CRATE: Bytes<1000000> = Bytes::new(); // 1: yes, 2: no

// Whether a crate uses another one, itself or through others
pub fn uses_crate(crate_: usize, other: usize) -> bool {
    if crate_ == other {
        return true;
    }
    let place = crate_ * MAX_CRATES + other;
    if USES_CRATE.at(place) == 0 {
        USES_CRATE.put(place, 2);
        let mut x = C_SETTINGS.at(crate_);
        while x != 0 {
            if SETTING_KIND.at(x) == b'e' as usize {
                let used = extern_crate(crate_, X_NAME.at(x));
                if used != 0 && uses_crate(used, other) {
                    USES_CRATE.put(place, 1);
                }
            }
            x = X_NEXT.at(x);
        }
    }
    USES_CRATE.at(place) == 1
}

// Reads the items that a macro makes from the arguments at open, or keeps this for later
pub fn use_macro(path: usize, open: usize, owner: usize) {
    if find_macro(path) == 0 {
        wait_for_macro(path, open, owner);
        return;
    }
    P.set(expand(path, open));
    while !is(END) {
        read_item(HERE.get(), owner);
    }
}

// name! { ... } among the items
fn read_macro_items(owner: usize) {
    let path = read_path(true);
    next();
    let open = P.get();
    let end = K_VALUE.at(open) + 1;
    let braces = is(OPEN_BRACE);
    use_macro(path, open, owner);
    P.set(end);
    if !braces {
        expect(SEMICOLON);
    }
}

// Macros that were not known where they were used
const MAX_LATE: usize = 100000;
static LATE: Number = Number::new();
static LATE_PATH: Table<MAX_LATE> = Table::new();
static LATE_OPEN: Table<MAX_LATE> = Table::new();
static LATE_OWNER: Table<MAX_LATE> = Table::new(); // impl or trait, or 0
static LATE_MODULE: Table<MAX_LATE> = Table::new();
static LATE_MACROS: Table<MAX_LATE> = Table::new();

fn wait_for_macro(path: usize, open: usize, owner: usize) {
    let i = LATE.next();
    LATE_PATH.put(i, path);
    LATE_OPEN.put(i, open);
    LATE_OWNER.put(i, owner);
    LATE_MODULE.put(i, HERE.get());
    LATE_MACROS.put(i, MACROS.get());
}

fn read_late_macros() {
    let mut first = 0;
    while first < LATE.get() {
        let last = LATE.get();
        let mut known = 0;
        for i in first..last {
            let path = LATE_PATH.at(i);
            HERE.set(LATE_MODULE.at(i));
            MACROS.set(LATE_MACROS.at(i));
            if find_macro(path) != 0 {
                known += 1;
                P.set(expand(path, LATE_OPEN.at(i)));
                while !is(END) {
                    read_item(HERE.get(), LATE_OWNER.at(i));
                }
            } else {
                wait_for_macro(path, LATE_OPEN.at(i), LATE_OWNER.at(i));
            }
        }
        if known == 0 && WANTED.get() == 0 {
            fail_at(N_TOKEN.at(LATE_PATH.at(first)), b"unknown macro");
        }
        first = last;
        if known == 0 {
            break; // one of the macros still to run makes it
        }
    }
    LATE.set(0);
}

// ------ Crates

pub fn enter_crate(crate_: usize) {
    CRATE.set(crate_);
    EDITION.set(C_EDITION.at(crate_));
    HERE.set(C_ROOT.at(crate_));
    MACROS.set(0);
    SPLIT.set(0);
    SKIM.set(0);
    OWN_MODULE.set(0);
}

// A crate of macros without a file: its settings name them
fn enter_programs(crate_: usize) {
    let mut x = C_SETTINGS.at(crate_);
    while x != 0 {
        if SETTING_KIND.at(x) <= OF_ATTRIBUTE {
            enter_program(X_NAME.at(x), SETTING_KIND.at(x), X_VALUE.at(x));
        }
        x = X_NEXT.at(x);
    }
}

pub fn read_crate(crate_: usize) {
    CRATE.set(crate_);
    let root = new_definition(MODULE, C_NAME.at(crate_), 0);
    D_CRATE.put(root, crate_);
    C_ROOT.put(crate_, root);
    enter_crate(crate_);
    let file = C_FILE.at(crate_);
    if file == W_NOTHING {
        enter_programs(crate_);
        return;
    }
    FILE_FOLDER.set(folder_of(file));
    MODULE_FOLDER.set(FILE_FOLDER.get());
    // no_std has to be known before the first item
    let source = find_file(file);
    if source == 0 {
        fail_name(b"file is missing", file);
    }
    let first = read_tokens(F_START.at(source), F_END.at(source));
    P.set(first);
    let attributes = read_inner_attributes(0);
    if attribute_in(attributes, b"no_core") != 0 {
        C_NO_CORE.put(crate_, 2);
    } else if attribute_in(attributes, b"no_std") != 0 {
        C_NO_CORE.put(crate_, 1);
    }
    P.set(first);
    read_items(root);
    if !is(END) {
        wrong(b"item expected");
    }
    read_late_macros();
    // the modules of a::b::* now, since a name that is looked for later may come around to them in a circle
    for d in root..DEFINITIONS.get() {
        if definition(d) == IMPORT && has(d, GLOB) {
            glob_target(d);
        }
    }
}
