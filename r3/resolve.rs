// What a path means
use crate::*;

pub const TYPES: usize = 1;
pub const VALUES: usize = 2;
pub const MACRO_NAMES: usize = 3;

pub static ALL_READ: Number = Number::new(); // 1 when all crates were read, so that nothing new comes
pub static REST: Number = Number::new(); // the first segment behind the definition, 0 if there is none

fn is_in(d: usize, space: usize) -> bool {
    let k = definition(d);
    if k == VARIANT {
        return space != MACRO_NAMES;
    }
    if space == TYPES {
        return k == MODULE || k == STRUCT || k == ENUM || k == UNION || k == TRAIT || k == ALIAS || k == FOREIGN_TYPE || k == PRIMITIVE || k == TRAIT_ALIAS;
    }
    if space == VALUES {
        return k == FUNCTION || k == CONSTANT || k == STATIC || k == STRUCT && D_OTHER.at(d) != NAMED_FORM;
    }
    k == MACRO || k == PROCEDURAL
}

// Whether a module lies in another one
fn lies_in(module: usize, outer: usize) -> bool {
    let mut m = module;
    while m != 0 {
        if m == outer {
            return true;
        }
        m = D_PARENT.at(m);
    }
    false
}

const COMPILER: usize = 0; // as the module that asks: sees everything

pub fn is_visible(d: usize, module: usize) -> bool {
    D_VISIBLE.at(d) == 0 || module == COMPILER || lies_in(module, D_VISIBLE.at(d))
}

const RESOLVING: usize = 1048576; // flag shifted by the name space: guards against circles

fn known_target(d: usize, space: usize) -> usize {
    if space == TYPES {
        return D_GENERICS.at(d);
    }
    if space == VALUES {
        return D_BODY.at(d);
    }
    D_TREE.at(d)
}

fn keep_target(d: usize, space: usize, target: usize) {
    NEWS.next();
    if space == TYPES {
        D_GENERICS.put(d, target);
    } else if space == VALUES {
        D_BODY.put(d, target);
    } else {
        D_TREE.put(d, target);
    }
}


pub fn import_target(d: usize, space: usize) -> usize {
    if has(d, OUTER_CRATE) {
        if space == TYPES {
            return D_OTHER.at(d);
        }
        return 0;
    }
    if has(d, HAS_SELF) && space != TYPES {
        return 0;
    }
    let known = known_target(d, space);
    if known == NOWHERE {
        return 0;
    }
    if known != 0 {
        return known;
    }
    let flag = RESOLVING << space;
    if has(d, flag) {
        return 0;
    }
    set_flag(d, flag);
    let crate_ = CRATE.get();
    let edition = EDITION.get();
    CRATE.set(D_CRATE.at(d));
    EDITION.set(C_EDITION.at(CRATE.get()));
    let rest = REST.get();
    let mut target = resolve_from(D_NODE.at(d), D_PARENT.at(d), space, true);
    if REST.get() != 0 {
        target = 0;
    }
    if target == 0 && space == MACRO_NAMES && N_NEXT.at(N_A.at(D_NODE.at(d))) == 0 {
        // macro_rules above it in the file, which belongs to the crate if it is exported
        target = macro_above(D_MACROS.at(d), segment_name(N_A.at(D_NODE.at(d))));
    }
    REST.set(rest);
    CRATE.set(crate_);
    EDITION.set(edition);
    D_FLAGS.put(d, D_FLAGS.at(d) - flag);
    if target != 0 {
        keep_target(d, space, target);
    } else if ALL_READ.get() != 0 && CIRCLE.get() == 0 {
        keep_target(d, space, NOWHERE);
    }
    target
}

static CIRCLE: Number = Number::new(); // 1: a glob was left out, since it is at work already

// The name in a module or enum, seen from another module
pub fn lookup(owner: usize, name: usize, space: usize, from: usize) -> usize {
    let mut d = first_named(owner, name);
    let mut hidden = false; // a private name stands before the globs too
    while d != 0 {
        let mut target = 0;
        if definition(d) == IMPORT {
            target = import_target(d, space);
        } else if is_in(d, space) {
            target = d;
        }
        if target != 0 {
            if is_visible(d, from) || definition(d) == MACRO {
                return target;
            }
            hidden = true;
        }
        d = next_named(d);
    }
    if hidden || definition(owner) != MODULE {
        return 0;
    }
    lookup_globs(owner, name, space, from)
}

pub fn glob_target(d: usize) -> usize {
    if D_GENERICS.at(d) != 0 {
        return D_GENERICS.at(d);
    }
    let flag = RESOLVING << 5;
    if has(d, flag) {
        CIRCLE.set(1);
        return 0;
    }
    set_flag(d, flag);
    let crate_ = CRATE.get();
    let edition = EDITION.get();
    CRATE.set(D_CRATE.at(d));
    EDITION.set(C_EDITION.at(CRATE.get()));
    let mut target = 0;
    let path = D_NODE.at(d);
    if N_A.at(path) == 0 {
        target = crate_module();
    } else {
        let rest = REST.get();
        target = resolve_from(path, D_PARENT.at(d), TYPES, true);
        REST.set(rest);
    }
    CRATE.set(crate_);
    EDITION.set(edition);
    D_FLAGS.put(d, D_FLAGS.at(d) - flag);
    D_GENERICS.put(d, target);
    if target != 0 {
        NEWS.next();
    }
    target
}

// Names that a glob did not bring, as long as nothing new is known since. Without this, globs that lead to each other cost exponential time
const MISSES: usize = 1048576;
static MISS_GLOB: Table<MISSES> = Table::new();
static MISS_NAME: Table<MISSES> = Table::new(); // name * 4 + name space
static MISS_SINCE: Table<MISSES> = Table::new();
static NEWS: Number = Number::new(); // changes with every name that becomes known
static GLOB_NAME: Table<MAX_DEFINITIONS> = Table::new(); // what is looked for behind a glob at work
static LEFT_OUT: Number = Number::new(); // how often a glob was left out because another name was looked for behind it

fn lookup_globs(owner: usize, name: usize, space: usize, from: usize) -> usize {
    let wanted = name * 4 + space;
    let mut g = D_INDEX.at(owner);
    while g != 0 {
        if is_visible(g, from) {
            let d = lookup_glob(g, owner, wanted);
            if d != 0 {
                return d;
            }
        }
        g = D_INDEX.at(g);
    }
    0
}

fn lookup_glob(g: usize, owner: usize, wanted: usize) -> usize {
    let flag = RESOLVING << 4;
    if has(g, flag) {
        CIRCLE.set(1);
        if GLOB_NAME.at(g) != wanted {
            LEFT_OUT.next();
        }
        return 0;
    }
    let news = NEWS.get() + DEFINITIONS.get();
    let place = (g * 7919 + wanted * 31) % MISSES;
    if MISS_GLOB.at(place) == g && MISS_NAME.at(place) == wanted && MISS_SINCE.at(place) == news {
        CIRCLE.set(1);
        return 0;
    }
    let left_out = LEFT_OUT.get();
    let target = glob_target(g);
    let mut d = 0;
    if target != 0 && target != owner {
        set_flag(g, flag);
        GLOB_NAME.put(g, wanted);
        d = lookup(target, wanted / 4, wanted % 4, D_PARENT.at(g));
        D_FLAGS.put(g, D_FLAGS.at(g) - flag);
    }
    if d != 0 {
        NEWS.next();
    } else if LEFT_OUT.get() == left_out && NEWS.get() + DEFINITIONS.get() == news {
        MISS_GLOB.put(place, g);
        MISS_NAME.put(place, wanted);
        MISS_SINCE.put(place, news);
    }
    d
}

// ------ Names that are known everywhere

static PRELUDE: Table<MAX_CRATES> = Table::new();

fn named_module(module: usize, name: &[u8]) -> usize {
    lookup(module, intern(name), TYPES, module)
}

pub fn prelude_of(crate_: usize) -> usize {
    if PRELUDE.at(crate_) != 0 {
        return PRELUDE.at(crate_);
    }
    let mut from = STD.get();
    if C_NO_CORE.at(crate_) != 0 && crate_ != STD.get() || from == 0 {
        from = CORE.get();
    }
    if from == 0 || C_NO_CORE.at(crate_) == 2 && crate_ != CORE.get() || C_ROOT.at(from) == 0 {
        return 0;
    }
    let all = named_module(C_ROOT.at(from), b"prelude");
    if all == 0 {
        return 0;
    }
    let mut one = 0;
    if C_EDITION.at(crate_) == 2021 {
        one = named_module(all, b"rust_2021");
    } else if C_EDITION.at(crate_) == 2024 {
        one = named_module(all, b"rust_2024");
    }
    if one == 0 {
        one = named_module(all, b"v1");
    }
    PRELUDE.put(crate_, one);
    one
}

const PRIMITIVES: &[u8] = b"bool char str u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize f16 f32 f64 f128 ";
static FIRST_PRIMITIVE: Number = Number::new();

pub fn start_primitives() {
    FIRST_PRIMITIVE.set(DEFINITIONS.get());
    for i in 0..PRIMITIVES.len() {
        if PRIMITIVES[i] == b' ' {
            let name = name_done();
            new_definition(PRIMITIVE, name, 0);
        } else {
            name_byte(PRIMITIVES[i]);
        }
    }
}

pub fn primitive(name: usize) -> usize {
    for d in FIRST_PRIMITIVE.get()..FIRST_PRIMITIVE.get() + 19 {
        if D_NAME.at(d) == name {
            return d;
        }
    }
    0
}

pub fn primitive_number(d: usize) -> usize {
    d - FIRST_PRIMITIVE.get()
}

// The root of the crate known by this name, by the plan or by extern crate
fn outer_crate(name: usize) -> usize {
    let other = extern_crate(CRATE.get(), name);
    if other != 0 {
        return C_ROOT.at(other);
    }
    let mut d = first_named(crate_module(), name);
    while d != 0 {
        if definition(d) == IMPORT && has(d, OUTER_CRATE) {
            return D_OTHER.at(d);
        }
        d = next_named(d);
    }
    0
}

// A name at the start of a path: in the blocks and the module around, then crates, prelude, primitive types
pub fn resolve_name(name: usize, module: usize, space: usize) -> usize {
    let mut m = module;
    loop {
        let d = lookup(m, name, space, module);
        if d != 0 {
            return d;
        }
        if !has(m, ANONYMOUS) {
            break;
        }
        m = D_PARENT.at(m);
    }
    if space == TYPES {
        let other = outer_crate(name);
        if other != 0 {
            return other;
        }
    }
    let prelude = prelude_of(CRATE.get());
    if prelude != 0 {
        let d = lookup(prelude, name, space, prelude);
        if d != 0 {
            return d;
        }
    }
    if space == TYPES {
        return primitive(name);
    }
    0
}

// ------ Paths

pub fn segment_name(s: usize) -> usize {
    K_VALUE.at(N_A.at(s))
}

fn resolve_from(path: usize, from: usize, space: usize, is_import: bool) -> usize {
    let mut module = from;
    let mut s = N_A.at(path);
    let name = segment_name(s);
    let mut own = space;
    if N_NEXT.at(s) != 0 {
        own = TYPES;
    }
    let mut d = 0;
    REST.set(0);
    if K_KIND.at(N_A.at(s)) as usize == DOLLAR_CRATE {
        d = C_ROOT.at(name);
        let context = K_CONTEXT.at(N_A.at(s));
        if context != 0 && D_BODY.at(macro_of_context(context)) == 0 {
            module = COMPILER;
        }
    } else if name == W_CRATE {
        d = crate_module();
    } else if name == W_SELF {
        d = real_module(module);
    } else if name == W_SUPER {
        d = real_module(D_PARENT.at(real_module(module)));
    } else if N_D.at(path) != 0 && EDITION.get() != 2015 {
        d = outer_crate(name);
    } else if EDITION.get() == 2015 && (is_import || N_D.at(path) != 0) {
        d = lookup(crate_module(), name, own, module);
        if d == 0 && own == TYPES {
            let other = extern_crate(CRATE.get(), name);
            if other != 0 {
                d = C_ROOT.at(other);
            }
        }
    } else {
        d = resolve_name(name, module, own);
    }
    s = N_NEXT.at(s);
    while d != 0 && s != 0 {
        let next_name = segment_name(s);
        let k = definition(d);
        if k == MODULE && next_name == W_SUPER {
            d = real_module(D_PARENT.at(d));
        } else if k == MODULE || k == ENUM {
            own = space;
            if N_NEXT.at(s) != 0 {
                own = TYPES;
            }
            let found = lookup(d, next_name, own, module);
            if found == 0 {
                if k == MODULE {
                    let p = primitive(D_NAME.at(d));
                    if p == 0 || is_import {
                        return 0;
                    }
                    d = p;
                }
                REST.set(s);
                return d;
            }
            d = found;
        } else {
            REST.set(s);
            return d;
        }
        s = N_NEXT.at(s);
    }
    d
}

// The module where a path is looked up: for one that a macro wrote, defined by the word macro, the module of this macro
fn module_for(path: usize, module: usize) -> usize {
    let context = K_CONTEXT.at(N_A.at(N_A.at(path)));
    if context != 0 {
        let d = macro_of_context(context);
        if D_BODY.at(d) != 0 && !has(d, RULES) {
            return D_MODULE.at(d);
        }
    }
    module
}

pub fn resolve(path: usize, module: usize, space: usize) -> usize {
    let own = module_for(path, module);
    if own != module {
        let crate_ = CRATE.get();
        let edition = EDITION.get();
        CRATE.set(D_CRATE.at(own));
        EDITION.set(C_EDITION.at(CRATE.get()));
        let d = resolve_from(path, own, space, false);
        CRATE.set(crate_);
        EDITION.set(edition);
        if d != 0 {
            return d;
        }
    }
    resolve_from(path, module, space, false)
}

pub fn resolve_macro(path: usize, here: usize) -> usize {
    let module = module_for(path, here);
    let mut s = N_A.at(path);
    if N_NEXT.at(s) == 0 && N_D.at(path) == 0 {
        // the prelude comes after the crates with macro_use
        let mut m = module;
        loop {
            let d = lookup(m, segment_name(s), MACRO_NAMES, module);
            if d != 0 {
                return d;
            }
            if !has(m, ANONYMOUS) {
                break;
            }
            m = D_PARENT.at(m);
        }
        let prelude = prelude_of(CRATE.get());
        if prelude != 0 {
            return lookup(prelude, segment_name(s), MACRO_NAMES, prelude);
        }
        return 0;
    }
    let d = resolve_from(path, module, MACRO_NAMES, false);
    while N_NEXT.at(s) != 0 {
        s = N_NEXT.at(s);
    }
    if d == 0 || REST.get() != 0 || !is_in(d, MACRO_NAMES) {
        return 0;
    }
    d
}

// ------ Traits whose methods can be used in a module

static TRAITS_OF: Table<MAX_DEFINITIONS> = Table::new(); // list of nodes, 1 for an empty one
const TRAIT_ENTRY: usize = 114;

fn add_trait(list: usize, d: usize) -> usize {
    let mut one = list;
    while one != 0 {
        if N_A.at(one) == d {
            return list;
        }
        one = N_NEXT.at(one);
    }
    let n = new_node(TRAIT_ENTRY, d, 0, 0, 0);
    N_NEXT.put(n, list);
    n
}

fn collect_traits(module: usize, list: usize, from: usize) -> usize {
    let mut result = list;
    let mut d = D_FIRST.at(module);
    while d != 0 {
        if is_visible(d, from) {
            let k = definition(d);
            if k == TRAIT || k == TRAIT_ALIAS {
                result = add_trait(result, d);
            } else if k == IMPORT && !has(d, GLOB) && !has(d, OUTER_CRATE) {
                let target = import_target(d, TYPES);
                if target != 0 && (definition(target) == TRAIT || definition(target) == TRAIT_ALIAS) {
                    result = add_trait(result, target);
                }
            } else if k == IMPORT && has(d, GLOB) {
                let flag = RESOLVING << 6;
                let target = glob_target(d);
                if target != 0 && definition(target) == MODULE && !has(target, flag) {
                    set_flag(target, flag);
                    result = collect_traits(target, result, module);
                    D_FLAGS.put(target, D_FLAGS.at(target) - flag);
                }
            }
        }
        d = D_NEXT.at(d);
    }
    result
}

// List of the traits of a module itself, without the ones around it
pub fn traits_of(module: usize) -> usize {
    if TRAITS_OF.at(module) == 0 {
        let list = collect_traits(module, 0, module);
        if list == 0 {
            TRAITS_OF.put(module, 1);
        } else {
            TRAITS_OF.put(module, list);
        }
    }
    if TRAITS_OF.at(module) == 1 {
        return 0;
    }
    TRAITS_OF.at(module)
}

pub fn primitive_at(n: usize) -> usize {
    FIRST_PRIMITIVE.get() + n
}
