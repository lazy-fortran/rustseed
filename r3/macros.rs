// macro_rules and macro: which one is meant, what its parameters are, what it writes
use crate::*;

const MAX_CONTEXTS: usize = 50000000;
const MAX_MACROS: usize = 1000000;
const MAX_FRAMES: usize = 1000;

// The macros known by name at a place: a list, the last one first
pub static MACROS: Number = Number::new();
static MACRO_ENTRIES: Number = Number::new();
static R_MACRO: Table<MAX_MACROS> = Table::new();
static RULE_NEXT: Table<MAX_MACROS> = Table::new();

// Every use of a macro has a context of its own, so that the names of its variables differ from all others
static CONTEXTS: Number = Number::new();
static X_PARENT: Table<MAX_CONTEXTS> = Table::new(); // of the place where the macro was written
static X_PLACE: Table<MAX_CONTEXTS> = Table::new(); // of the outermost use
static X_MACRO: Table<MAX_CONTEXTS> = Table::new();

pub static CORE: Number = Number::new(); // the crates core and std
pub static STD: Number = Number::new();

pub fn add_macro(d: usize) {
    let r = MACRO_ENTRIES.next() + 1;
    limit(r, MAX_MACROS);
    R_MACRO.put(r, d);
    RULE_NEXT.put(r, MACROS.get());
    MACROS.set(r);
}

pub fn last_macro() -> usize {
    R_MACRO.at(MACROS.get())
}

pub fn macro_of_context(context: usize) -> usize {
    X_MACRO.at(context)
}

pub fn parent_context(context: usize) -> usize {
    X_PARENT.at(context)
}

pub fn say_context(context: usize) {
    if context != 0 {
        say(b"in macro ");
        say_name(D_NAME.at(X_MACRO.at(context)));
        say(b" used at ");
        say_place(X_PLACE.at(context));
        say(b"\n");
    }
}

// Where the program, not a macro, is at this token
pub fn place_of(t: usize) -> usize {
    let context = K_CONTEXT.at(t);
    if context != 0 && K_KIND.at(t) as usize != OPEN_GROUP {
        return X_PLACE.at(context);
    }
    K_PLACE.at(t)
}

pub fn new_context(parent: usize, place: usize, of: usize) -> usize {
    let context = CONTEXTS.next() + 1;
    limit(context, MAX_CONTEXTS);
    X_PARENT.put(context, parent);
    X_PLACE.put(context, place);
    X_MACRO.put(context, of);
    context
}

// extern crate with macro_use
pub fn use_macros_of(other: usize) {
    new_setting(CRATE.get(), b'm' as usize, C_ROOT.at(other), other);
}

fn exported_macro(crate_: usize, name: usize) -> usize {
    // also what the crate only imports
    lookup(C_ROOT.at(crate_), name, MACRO_NAMES, C_ROOT.at(crate_))
}

fn macro_of_used_crates(crate_: usize, name: usize) -> usize {
    let mut x = C_SETTINGS.at(crate_);
    while x != 0 {
        if SETTING_KIND.at(x) == b'm' as usize {
            let d = exported_macro(setting_value(x), name);
            if d != 0 {
                return d;
            }
        }
        x = X_NEXT.at(x);
    }
    0
}

pub fn macro_above(list: usize, name: usize) -> usize {
    let mut r = list;
    while r != 0 {
        if D_NAME.at(R_MACRO.at(r)) == name {
            return R_MACRO.at(r);
        }
        r = RULE_NEXT.at(r);
    }
    0
}

pub fn find_macro(path: usize) -> usize {
    let first = N_A.at(path);
    let mut name = K_VALUE.at(N_A.at(first));
    if name == W_TRY {
        name = intern(b"r#try");
    }
    if N_NEXT.at(first) == 0 && N_D.at(path) == 0 {
        let d = macro_above(MACROS.get(), name);
        if d != 0 {
            return d;
        }
    }
    let d = resolve_macro(path, HERE.get());
    if d != 0 || N_NEXT.at(first) != 0 {
        return d;
    }
    let used = macro_of_used_crates(CRATE.get(), name);
    if used != 0 {
        return used;
    }
    if C_NO_CORE.at(CRATE.get()) == 0 && STD.get() != 0 {
        let d = exported_macro(STD.get(), name);
        if d != 0 {
            return d;
        }
    }
    if C_NO_CORE.at(CRATE.get()) != 2 || CRATE.get() == CORE.get() {
        return exported_macro(CORE.get(), name);
    }
    0
}

// ------ What the parameters hold. A frame is a list of
//   LEAF: name, first token, behind the last one, kind of fragment
//   TIMES: opening bracket of the $( ) in the pattern, list of FRAMEs, one for each time
const LEAF: usize = 110;
const TIMES: usize = 111;
const FRAME: usize = 112;

const F_NAME_: usize = 1;
const F_LIFETIME: usize = 2;
const F_LITERAL: usize = 3;
const F_TREE: usize = 4;
const FRAGMENT_EXPRESSION: usize = 5;
const F_TYPE: usize = 6;
const F_PATTERN: usize = 7;
const F_PATH: usize = 8;
const F_BLOCK: usize = 10;
const F_ITEM: usize = 11;
const F_META: usize = 12;
const F_VISIBILITY: usize = 13;

fn fragment(name: usize) -> usize {
    let words: [&[u8]; 14] = [b"ident", b"lifetime", b"literal", b"tt", b"expr", b"ty", b"pat", b"path", b"stmt", b"block", b"item", b"meta", b"vis", b"pat_param"];
    for i in 0..13 {
        if is_name(name, words[i]) {
            return i + 1;
        }
    }
    if is_name(name, words[13]) {
        return F_PATTERN;
    }
    if is_name(name, b"expr_2021") {
        return FRAGMENT_EXPRESSION;
    }
    0
}

fn is_item() -> bool {
    skip_attributes();
    if is_item_start() {
        return true;
    }
    let mut n = 0;
    while ahead(n) == NAME && ahead(n + 1) == COLONS {
        n += 2;
    }
    ahead(n) == NAME && ahead(n + 1) == NOT
}

const NO: usize = 0; // no token has this number: the first one is an END

fn starts_type_word() -> bool {
    is_word(W_UNDERSCORE) || is_word(W_FOR) || is_word(W_IMPL) || is_word(W_FN) || is_word(W_UNSAFE) || is_word(W_EXTERN) || is_word(W_DYN)
}

// Behind the fragment at the present token, NO if it is not there
fn skip_fragment(of: usize) -> usize {
    let t = P.get();
    let k = kind();
    if of == F_VISIBILITY {
        if is_word(W_PUB) || is_word(W_CRATE) && ahead(1) != COLONS {
            next();
            if is(OPEN) && ahead(1) == NAME {
                let v = K_VALUE.at(P.get() + 1);
                let close = value();
                if v == W_IN || (v == W_CRATE || v == W_SUPER || v == W_SELF) && P.get() + 2 == close {
                    P.set(close + 1);
                }
            }
        }
        return P.get();
    }
    if k == END {
        return NO;
    }
    if of == F_TREE {
        if closes(k) {
            return NO;
        }
        return behind(t);
    }
    if of == F_NAME_ {
        if k == NAME && value() != W_UNDERSCORE {
            return t + 1;
        }
        return NO;
    }
    if of == F_LIFETIME {
        if k == LIFETIME {
            return t + 1;
        }
        return NO;
    }
    if of == F_LITERAL {
        if k >= INTEGER && k <= BYTE || is_word(W_TRUE) || is_word(W_FALSE) {
            return t + 1;
        }
        if k == SUB && (ahead(1) == INTEGER || ahead(1) == REAL) {
            return t + 2;
        }
        if k == OPEN_GROUP && ahead(1) >= INTEGER && ahead(1) <= BYTE && ahead(2) == CLOSE_GROUP {
            return behind(t);
        }
        return NO;
    }
    if of == F_BLOCK {
        if k == OPEN_BRACE {
            return behind(t);
        }
        return NO;
    }
    if of == F_META {
        if !is_path_start() {
            return NO;
        }
        read_path(true);
        if opens(kind()) {
            return behind(P.get());
        }
        if take(ASSIGN) {
            expression();
        }
        return P.get();
    }
    if of == F_ITEM {
        if !is_item() {
            return NO;
        }
        if is_item_start() {
            skip_item();
        } else {
            read_path(true);
            next();
            if kind() == NAME {
                next();
            }
            let braces = is(OPEN_BRACE);
            P.set(behind(P.get()));
            if !braces {
                take(SEMICOLON);
            }
        }
        return P.get();
    }
    if of == FRAGMENT_EXPRESSION {
        if !starts_expression() || is_word(W_UNDERSCORE) && C_EDITION.at(D_CRATE.at(WRITER.get())) < 2024 || is_word(W_LET) {
            return NO;
        }
        expression();
    } else if of == F_TYPE {
        if !is_path_start() && !starts(AND) && !starts_type_word() && k != MUL && k != NOT && k != OPEN && k != OPEN_SQUARE && k != QUESTION && k != LIFETIME {
            return NO;
        }
        read_type_without_plus();
    } else if of == F_PATTERN {
        if closes(k) || k == COMMA || k == SEMICOLON || k == FAT_ARROW || k == ASSIGN {
            return NO;
        }
        if C_EDITION.at(D_CRATE.at(WRITER.get())) < 2021 {
            read_pattern_part();
        } else {
            read_pattern();
        }
    } else if of == F_PATH {
        if !is_path_start() {
            return NO;
        }
        read_path(false);
    } else {
        if is_word(W_LET) {
            next();
            read_pattern();
            if take(COLON) {
                read_type();
            }
            if take(ASSIGN) {
                expression();
            }
            if take_word(W_ELSE) {
                read_block();
            }
        } else if is_item_start() {
            skip_item();
        } else if starts_expression() {
            expression();
        } else {
            return NO;
        }
    }
    P.get()
}

fn same_token(a: usize, b: usize) -> bool {
    let k = K_KIND.at(a);
    if k != K_KIND.at(b) {
        return false;
    }
    let kind = k as usize;
    if kind == INTEGER {
        return L_TEXT.at(K_VALUE.at(a)) == L_TEXT.at(K_VALUE.at(b));
    }
    if kind >= NAME && kind <= DOLLAR_CRATE {
        return K_VALUE.at(a) == K_VALUE.at(b);
    }
    true
}

static FRAGMENT_LIST: Number = Number::new(); // list of the last match
static BROKEN: Number = Number::new(); // a token like >> of which a fragment took only the first part

// The same tokens with the broken one in two parts. Returns the opening bracket
fn split_token(open: usize) -> usize {
    let start = TOKENS.get();
    for t in open..K_VALUE.at(open) + 1 {
        let mut k = K_KIND.at(t) as usize;
        if t == BROKEN.get() {
            new_token(GREATER, 0, K_CONTEXT.at(t), K_PLACE.at(t));
            if k == SHR {
                k = GREATER;
            } else if k == GREATER_EQUAL {
                k = ASSIGN;
            } else {
                k = GREATER_EQUAL;
            }
        }
        new_token(k, K_VALUE.at(t), K_CONTEXT.at(t), K_PLACE.at(t));
    }
    pair_brackets(start);
    BROKEN.set(0);
    start
}

// * + or ? at t
fn is_times(t: usize) -> bool {
    let k = K_KIND.at(t) as usize;
    k == MUL || k == ADD || k == QUESTION
}

// Compares the pattern m..m_end with the tokens t..t_end. Returns the place behind the matching ones or NO
fn match_tokens(first: usize, m_end: usize, start: usize, t_end: usize) -> usize {
    let mut list = 0;
    let mut m = first;
    let mut t = start;
    while m < m_end {
        let k = K_KIND.at(m) as usize;
        if k == DOLLAR && K_KIND.at(m + 1) as usize == NAME && K_KIND.at(m + 2) as usize == COLON {
            let of = fragment(K_VALUE.at(m + 3));
            if of == 0 {
                fail_at(m, b"unknown kind of fragment");
            }
            P.set(t);
            SPLIT.set(0);
            let nodes = NODES.get();
            let before = SKIM.get();
            let mut after = t;
            if t < t_end || of == F_VISIBILITY {
                SKIM.set(1);
                after = skip_fragment(of);
                SKIM.set(before);
            } else {
                after = NO;
            }
            NODES.set(nodes);
            if after != NO && SPLIT.get() != 0 {
                BROKEN.set(after);
                return NO;
            }
            if after == NO || after > t_end {
                return NO;
            }
            let leaf = new_node(LEAF, K_VALUE.at(m + 1), t, after, m);
            N_D.put(leaf, of);
            list = join(leaf, list);
            t = after;
            m += 4;
        } else if k == DOLLAR && K_KIND.at(m + 1) as usize == OPEN {
            let open = m + 1;
            let close = K_VALUE.at(open);
            let mut separator = 0;
            let mut times = close + 1;
            if !is_times(times) {
                separator = times;
                times += 1;
            }
            let operator = K_KIND.at(times) as usize;
            let mut frames = 0;
            let mut last = 0;
            let mut n = 0;
            loop {
                let mut at = t;
                if n > 0 && separator != 0 {
                    if t >= t_end || !same_token(separator, t) {
                        break;
                    }
                    at = t + 1;
                }
                if n > 0 && operator == QUESTION {
                    break;
                }
                let after = match_tokens(open + 1, close, at, t_end);
                if after == NO || after == t {
                    break;
                }
                let frame = new_node(FRAME, FRAGMENT_LIST.get(), 0, 0, 0);
                if last == 0 {
                    frames = frame;
                } else {
                    N_NEXT.put(last, frame);
                }
                last = frame;
                t = after;
                n += 1;
            }
            if operator == ADD && n == 0 {
                return NO;
            }
            list = join(new_node(TIMES, open, frames, 0, 0), list);
            m = times + 1;
        } else {
            if t >= t_end || !same_token(m, t) {
                return NO;
            }
            if opens(k) {
                let inside = match_tokens(m + 1, K_VALUE.at(m), t + 1, K_VALUE.at(t));
                if inside != K_VALUE.at(t) {
                    return NO;
                }
                list = join(FRAGMENT_LIST.get(), list);
                t = K_VALUE.at(t) + 1;
                m = K_VALUE.at(m) + 1;
            } else {
                t += 1;
                m += 1;
            }
        }
    }
    FRAGMENT_LIST.set(list);
    t
}

// ------ Writing

static FRAME_AT: Table<MAX_FRAMES> = Table::new(); // lists, the innermost one last
static FRAMES: Number = Number::new();
static FIRST_CONTEXT: Number = Number::new();
static USED_PLACE: Number = Number::new();
static WRITER: Number = Number::new(); // the macro
static LOCAL_INNER: Number = Number::new();

fn find_leaf(name: usize) -> usize {
    let mut i = FRAMES.get();
    while i > 0 {
        i -= 1;
        let mut one = FRAME_AT.at(i);
        while one != 0 {
            if N_KIND.at(one) as usize == LEAF && N_A.at(one) == name {
                return one;
            }
            one = N_NEXT.at(one);
        }
    }
    0
}

fn context_of(context: usize) -> usize {
    if TRANSPARENT.get() != 0 {
        return CALL_CONTEXT.get();
    }
    for i in FIRST_CONTEXT.get()..CONTEXTS.get() + 1 {
        if X_PARENT.at(i) == context {
            return i;
        }
    }
    new_context(context, USED_PLACE.get(), WRITER.get())
}

fn write_group(kind: usize, start: usize, end: usize) {
    if K_KIND.at(start) as usize == OPEN_GROUP && K_VALUE.at(start) + 1 == end {
        emit_copy(start, end);
        return;
    }
    new_token(OPEN_GROUP, 0, kind, K_PLACE.at(start));
    emit_copy(start, end);
    new_token(CLOSE_GROUP, 0, kind, K_PLACE.at(start));
}

// followed: whether < or << comes behind it, which belongs to a type only if both came together
fn write_leaf(leaf: usize, followed: bool) {
    let start = N_B.at(leaf);
    let end = N_C.at(leaf);
    let of = N_D.at(leaf);
    let k = K_KIND.at(start) as usize;
    if of == FRAGMENT_EXPRESSION && !(end == start + 1 && k >= INTEGER && k <= BYTE) {
        write_group(EXPRESSION_GROUP, start, end);
    } else if of == F_TYPE && (end > start + 1 || followed) {
        write_group(TYPE_GROUP, start, end);
    } else {
        emit_copy(start, end);
    }
}

// Whether a $( ) of the pattern has this parameter
fn declares(open: usize, name: usize) -> bool {
    for m in open..K_VALUE.at(open) {
        if K_KIND.at(m) as usize == DOLLAR && K_VALUE.at(m + 1) == name && K_KIND.at(m + 1) as usize == NAME && K_KIND.at(m + 2) as usize == COLON {
            return true;
        }
    }
    false
}

const MAX_DRIVERS: usize = 100000;
static DRIVERS: Number = Number::new();
static DRIVER: Table<MAX_DRIVERS> = Table::new(); // the next frame
static DRIVER_OF: Table<MAX_DRIVERS> = Table::new();

// The innermost $( ) that holds the parameter gives its frames
fn add_driver(first: usize, name: usize) {
    let mut i = FRAMES.get();
    while i > 0 {
        i -= 1;
        let mut one = FRAME_AT.at(i);
        while one != 0 {
            let k = N_KIND.at(one) as usize;
            if k == LEAF && N_A.at(one) == name {
                return;
            }
            if k == TIMES && declares(N_A.at(one), name) {
                for d in first..DRIVERS.get() {
                    if DRIVER_OF.at(d) == one {
                        return;
                    }
                }
                let d = DRIVERS.next();
                DRIVER.put(d, N_B.at(one));
                DRIVER_OF.put(d, one);
                return;
            }
            one = N_NEXT.at(one);
        }
    }
}

const MAX_REPEATS: usize = 1000;
static REPEATS: Number = Number::new();
static REPEAT: Table<MAX_REPEATS> = Table::new(); // which time it is, for each $( ) around

// How many of this parameter are in the list
fn count_leaves(list: usize, name: usize) -> usize {
    let mut n = 0;
    let mut one = list;
    while one != 0 {
        if N_KIND.at(one) as usize == LEAF {
            if N_A.at(one) == name {
                n += 1;
            }
        } else if declares(N_A.at(one), name) {
            let mut frame = N_B.at(one);
            while frame != 0 {
                n += count_leaves(N_A.at(frame), name);
                frame = N_NEXT.at(frame);
            }
        }
        one = N_NEXT.at(one);
    }
    n
}

fn count_parameter(name: usize) -> usize {
    let mut i = FRAMES.get();
    while i > 0 {
        i -= 1;
        let n = count_leaves(FRAME_AT.at(i), name);
        if n > 0 {
            return n;
        }
    }
    0
}

// The parts of concat(...) between open and its end as one name
fn concat_name(open: usize) -> usize {
    let mut t = open + 1;
    let mut text = W_NOTHING;
    while t < K_VALUE.at(open) {
        let mut part = t;
        let k = K_KIND.at(t) as usize;
        if k == DOLLAR {
            let leaf = find_leaf(K_VALUE.at(t + 1));
            if leaf == 0 {
                fail_at(t, b"parameter expected");
            }
            part = N_B.at(leaf);
            while K_KIND.at(part) as usize == OPEN_GROUP {
                part += 1;
            }
            t += 1;
        }
        if K_KIND.at(part) as usize != COMMA {
            let more = token_name(part);
            name_name(text);
            name_name(more);
            text = name_done();
        }
        t += 1;
    }
    text
}

// ${name(...)} with the brace at open
fn write_operation(open: usize) {
    let name = K_VALUE.at(open + 1);
    let bracket = open + 2;
    let mut n = 0;
    if is_name(name, b"ignore") {
        return;
    }
    if is_name(name, b"concat") {
        let text = concat_name(bracket);
        new_token(NAME, text, context_of(K_CONTEXT.at(open + 1)), K_PLACE.at(open));
        return;
    }
    if is_name(name, b"count") {
        let mut t = bracket + 1;
        if K_KIND.at(t) as usize == DOLLAR {
            t += 1;
        }
        n = count_parameter(K_VALUE.at(t));
    } else if is_name(name, b"index") {
        let mut outer = 1;
        if K_KIND.at(bracket + 1) as usize == INTEGER {
            outer += L_LOW.at(K_VALUE.at(bracket + 1));
        }
        n = REPEAT.at(REPEATS.get() - outer);
    } else {
        fail_at(open, b"unknown operation of macros");
    }
    name_number(n);
    let text = name_done();
    new_token(INTEGER, new_integer(n, 0, W_NOTHING, text), 0, K_PLACE.at(open));
}

fn write_times(open: usize, separator: usize) {
    let close = K_VALUE.at(open);
    let first = DRIVERS.get();
    let frames = FRAMES.get();
    let mut b = open + 1;
    while b < close {
        if K_KIND.at(b) as usize == DOLLAR && K_KIND.at(b + 1) as usize == NAME {
            add_driver(first, K_VALUE.at(b + 1));
        } else if K_KIND.at(b) as usize == DOLLAR && K_KIND.at(b + 1) as usize == OPEN_BRACE && is_name(K_VALUE.at(b + 2), b"count") {
            b = K_VALUE.at(b + 1);
        }
        b += 1;
    }
    let last = DRIVERS.get();
    if last == first {
        fail_at(open, b"nothing to repeat in macro");
    }
    limit(frames + last - first, MAX_FRAMES);
    let depth = REPEATS.next();
    let mut n = 0;
    loop {
        REPEAT.put(depth, n);
        for i in first..last {
            let frame = DRIVER.at(i);
            if frame == 0 {
                REPEATS.set(depth);
                FRAMES.set(frames);
                DRIVERS.set(first);
                return;
            }
            FRAME_AT.put(frames + i - first, N_A.at(frame));
            DRIVER.put(i, N_NEXT.at(frame));
        }
        FRAMES.set(frames + last - first);
        if n > 0 && separator != 0 {
            write_token(separator);
        }
        write_tokens(open + 1, close);
        n += 1;
    }
}

fn write_token(b: usize) {
    let k = K_KIND.at(b) as usize;
    if LOCAL_INNER.get() != 0 && k == NAME && K_KIND.at(b + 1) as usize == NOT && opens(K_KIND.at(b + 2) as usize) && K_KIND.at(b - 1) as usize != COLONS {
        new_token(DOLLAR_CRATE, D_CRATE.at(WRITER.get()), 0, K_PLACE.at(b));
        new_token(COLONS, 0, 0, K_PLACE.at(b));
    }
    let mut context = K_CONTEXT.at(b);
    if k != OPEN_GROUP && k != CLOSE_GROUP {
        context = context_of(context);
    }
    new_token(k, K_VALUE.at(b), context, K_PLACE.at(b));
}

fn write_tokens(first: usize, end: usize) {
    let mut b = first;
    while b < end {
        let k = K_KIND.at(b) as usize;
        if k == DOLLAR && b + 1 < end {
            let after = K_KIND.at(b + 1) as usize;
            if after == OPEN {
                let mut times = K_VALUE.at(b + 1) + 1;
                let mut separator = 0;
                if !is_times(times) {
                    separator = times;
                    times += 1;
                }
                write_times(b + 1, separator);
                b = times + 1;
                continue;
            }
            if after == OPEN_BRACE {
                write_operation(b + 1);
                b = K_VALUE.at(b + 1) + 1;
                continue;
            }
            if after == NAME && K_VALUE.at(b + 1) == W_CRATE {
                new_token(DOLLAR_CRATE, D_CRATE.at(WRITER.get()), context_of(K_CONTEXT.at(b + 1)), K_PLACE.at(b));
                b += 2;
                continue;
            }
            if after == NAME {
                let leaf = find_leaf(K_VALUE.at(b + 1));
                if leaf != 0 {
                    let behind = K_KIND.at(b + 2) as usize;
                    write_leaf(leaf, behind == LESS || behind == SHL);
                    b += 2;
                    continue;
                }
            }
        }
        write_token(b);
        b += 1;
    }
}

static TRANSPARENT: Number = Number::new(); // names of the macro mean what they mean around its use
static CALL_CONTEXT: Number = Number::new();

fn write_body(d: usize, list: usize, first: usize, end: usize, call: usize) -> usize {
    let start = TOKENS.get();
    WRITER.set(d);
    LOCAL_INNER.set(attribute_word(d, b"macro_export", b"local_inner_macros"));
    USED_PLACE.set(place_of(call));
    let kept = attribute(d, b"rustc_macro_transparency");
    TRANSPARENT.set((kept != 0 && is_name(K_VALUE.at(kept + 1), b"transparent")) as usize);
    CALL_CONTEXT.set(K_CONTEXT.at(call));
    FIRST_CONTEXT.set(CONTEXTS.get() + 1);
    FRAME_AT.put(0, list);
    FRAMES.set(1);
    REPEATS.set(0);
    write_tokens(first, end);
    let last = new_token(END, 0, context_of(0), K_PLACE.at(call));
    pair_brackets(start);
    if last - start > 50000000 {
        fail(b"macro writes too much");
    }
    start
}

// The tokens that a macro writes for the arguments in the bracket at open. END stands behind them
pub fn expand(path: usize, first: usize) -> usize {
    let mut open = first;
    let at = P.get();
    let split = SPLIT.get();
    let d = find_macro(path);
    let call = N_TOKEN.at(path);
    if d == 0 && WANTED.get() != 0 {
        return finish_tokens(TOKENS.get()); // one of the programs still to run makes it
    }
    if d == 0 {
        say_name(token_name(N_A.at(N_A.at(path))));
        fail_at(call, b" is an unknown macro");
    }
    let mut close = K_VALUE.at(open);
    let mut result = 0;
    WRITER.set(d);
    BROKEN.set(0);
    if is_program(d) {
        result = expand_program(d, open, call);
    } else if D_BODY.at(d) == 0 {
        let context = new_context(0, place_of(call), d);
        let place = MESSAGE_PLACE.get();
        MESSAGE_PLACE.set(K_PLACE.at(call));
        result = expand_builtin(d, open, context, call);
        MESSAGE_PLACE.set(place);
    } else {
        let nodes = NODES.get();
        let body = D_BODY.at(d);
        if D_NODE.at(d) != 0 {
            let pattern = D_NODE.at(d);
            if match_tokens(pattern + 1, K_VALUE.at(pattern), open + 1, close) == close {
                result = write_body(d, FRAGMENT_LIST.get(), body + 1, K_VALUE.at(body), call);
            }
        } else {
            let mut rule = body + 1;
            while result == 0 && rule < K_VALUE.at(body) {
                if K_KIND.at(rule) as usize == NAME {
                    rule += 3; // derive()
                }
                let arrow = K_VALUE.at(rule) + 1;
                if match_tokens(rule + 1, K_VALUE.at(rule), open + 1, close) == close {
                    result = write_body(d, FRAGMENT_LIST.get(), arrow + 2, K_VALUE.at(arrow + 1), call);
                } else if BROKEN.get() != 0 {
                    open = split_token(open);
                    close = K_VALUE.at(open);
                    continue;
                }
                rule = K_VALUE.at(arrow + 1) + 1;
                if K_KIND.at(rule) as usize == SEMICOLON || K_KIND.at(rule) as usize == COMMA {
                    rule += 1;
                }
            }
        }
        NODES.set(nodes);
        if result == 0 {
            say_context(K_CONTEXT.at(call));
            say_name(D_NAME.at(d));
            say(b": no rule of the macro fits: ");
            for t in open + 1..close {
                if t > open + 60 {
                    break;
                }
                say_token(t);
                say(b" ");
            }
            say(b"\n");
            fail_at(call, b"no rule fits");
        }
    }
    P.set(at);
    SPLIT.set(split);
    result
}
