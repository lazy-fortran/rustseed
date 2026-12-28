// The tree of a program: nodes and definitions
use crate::*;

const MAX_NODES: usize = 150000000;
pub const MAX_DEFINITIONS: usize = 20000000;
pub const NOWHERE: usize = MAX_DEFINITIONS - 1; // kept if an import has nothing in a name space

// A node: kind, up to four parts, the next one of its list, its token. The parts stand behind each kind
pub const E_LITERAL: usize = 1; // token
pub const E_PATH: usize = 2; // path
pub const E_UNARY: usize = 3; // operand, operator
pub const E_BINARY: usize = 4; // left, right, operator
pub const E_ASSIGN: usize = 5; // left, right, operator or 0
pub const E_CAST: usize = 6; // operand, type
pub const E_REFER: usize = 7; // operand, mutable, raw
pub const E_CALL: usize = 8; // function, arguments
pub const E_METHOD: usize = 9; // object, segment, arguments
pub const E_FIELD: usize = 10; // object, name
pub const E_INDEX: usize = 11; // object, index
pub const E_RANGE: usize = 12; // from or 0, to or 0, includes the end
pub const E_TUPLE: usize = 13; // parts
pub const E_ARRAY: usize = 14; // parts
pub const E_REPEAT: usize = 15; // part, count
pub const E_STRUCT: usize = 16; // path, fields, base
pub const E_BLOCK: usize = 17; // statements, label, unsafe or const, module of its own items
pub const E_IF: usize = 18; // condition, then, else
pub const E_LET: usize = 19; // pattern, value
pub const E_WHILE: usize = 20; // condition, block, label
pub const E_LOOP: usize = 21; // block, label
pub const E_FOR: usize = 22; // pattern, values, block, label
pub const E_MATCH: usize = 23; // value, arms
pub const E_CLOSURE: usize = 24; // parameters, result, body, move
pub const E_RETURN: usize = 25; // value
pub const E_BREAK: usize = 26; // label, value
pub const E_CONTINUE: usize = 27; // label
pub const E_TRY: usize = 28; // operand, 1 for do yeet operand
pub const E_YIELD: usize = 29; // value
pub const E_INITIAL: usize = 30; // name, value: a field in E_STRUCT
pub const E_ARM: usize = 31; // pattern, condition, value
pub const E_BOX: usize = 32; // value
pub const E_BUILTIN: usize = 33; // name token, type or value, fields or type

pub const S_LET: usize = 40; // pattern, type, value, block behind else or SUPER_LET
pub const SUPER_LET: usize = 1; // super let: lives as long as the block's value
pub const S_VALUE: usize = 41; // expression without semicolon
pub const S_DONE: usize = 42; // expression with semicolon
pub const S_MACRO: usize = 43; // definition of a macro

pub const P_ANY: usize = 50;
pub const P_BIND: usize = 51; // name token, 1 ref + 2 mut, pattern behind @
pub const P_PATH: usize = 52; // path
pub const P_LITERAL: usize = 53; // expression
pub const P_RANGE: usize = 54; // from, to, includes the end
pub const P_REFER: usize = 55; // pattern, mutable
pub const P_TUPLE: usize = 56; // patterns
pub const P_CALL: usize = 57; // path, patterns
pub const P_STRUCT: usize = 58; // path, fields
pub const P_SLICE: usize = 59; // patterns
pub const P_REST: usize = 60;
pub const P_OR: usize = 61; // patterns
pub const P_BOX: usize = 62; // pattern
pub const P_FIELD: usize = 63; // name, pattern

pub const P_NOT: usize = 64; // pattern: !null of a type
pub const P_DEREF: usize = 65; // pattern of what a smart pointer refers to

pub const T_PATH: usize = 70; // path
pub const T_REFER: usize = 71; // type, mutable
pub const T_POINTER: usize = 72; // type, mutable
pub const T_SLICE: usize = 73; // type
pub const T_ARRAY: usize = 74; // type, count
pub const T_TUPLE: usize = 75; // types
pub const T_FUNCTION: usize = 76; // signature
pub const T_NEVER: usize = 77;
pub const T_OPEN: usize = 78; // _
pub const T_OBJECT: usize = 79; // bounds
pub const T_IMPL: usize = 80; // bounds, its parameter or definition
pub const T_BINDING: usize = 81; // name token, type, bounds, arguments: Item<A> = T among the arguments of a trait

pub const T_LIMITED: usize = 82; // type, pattern of its values

pub const A_PATH: usize = 90; // segments, type behind <, segments of the trait behind as, 1 for :: at the start
pub const A_SEGMENT: usize = 91; // name token, arguments, 1 with brackets or 2 for Fn(A) -> B, result
pub const A_GENERICS: usize = 92; // parameters, conditions
pub const A_PARAMETER: usize = 93; // name token, bounds, default, type of a constant
pub const A_CONDITION: usize = 94; // type, bounds
pub const A_BOUND: usize = 95; // path, 1 for ?
pub const A_SIGNATURE: usize = 96; // parameters, result, 1 for ..., ABI
pub const A_ARGUMENT: usize = 97; // pattern, type
pub const A_ATTRIBUTE: usize = 98; // first token, behind the last one

pub static NODES: Number = Number::new();
pub static N_KIND: Bytes<MAX_NODES> = Bytes::new();
pub static N_A: Table<MAX_NODES> = Table::new();
pub static N_B: Table<MAX_NODES> = Table::new();
pub static N_C: Table<MAX_NODES> = Table::new();
pub static N_D: Table<MAX_NODES> = Table::new();
pub static N_NEXT: Table<MAX_NODES> = Table::new();
pub static N_TOKEN: Table<MAX_NODES> = Table::new();
pub static N_TYPE: Table<MAX_NODES> = Table::new(); // found by check
pub static N_INFO: Table<MAX_NODES> = Table::new();
pub static N_CHANGE: Table<MAX_NODES> = Table::new(); // conversions of the value

// Kinds of definitions
pub const MODULE: usize = 1;
pub const FUNCTION: usize = 2;
pub const STRUCT: usize = 3;
pub const ENUM: usize = 4;
pub const UNION: usize = 5;
pub const TRAIT: usize = 6;
pub const IMPL: usize = 7;
pub const ALIAS: usize = 8; // type
pub const CONSTANT: usize = 9;
pub const STATIC: usize = 10;
pub const IMPORT: usize = 11;
pub const VARIANT: usize = 12;
pub const FIELD: usize = 13;
pub const MACRO: usize = 14;
pub const PARAMETER: usize = 15; // of generics
pub const FOREIGN_TYPE: usize = 17;
pub const PRIMITIVE: usize = 18;
pub const CLOSURE: usize = 19;
pub const OPAQUE: usize = 20; // impl Trait as result
pub const TRAIT_ALIAS: usize = 21;
pub const PROCEDURAL: usize = 22; // a macro that is a program

pub static DEFINITIONS: Number = Number::new();
pub static D_KIND: Bytes<MAX_DEFINITIONS> = Bytes::new();
pub static D_NAME: Table<MAX_DEFINITIONS> = Table::new();
pub static D_CONTEXT: Table<MAX_DEFINITIONS> = Table::new();
pub static D_PARENT: Table<MAX_DEFINITIONS> = Table::new(); // module, trait, impl, enum, struct
pub static D_MODULE: Table<MAX_DEFINITIONS> = Table::new(); // in which its names are looked up
pub static D_FIRST: Table<MAX_DEFINITIONS> = Table::new();
pub static D_LAST: Table<MAX_DEFINITIONS> = Table::new();
pub static D_NEXT: Table<MAX_DEFINITIONS> = Table::new();
pub static D_CRATE: Table<MAX_DEFINITIONS> = Table::new();
pub static D_ATTRIBUTES: Table<MAX_DEFINITIONS> = Table::new();
pub static D_GENERICS: Table<MAX_DEFINITIONS> = Table::new(); // node
pub static D_NODE: Table<MAX_DEFINITIONS> = Table::new(); // signature, type, path of an import, trait of an impl
pub static D_OTHER: Table<MAX_DEFINITIONS> = Table::new(); // type of an impl, bounds of a trait or type, form of a struct
pub static D_BODY: Table<MAX_DEFINITIONS> = Table::new(); // first token of the body or value
pub static D_FLAGS: Table<MAX_DEFINITIONS> = Table::new();
pub static D_VISIBLE: Table<MAX_DEFINITIONS> = Table::new(); // the module that sees it, 0: all
pub static D_INDEX: Table<MAX_DEFINITIONS> = Table::new(); // of a field, variant or parameter
pub static D_MACROS: Table<MAX_DEFINITIONS> = Table::new(); // the macros known at this place
pub static D_TOKEN: Table<MAX_DEFINITIONS> = Table::new();
pub static D_TREE: Table<MAX_DEFINITIONS> = Table::new(); // the body as node

// Flags
pub const UNSAFE: usize = 1;
pub const CONST: usize = 2;
pub const HAS_SELF: usize = 4;
pub const DEFAULT: usize = 8;
pub const AUTO: usize = 16;
pub const NEGATIVE: usize = 32;
pub const FOREIGN: usize = 64;
pub const MUTABLE: usize = 128;
pub const GLOB: usize = 256;
pub const RULES: usize = 512; // macro_rules
pub const IS_CONST: usize = 1024; // a parameter that is a constant
pub const ANONYMOUS: usize = 2048; // module of a block
pub const EXPORTED: usize = 4096;
pub const OUTER_CRATE: usize = 8192; // extern crate

// Forms of structs and variants
pub const UNIT_FORM: usize = 0;
pub const TUPLE_FORM: usize = 1;
pub const NAMED_FORM: usize = 2;

pub fn new_node(kind: usize, a: usize, b: usize, c: usize, token: usize) -> usize {
    let n = NODES.next();
    limit(n, MAX_NODES);
    N_KIND.put(n, kind as u8);
    N_A.put(n, a);
    N_B.put(n, b);
    N_C.put(n, c);
    N_D.put(n, 0);
    N_NEXT.put(n, 0);
    N_TOKEN.put(n, token);
    N_TYPE.put(n, 0);
    N_INFO.put(n, 0);
    N_CHANGE.put(n, 0);
    n
}

pub fn node(n: usize) -> usize {
    N_KIND.at(n) as usize
}

// Joins two lists
pub fn join(first: usize, second: usize) -> usize {
    if first == 0 {
        return second;
    }
    let mut last = first;
    while N_NEXT.at(last) != 0 {
        last = N_NEXT.at(last);
    }
    N_NEXT.put(last, second);
    first
}

pub fn count(list: usize) -> usize {
    let mut n = 0;
    let mut one = list;
    while one != 0 {
        n += 1;
        one = N_NEXT.at(one);
    }
    n
}

pub fn new_definition(kind: usize, name: usize, parent: usize) -> usize {
    let d = DEFINITIONS.next();
    limit(d, MAX_DEFINITIONS);
    D_KIND.put(d, kind as u8);
    D_NAME.put(d, name);
    D_PARENT.put(d, parent);
    D_CRATE.put(d, D_CRATE.at(parent));
    D_MODULE.put(d, parent);
    if parent != 0 {
        if D_LAST.at(parent) == 0 {
            D_FIRST.put(parent, d);
        } else {
            D_NEXT.put(D_LAST.at(parent), d);
        }
        D_LAST.put(parent, d);
    }
    d
}

pub fn definition(d: usize) -> usize {
    D_KIND.at(d) as usize
}

pub fn has(d: usize, flag: usize) -> bool {
    D_FLAGS.at(d) & flag != 0
}

pub fn set_flag(d: usize, flag: usize) {
    D_FLAGS.put(d, D_FLAGS.at(d) | flag);
}

// The token behind the name of an attribute, 0 if there is none
pub fn attribute_in(list: usize, name: &[u8]) -> usize {
    let mut a = list;
    while a != 0 {
        let t = N_A.at(a);
        if K_KIND.at(t) as usize == NAME && is_name(K_VALUE.at(t), name) {
            return t + 1;
        }
        a = N_NEXT.at(a);
    }
    0
}

pub fn attribute(d: usize, name: &[u8]) -> usize {
    attribute_in(D_ATTRIBUTES.at(d), name)
}

// The text in name = "text", 0 if there is none
pub fn attribute_text(d: usize, name: &[u8]) -> usize {
    let t = attribute(d, name);
    if t != 0 && K_KIND.at(t) as usize == ASSIGN && K_KIND.at(t + 1) as usize == TEXT {
        return K_VALUE.at(t + 1);
    }
    0
}

// Whether name(...) of an attribute holds the word
pub fn attribute_word(d: usize, name: &[u8], word: &[u8]) -> usize {
    let mut a = D_ATTRIBUTES.at(d);
    while a != 0 {
        let t = N_A.at(a);
        if K_KIND.at(t) as usize == NAME && is_name(K_VALUE.at(t), name) && K_KIND.at(t + 1) as usize == OPEN {
            for i in t + 2..K_VALUE.at(t + 1) {
                if K_KIND.at(i) as usize == NAME && is_name(K_VALUE.at(i), word) {
                    return i + 1;
                }
            }
        }
        a = N_NEXT.at(a);
    }
    0
}

pub fn say_definition(d: usize) {
    let parent = D_PARENT.at(d);
    if parent != 0 {
        say_definition(parent);
        say(b"::");
    }
    if D_NAME.at(d) == 0 {
        say(b"#");
        say_number(d);
    } else {
        say_name(D_NAME.at(d));
    }
}

static WORK: Number = Number::new();

// The definition at work, for messages
pub fn work_on(d: usize) -> usize {
    let before = WORK.get();
    WORK.set(d);
    before
}

pub fn say_work() {
    if WORK.get() != 0 {
        say(b"in ");
        say_definition(WORK.get());
        say(b"\n");
    }
}
