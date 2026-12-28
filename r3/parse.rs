// Tokens to nodes: paths, types, patterns, expressions
use crate::*;

pub static P: Number = Number::new(); // the present token
pub static SPLIT: Number = Number::new(); // what is left of it, if a part was taken, as > of >>
pub static HERE: Number = Number::new(); // module
pub static EDITION: Number = Number::new();
pub static SKIM: Number = Number::new(); // 1: only find the end, for the arguments of macros
pub static OWN_MODULE: Number = Number::new(); // of the present block, 0 before its first item
pub static BLOCK_START: Number = Number::new(); // definitions before the present block
static NO_STRUCT: Number = Number::new(); // 1: { begins a block, as behind if

// What an invisible bracket holds
pub const EXPRESSION_GROUP: usize = 1;
pub const TYPE_GROUP: usize = 2;

pub fn kind() -> usize {
    if SPLIT.get() != 0 {
        return SPLIT.get();
    }
    K_KIND.at(P.get()) as usize
}

pub fn value() -> usize {
    K_VALUE.at(P.get())
}

pub fn ahead(n: usize) -> usize {
    K_KIND.at(P.get() + n) as usize
}

pub fn next() {
    SPLIT.set(0);
    P.next();
}

pub fn wrong(s: &[u8]) -> ! {
    say_context(K_CONTEXT.at(P.get()));
    say(b"near ");
    for t in P.get()..P.get() + 12 {
        if K_KIND.at(t) as usize == END {
            break;
        }
        say_token(t);
        say(b" ");
    }
    say(b"\n");
    fail_at(P.get(), s)
}

pub fn is(k: usize) -> bool {
    kind() == k
}

pub fn is_word(w: usize) -> bool {
    kind() == NAME && value() == w
}

fn word_ahead(n: usize, w: usize) -> bool {
    ahead(n) == NAME && K_VALUE.at(P.get() + n) == w
}

pub fn take(k: usize) -> bool {
    if kind() != k {
        return false;
    }
    next();
    true
}

pub fn take_word(w: usize) -> bool {
    if !is_word(w) {
        return false;
    }
    next();
    true
}

pub fn expect(k: usize) {
    if !take(k) {
        say(b"expected ");
        say_kind(k);
        say(b" ");
        wrong(b"other token expected");
    }
}

pub fn expect_word(w: usize) {
    if !take_word(w) {
        say_name(w);
        wrong(b" expected");
    }
}

// Whether a token begins with the operator. Then the rest of it stays
pub fn starts(k: usize) -> bool {
    let present = kind();
    if present == k {
        return true;
    }
    if k == GREATER {
        return present == SHR || present == GREATER_EQUAL || present == SHR_ASSIGN;
    }
    if k == LESS {
        return present == SHL;
    }
    if k == AND {
        return present == AND_AND;
    }
    if k == OR {
        return present == OR_OR;
    }
    false
}

pub fn take_start(k: usize) -> bool {
    if !starts(k) {
        return false;
    }
    let present = kind();
    if present == k {
        next();
    } else if present == GREATER_EQUAL {
        SPLIT.set(ASSIGN);
    } else if present == SHR_ASSIGN {
        SPLIT.set(GREATER_EQUAL);
    } else {
        SPLIT.set(k);
    }
    true
}

pub fn is_reserved(name: usize) -> bool {
    if name > LAST_WORD {
        return name == W_GEN && EDITION.get() == 2024;
    }
    if EDITION.get() == 2015 && (name == W_ASYNC || name == W_AWAIT || name == W_TRY || name == W_DYN) {
        return false;
    }
    true
}

pub fn is_free_name() -> bool {
    kind() == NAME && !is_reserved(value())
}

// Token of a name
pub fn take_name() -> usize {
    if !is_free_name() {
        wrong(b"name expected");
    }
    let t = P.get();
    next();
    t
}

pub fn take_lifetime() -> bool {
    take(LIFETIME)
}

// ------ Paths

pub fn new_path(segments: usize, token: usize) -> usize {
    new_node(A_PATH, segments, 0, 0, token)
}

pub fn path_of_token(t: usize) -> usize {
    new_path(new_node(A_SEGMENT, t, 0, 0, t), t)
}

pub fn is_path_start() -> bool {
    if kind() == NAME {
        let v = value();
        return !is_reserved(v) || v == W_SELF || v == W_SELF_TYPE || v == W_SUPER || v == W_CRATE || v == W_TRY && ahead(1) == NOT;
    }
    kind() == COLONS || kind() == DOLLAR_CRATE || starts(LESS) || is_type_group()
}

fn is_type_group() -> bool {
    kind() == OPEN_GROUP && K_CONTEXT.at(P.get()) == TYPE_GROUP
}

pub fn skip_for() {
    // for<'a>
    if is_word(W_FOR) && (ahead(1) == LESS || ahead(1) == SHL) {
        next();
        next();
        while !take_start(GREATER) {
            next();
        }
    }
}

fn read_arguments() -> usize {
    let mut list = 0;
    while !starts(GREATER) {
        let t = P.get();
        if take_lifetime() {
        } else if kind() == NAME && ahead(1) == ASSIGN || kind() == NAME && ahead(1) == COLON {
            next();
            if take(ASSIGN) {
                let binding = read_type_or_constant();
                list = join(list, new_node(T_BINDING, t, binding, 0, t));
            } else {
                next();
                let bounds = read_bounds();
                list = join(list, new_node(T_BINDING, t, 0, bounds, t));
            }
        } else {
            let argument = read_type_or_constant();
            if node(argument) == T_PATH && (is(ASSIGN) || is(COLON)) {
                // Item<'a> = T
                let binding = new_node(T_BINDING, t, 0, 0, t);
                N_D.put(binding, N_B.at(N_A.at(N_A.at(argument))));
                if take(ASSIGN) {
                    let of = read_type_or_constant();
                    N_B.put(binding, of);
                } else {
                    next();
                    let bounds = read_bounds();
                    N_C.put(binding, bounds);
                }
                list = join(list, binding);
            } else {
                list = join(list, argument);
            }
        }
        if !starts(GREATER) {
            expect(COMMA);
        }
    }
    take_start(GREATER);
    list
}

pub fn read_type_or_constant() -> usize {
    let k = kind();
    if k == OPEN_BRACE {
        return read_block();
    }
    if is_word(W_CONST) {
        next();
        return read_block();
    }
    if k == INTEGER || k == CHARACTER || k == BYTE || k == SUB || is_word(W_TRUE) || is_word(W_FALSE) {
        return unary();
    }
    if k == OPEN_GROUP && K_CONTEXT.at(P.get()) == EXPRESSION_GROUP {
        return primary();
    }
    read_type()
}

// A(B, C) -> D or A<B, C>. In expressions only behind ::
fn read_segment(in_expression: bool) -> usize {
    let t = P.get();
    if kind() != NAME && kind() != DOLLAR_CRATE {
        wrong(b"path expected");
    }
    next();
    let segment = new_node(A_SEGMENT, t, 0, 0, t);
    if in_expression && !(kind() == COLONS && (ahead(1) == LESS || ahead(1) == SHL)) {
        return segment;
    }
    if kind() == COLONS && (ahead(1) == LESS || ahead(1) == SHL || ahead(1) == OPEN) {
        next();
    }
    if take_start(LESS) {
        let arguments = read_arguments();
        N_B.put(segment, arguments);
        N_C.put(segment, 1);
    } else if !in_expression && kind() == OPEN {
        next();
        let mut inputs = 0;
        while !is(CLOSE) {
            let input = read_type();
            inputs = join(inputs, input);
            if !is(CLOSE) {
                expect(COMMA);
            }
        }
        next();
        N_B.put(segment, inputs);
        N_C.put(segment, 2);
        if take(ARROW) {
            let result = read_type_without_plus();
            N_D.put(segment, result);
        }
    }
    segment
}

fn more_segments(path: usize, in_expression: bool) {
    while kind() == COLONS && (ahead(1) == NAME || ahead(1) == DOLLAR_CRATE) {
        next();
        let segment = read_segment(in_expression);
        let list = join(N_A.at(path), segment);
        N_A.put(path, list);
    }
}

pub fn read_path(in_expression: bool) -> usize {
    let t = P.get();
    let path = new_path(0, t);
    if is_type_group() {
        next();
        let of = read_type();
        expect(CLOSE_GROUP);
        if kind() != COLONS && node(of) == T_PATH {
            return N_A.at(of);
        }
        N_B.put(path, of);
    } else if take_start(LESS) {
        let of = read_type();
        N_B.put(path, of);
        if take_word(W_AS) {
            let of_trait = read_path(false);
            N_A.put(path, N_A.at(of_trait));
            N_C.put(path, count(N_A.at(of_trait)));
            N_D.put(path, N_D.at(of_trait));
        }
        if !take_start(GREATER) {
            wrong(b"> expected");
        }
    } else {
        if take(COLONS) {
            N_D.put(path, 1);
        }
        let segment = read_segment(in_expression);
        N_A.put(path, segment);
    }
    more_segments(path, in_expression);
    path
}

// ------ Types

// const, ~const or [const]: which functions can run in constants is not checked
fn skip_const() {
    if take(OPEN_SQUARE) {
        expect_word(W_CONST);
        expect(CLOSE_SQUARE);
    } else if take(TILDE) {
        expect_word(W_CONST);
    } else {
        take_word(W_CONST);
    }
}

pub fn read_bounds() -> usize {
    let mut list = 0;
    loop {
        let t = P.get();
        if take_lifetime() {
        } else if take_word(W_USE) {
            // use<'a, T>
            next();
            while !take_start(GREATER) {
                next();
            }
        } else if is(QUESTION) || is(OPEN) || is(TILDE) || is(OPEN_SQUARE) || is_word(W_CONST) || is_word(W_FOR) || is_path_start() {
            let brackets = take(OPEN);
            let mut maybe = 0;
            skip_for();
            skip_const();
            if take(QUESTION) && !take_word(W_CONST) {
                maybe = 1;
            }
            skip_for();
            let path = read_path(false);
            if brackets {
                expect(CLOSE);
            }
            list = join(list, new_node(A_BOUND, path, maybe, 0, t));
        } else {
            return list;
        }
        if !take(ADD) {
            return list;
        }
    }
}

// (A, B: C, ...) -> D of a type fn
fn read_signature() -> usize {
    let t = P.get();
    let mut abi = 0;
    take_word(W_UNSAFE);
    take_word(W_SAFE);
    if take_word(W_EXTERN) {
        abi = intern(b"C");
        if is(TEXT) {
            abi = value();
            next();
        }
    }
    expect_word(W_FN);
    let signature = new_node(A_SIGNATURE, 0, 0, 0, t);
    expect(OPEN);
    let mut list = 0;
    while !is(CLOSE) {
        skip_attributes();
        if take(DOTS3) {
            N_C.put(signature, 1);
        } else {
            if kind() == NAME && ahead(1) == COLON {
                next();
                next();
            }
            let input = read_type();
            list = join(list, new_node(A_ARGUMENT, 0, input, 0, N_TOKEN.at(input)));
        }
        if !is(CLOSE) {
            expect(COMMA);
        }
    }
    next();
    N_A.put(signature, list);
    if take(ARROW) {
        let result = read_type_without_plus();
        N_B.put(signature, result);
    }
    N_D.put(signature, abi);
    signature
}

pub fn read_type() -> usize {
    let t = P.get();
    let first = read_type_without_plus();
    if is(ADD) && node(first) == T_PATH {
        // A + B without dyn
        next();
        let bound = new_node(A_BOUND, N_A.at(first), 0, 0, t);
        let more = read_bounds();
        return new_node(T_OBJECT, join(bound, more), 0, 0, t);
    }
    first
}

fn is_function_type() -> bool {
    is_word(W_FN) || is_word(W_UNSAFE) || is_word(W_EXTERN)
}

pub fn read_type_without_plus() -> usize {
    let t = P.get();
    if is_word(W_FOR) {
        skip_for();
        if !is_function_type() {
            let bounds = read_bounds();
            return new_node(T_OBJECT, bounds, 0, 0, t);
        }
    }
    if is_type_group() {
        let path = read_path(false);
        if node(path) == A_PATH && N_A.at(path) == 0 {
            return N_B.at(path);
        }
        return new_node(T_PATH, path, 0, 0, t);
    }
    if take_start(AND) {
        take_lifetime();
        let mut mutable = 0;
        if take_word(W_MUT) {
            mutable = 1;
        }
        let to = read_type_without_plus();
        return new_node(T_REFER, to, mutable, 0, t);
    }
    if take(MUL) {
        let mut mutable = 0;
        if take_word(W_MUT) {
            mutable = 1;
        } else {
            expect_word(W_CONST);
        }
        let to = read_type_without_plus();
        return new_node(T_POINTER, to, mutable, 0, t);
    }
    if take(NOT) {
        return new_node(T_NEVER, 0, 0, 0, t);
    }
    if take(OPEN_SQUARE) {
        let part = read_type();
        if take(SEMICOLON) {
            let length = expression();
            expect(CLOSE_SQUARE);
            return new_node(T_ARRAY, part, length, 0, t);
        }
        expect(CLOSE_SQUARE);
        return new_node(T_SLICE, part, 0, 0, t);
    }
    if take(OPEN) {
        let mut list = 0;
        let mut comma = false;
        while !is(CLOSE) {
            let part = read_type();
            list = join(list, part);
            comma = take(COMMA);
            if !comma && !is(CLOSE) {
                wrong(b", or ) expected");
            }
        }
        next();
        if list != 0 && N_NEXT.at(list) == 0 && !comma {
            return list;
        }
        return new_node(T_TUPLE, list, 0, 0, t);
    }
    if is_function_type() {
        let signature = read_signature();
        return new_node(T_FUNCTION, signature, 0, 0, t);
    }
    if take_word(W_UNDERSCORE) {
        return new_node(T_OPEN, 0, 0, 0, t);
    }

    if is_word(W_DYN) && (EDITION.get() != 2015 || ahead(1) == NAME || ahead(1) == LIFETIME || ahead(1) == COLONS || ahead(1) == DOLLAR_CRATE || ahead(1) == OPEN) {
        next();
        let bounds = read_bounds();
        return new_node(T_OBJECT, bounds, 0, 0, t);
    }
    if take_word(W_IMPL) {
        let bounds = read_bounds();
        return new_node(T_IMPL, bounds, 0, 0, t);
    }
    if !is_path_start() {
        wrong(b"type expected");
    }
    let path = read_path(false);
    if N_A.at(path) == 0 {
        return N_B.at(path);
    }
    if is(NOT) && ahead(1) >= OPEN && ahead(1) <= OPEN_BRACE && opens(ahead(1)) {
        if is_name(K_VALUE.at(P.get() - 1), b"pattern_type") {
            // pattern_type!(T is pattern), also where the macro is not known yet
            next();
            next();
            let limited = read_type();
            next();
            let pattern = read_pattern();
            expect(CLOSE);
            return new_node(T_LIMITED, limited, pattern, 0, t);
        }
        next();
        let open = P.get();
        P.set(K_VALUE.at(open) + 1);
        if SKIM.get() != 0 {
            return new_node(T_OPEN, 0, 0, 0, t);
        }
        let behind = P.get();
        P.set(expand(path, open));
        let of = read_type();
        expect(END);
        P.set(behind);
        return of;
    }
    new_node(T_PATH, path, 0, 0, t)
}

// ------ Patterns

pub fn read_pattern() -> usize {
    let t = P.get();
    take_start(OR);
    let first = read_pattern_part();
    if !is(OR) {
        return first;
    }
    let mut list = first;
    while take(OR) {
        let more = read_pattern_part();
        list = join(list, more);
    }
    new_node(P_OR, list, 0, 0, t)
}

fn pattern_list(end: usize) -> usize {
    let mut list = 0;
    while !is(end) {
        skip_attributes();
        let part = read_pattern();
        list = join(list, part);
        if !is(end) {
            expect(COMMA);
        }
    }
    next();
    list
}

pub fn is_literal() -> bool {
    let k = kind();
    k >= INTEGER && k <= BYTE || is_word(W_TRUE) || is_word(W_FALSE) || k == SUB || k == OPEN_GROUP && K_CONTEXT.at(P.get()) == EXPRESSION_GROUP
}

// The value at the end of a range
fn pattern_value() -> usize {
    if is_literal() {
        return unary();
    }
    let t = P.get();
    let path = read_path(true);
    new_node(E_PATH, path, 0, 0, t)
}

fn starts_value() -> bool {
    is_literal() || is_path_start()
}

fn range_pattern(from: usize, t: usize) -> usize {
    let mut includes = 0;
    if is(DOTS_EQUAL) || is(DOTS3) {
        includes = 1;
    }
    next();
    let mut to = 0;
    if starts_value() {
        to = pattern_value();
    }
    new_node(P_RANGE, from, to, includes, t)
}

fn is_range() -> bool {
    is(DOTS) || is(DOTS_EQUAL) || is(DOTS3)
}

fn field_patterns() -> usize {
    let mut list = 0;
    while !is(CLOSE_BRACE) {
        let wanted = read_attributes(0);
        let t = P.get();
        if take(DOTS) {
            // the rest does not matter
        } else {
            let mut pattern = 0;
            let mut name = t;
            if ahead(1) == COLON {
                next();
                next();
                pattern = read_pattern();
            } else {
                let mut mode = 0;
                if take_word(W_REF) {
                    mode = 1;
                }
                if take_word(W_MUT) {
                    mode += 2;
                }
                name = take_name();
                pattern = new_node(P_BIND, name, mode, 0, name);
            }
            if attributes_allow(wanted) {
                list = join(list, new_node(P_FIELD, name, pattern, 0, t));
            }
        }
        if !is(CLOSE_BRACE) {
            expect(COMMA);
        }
    }
    next();
    list
}

pub fn read_pattern_part() -> usize {
    let t = P.get();
    if take_word(W_UNDERSCORE) {
        return new_node(P_ANY, 0, 0, 0, t);
    }
    if take(NOT) {
        let of = read_pattern_part();
        return new_node(P_NOT, of, 0, 0, t);
    }
    if is_word(W_BUILTIN) && ahead(1) == HASH {
        // builtin # deref(pattern)
        P.set(P.get() + 4);
        let of = read_pattern();
        expect(CLOSE);
        return new_node(P_DEREF, of, 0, 0, t);
    }
    if take_start(AND) {
        let mut mutable = 0;
        if take_word(W_MUT) {
            mutable = 1;
        }
        let to = read_pattern_part();
        return new_node(P_REFER, to, mutable, 0, t);
    }
    if take(OPEN) {
        let list = pattern_list(CLOSE);
        if list != 0 && N_NEXT.at(list) == 0 && node(list) != P_REST && K_KIND.at(P.get() - 2) as usize != COMMA {
            return list;
        }
        return new_node(P_TUPLE, list, 0, 0, t);
    }
    if take(OPEN_SQUARE) {
        let list = pattern_list(CLOSE_SQUARE);
        return new_node(P_SLICE, list, 0, 0, t);
    }
    if is(DOTS) && (ahead(1) == COMMA || ahead(1) == CLOSE || ahead(1) == CLOSE_SQUARE || ahead(1) == OR) {
        next();
        return new_node(P_REST, 0, 0, 0, t);
    }
    if is_range() {
        return range_pattern(0, t);
    }
    if is_literal() {
        let from = unary();
        if is_range() {
            return range_pattern(from, t);
        }
        return new_node(P_LITERAL, from, 0, 0, t);
    }
    if take_word(W_CONST) {
        let block = read_block();
        return new_node(P_LITERAL, block, 0, 0, t);
    }
    let mut mode = 0;
    if take_word(W_REF) {
        mode = 1;
    }
    if take_word(W_MUT) {
        mode += 2;
    }
    let next_kind = ahead(1);
    let free = is_free_name() || is_word(W_SELF);
    if mode != 0 || free && next_kind != COLONS && next_kind != OPEN && next_kind != OPEN_BRACE && next_kind != NOT && next_kind != DOTS3
        && next_kind != DOTS_EQUAL && next_kind != DOTS
    {
        let name = P.get();
        next();
        let mut of = 0;
        if take(AT_SIGN) {
            of = read_pattern_part();
        }
        return new_node(P_BIND, name, mode, of, name);
    }
    if !is_path_start() {
        wrong(b"pattern expected");
    }
    let path = read_path(true);
    if is(NOT) {
        next();
        let open = P.get();
        P.set(K_VALUE.at(open) + 1);
        if SKIM.get() != 0 {
            return new_node(P_ANY, 0, 0, 0, t);
        }
        let behind = P.get();
        P.set(expand(path, open));
        let of = read_pattern();
        expect(END);
        P.set(behind);
        return of;
    }
    if take(OPEN) {
        let list = pattern_list(CLOSE);
        return new_node(P_CALL, path, list, 0, t);
    }
    if take(OPEN_BRACE) {
        let list = field_patterns();
        return new_node(P_STRUCT, path, list, 0, t);
    }
    if is_range() {
        return range_pattern(new_node(E_PATH, path, 0, 0, t), t);
    }
    new_node(P_PATH, path, 0, 0, t)
}

// ------ Expressions

fn level(k: usize) -> usize {
    if k == ASSIGN || k >= ADD_ASSIGN && k <= OR_ASSIGN || k == SHL_ASSIGN || k == SHR_ASSIGN {
        return 1;
    }
    if k == DOTS || k == DOTS_EQUAL || k == DOTS3 {
        return 2;
    }
    if k == OR_OR {
        return 3;
    }
    if k == AND_AND {
        return 4;
    }
    if k >= EQUAL && k <= GREATER_EQUAL || k == LESS || k == GREATER {
        return 5;
    }
    if k == OR {
        return 6;
    }
    if k == XOR {
        return 7;
    }
    if k == AND {
        return 8;
    }
    if k == SHL || k == SHR {
        return 9;
    }
    if k == ADD || k == SUB {
        return 10;
    }
    if k == MUL || k == DIV || k == REM {
        return 11;
    }
    0
}

pub fn expression() -> usize {
    let before = NO_STRUCT.get();
    NO_STRUCT.set(0);
    let e = binary(1);
    NO_STRUCT.set(before);
    e
}

fn read_condition() -> usize {
    let before = NO_STRUCT.get();
    NO_STRUCT.set(1);
    let e = binary(1);
    NO_STRUCT.set(before);
    e
}

pub fn starts_expression() -> bool {
    let k = kind();
    if k == OPEN_BRACE {
        return NO_STRUCT.get() == 0;
    }
    if k == NAME {
        let v = value();
        return !is_reserved(v) || v >= W_SELF && v <= W_SELF_TYPE || v == W_SUPER || v == W_CRATE || v == W_BOX || v == W_BREAK || v == W_CONST
            || v == W_CONTINUE || v == W_FALSE || v == W_FOR || v == W_IF || v == W_LET || v == W_LOOP || v == W_MATCH || v == W_MOVE || v == W_RETURN
            || v == W_TRUE || v == W_UNSAFE || v == W_WHILE || v == W_YIELD || v == W_STATIC || v == W_TRY || v == W_DO || v == W_UNDERSCORE;
    }
    k >= INTEGER && k <= DOLLAR_CRATE || k == LIFETIME || k == OPEN || k == OPEN_SQUARE || k == OPEN_GROUP || k == COLONS || k == NOT || k == SUB || k == MUL
        || starts(AND) || starts(OR) || starts(LESS) || k == HASH || k == DOTS || k == DOTS_EQUAL
}

fn binary(least: usize) -> usize {
    let t = P.get();
    let mut left = 0;
    if is(DOTS) || is(DOTS_EQUAL) {
        let mut includes = 0;
        if is(DOTS_EQUAL) {
            includes = 1;
        }
        next();
        let mut to = 0;
        if starts_expression() {
            to = binary(3);
        }
        left = new_node(E_RANGE, 0, to, includes, t);
    } else {
        left = unary();
    }
    operators(left, least)
}

// ------ (a, b.c) = value: { let (x, y) = value; a = x; b.c = y; }

fn is_unpacked(e: usize) -> bool {
    let k = node(e);
    k == E_TUPLE || k == E_ARRAY || k == E_STRUCT || k == E_CALL && node(N_A.at(e)) == E_PATH
}

static UNPACKED: Number = Number::new(); // the assignments

fn unpacking(left: usize, right: usize, t: usize) -> usize {
    let before = UNPACKED.get();
    UNPACKED.set(0);
    let pattern = pattern_of(left);
    let first = new_node(S_LET, pattern, 0, right, t);
    let block = new_node(E_BLOCK, join(first, UNPACKED.get()), 0, 0, t);
    UNPACKED.set(before);
    block
}

// The pattern for the left side of an assignment
fn pattern_of(e: usize) -> usize {
    let k = node(e);
    let t = N_TOKEN.at(e);
    if k == E_PATH && N_A.at(e) == 0 {
        return new_node(P_ANY, 0, 0, 0, t);
    }
    if k == E_RANGE && N_A.at(e) == 0 && N_B.at(e) == 0 {
        return new_node(P_REST, 0, 0, 0, t);
    }
    if !is_unpacked(e) {
        name_text(b"=");
        name_number(t);
        let name = new_token(NAME, name_done(), 0, K_PLACE.at(t));
        let from = new_node(E_PATH, path_of_token(name), 0, 0, name);
        UNPACKED.set(join(UNPACKED.get(), new_node(S_DONE, new_node(E_ASSIGN, e, from, 0, t), 0, 0, t)));
        return new_node(P_BIND, name, 0, 0, name);
    }
    if k == E_STRUCT {
        let mut fields = 0;
        let mut one = N_B.at(e);
        while one != 0 {
            let part = pattern_of(N_B.at(one));
            fields = join(fields, new_node(P_FIELD, N_A.at(one), part, 0, t));
            one = N_NEXT.at(one);
        }
        return new_node(P_STRUCT, N_A.at(e), fields, 0, t);
    }
    let mut parts = N_A.at(e);
    if k == E_CALL {
        parts = N_B.at(e);
    }
    let mut list = 0;
    while parts != 0 {
        list = join(list, pattern_of(parts));
        parts = N_NEXT.at(parts);
    }
    if k == E_CALL {
        return new_node(P_CALL, N_A.at(N_A.at(e)), list, 0, t);
    }
    if k == E_ARRAY {
        return new_node(P_SLICE, list, 0, 0, t);
    }
    new_node(P_TUPLE, list, 0, 0, t)
}

fn operators(first: usize, least: usize) -> usize {
    let mut left = first;
    loop {
        let t = P.get();
        let k = kind();
        if k == NAME && value() == W_AS {
            next();
            let to = read_type_without_plus();
            left = new_node(E_CAST, left, to, 0, t);
            continue;
        }
        let l = level(k);
        if l == 0 || l < least {
            return left;
        }
        next();
        if l == 1 {
            let right = binary(1);
            let mut operator = 0;
            if k != ASSIGN {
                operator = operator_of(k);
            }
            if operator == 0 && node(left) != E_PATH && is_unpacked(left) {
                left = unpacking(left, right, t);
            } else {
                left = new_node(E_ASSIGN, left, right, operator, t);
            }
        } else if l == 2 {
            let mut to = 0;
            if starts_expression() {
                to = binary(3);
            }
            let mut includes = 1;
            if k == DOTS {
                includes = 0;
            }
            left = new_node(E_RANGE, left, to, includes, t);
        } else {
            let right = binary(l + 1);
            left = new_node(E_BINARY, left, right, k, t);
        }
    }
}

// + of +=
fn operator_of(k: usize) -> usize {
    if k == SHL_ASSIGN {
        return SHL;
    }
    if k == SHR_ASSIGN {
        return SHR;
    }
    if k <= XOR_ASSIGN {
        return ADD + (k - ADD_ASSIGN);
    }
    if k == AND_ASSIGN {
        return AND;
    }
    OR
}

pub fn unary() -> usize {
    let t = P.get();
    if is(SUB) || is(NOT) || is(MUL) {
        let operator = kind();
        next();
        let of = unary();
        return new_node(E_UNARY, of, operator, 0, t);
    }
    if take_start(AND) {
        let mut raw = 0;
        let mut mutable = 0;
        if is_word(W_RAW) && (word_ahead(1, W_CONST) || word_ahead(1, W_MUT)) {
            raw = 1;
            next();
            if is_word(W_MUT) {
                mutable = 1;
            }
            next();
        } else if take_word(W_MUT) {
            mutable = 1;
        }
        let of = unary();
        return new_node(E_REFER, of, mutable, raw, t);
    }
    if is(HASH) {
        skip_attributes();
        return unary();
    }
    let first = primary();
    postfix(first)
}

// The attributes of an expression in a list. In what a macro makes of its $x:expr they are inside of a group
fn element_attributes() -> usize {
    let at = P.get();
    if kind() == OPEN_GROUP && K_CONTEXT.at(at) == EXPRESSION_GROUP && K_KIND.at(at + 1) as usize == HASH {
        P.set(at + 1);
        let wanted = read_attributes(0);
        P.set(at);
        return wanted;
    }
    read_attributes(0)
}

pub fn expression_list(end: usize) -> usize {
    let mut list = 0;
    while !is(end) {
        let wanted = element_attributes();
        let part = expression();
        if attributes_allow(wanted) {
            list = join(list, part);
        }
        if !is(end) {
            expect(COMMA);
        }
    }
    next();
    list
}

fn postfix(first: usize) -> usize {
    let mut e = first;
    loop {
        let t = P.get();
        if take(QUESTION) {
            e = new_node(E_TRY, e, 0, 0, t);
        } else if take(OPEN) {
            let list = expression_list(CLOSE);
            e = new_node(E_CALL, e, list, 0, t);
        } else if take(OPEN_SQUARE) {
            let index = expression();
            expect(CLOSE_SQUARE);
            e = new_node(E_INDEX, e, index, 0, t);
        } else if take(DOT) {
            let name = P.get();
            if is(REAL) {
                e = two_fields(e);
            } else if take(INTEGER) {
                e = new_node(E_FIELD, e, name, 0, name);
            } else {
                let segment = read_segment(true);
                if take(OPEN) {
                    let list = expression_list(CLOSE);
                    e = new_node(E_METHOD, e, segment, list, name);
                } else {
                    e = new_node(E_FIELD, e, name, 0, name);
                }
            }
        } else {
            return e;
        }
    }
}

fn number_token(first: usize, end: usize, text: usize, t: usize) -> usize {
    let mut n = 0;
    for i in first..end {
        n = n * 10 + NAME_BYTES.at(NAME_START.at(text) + i) as usize - 48;
    }
    name_number(n);
    let name = name_done();
    new_token(INTEGER, new_integer(n, 0, W_NOTHING, name), 0, K_PLACE.at(t))
}

// x.0.1 was read as the number 0.1, x.0. as 0.
fn two_fields(e: usize) -> usize {
    let t = P.get();
    let text = value();
    let mut dot = 0;
    while NAME_BYTES.at(NAME_START.at(text) + dot) != b'.' {
        dot += 1;
    }
    next();
    let a = number_token(0, dot, text, t);
    let first = new_node(E_FIELD, e, a, 0, t);
    if dot + 1 == NAME_LENGTH.at(text) {
        let segment = read_segment(true);
        let name = N_A.at(segment);
        if take(OPEN) {
            let list = expression_list(CLOSE);
            return new_node(E_METHOD, first, segment, list, name);
        }
        return new_node(E_FIELD, first, name, 0, name);
    }
    let b = number_token(dot + 1, NAME_LENGTH.at(text), text, t);
    new_node(E_FIELD, first, b, 0, t)
}

fn struct_fields(path: usize, t: usize) -> usize {
    let mut list = 0;
    let mut base = 0;
    while !is(CLOSE_BRACE) {
        let wanted = read_attributes(0);
        let name = P.get();
        if take(DOTS) {
            if is(CLOSE_BRACE) {
                base = new_node(P_REST, 0, 0, 0, name);
            } else {
                base = expression();
            }
        } else {
            next();
            let mut of = 0;
            if take(COLON) {
                of = expression();
            } else {
                of = new_node(E_PATH, path_of_token(name), 0, 0, name);
            }
            if attributes_allow(wanted) {
                list = join(list, new_node(E_INITIAL, name, of, 0, name));
            }
        }
        if !is(CLOSE_BRACE) {
            expect(COMMA);
        }
    }
    next();
    new_node(E_STRUCT, path, list, base, t)
}

fn read_if() -> usize {
    let t = P.get();
    next();
    let when = read_condition();
    let then = read_block();
    let mut other = 0;
    if take_word(W_ELSE) {
        if is_word(W_IF) {
            other = read_if();
        } else {
            other = read_block();
        }
    }
    let e = new_node(E_IF, when, then, other, t);
    e
}

fn read_match() -> usize {
    let t = P.get();
    next();
    let of = read_condition();
    expect(OPEN_BRACE);
    skip_inner_attributes();
    let mut arms = 0;
    while !is(CLOSE_BRACE) {
        let wanted = read_attributes(0);
        let place = P.get();
        let pattern = read_pattern();
        let mut when = 0;
        if take_word(W_IF) {
            when = expression();
        }
        expect(FAT_ARROW);
        let first = kind();
        let body = statement_expression();
        if attributes_allow(wanted) {
            arms = join(arms, new_node(E_ARM, pattern, when, body, place));
        }
        if !take(COMMA) && !is(CLOSE_BRACE) && !(first == OPEN_BRACE || is_block(body)) {
            wrong(b", expected");
        }
    }
    next();
    new_node(E_MATCH, of, arms, 0, t)
}

// gen { ... yield v; ... } is an iterator made of a closure that yields
fn starts_generator() -> bool {
    let moves = (ahead(1) == NAME && K_VALUE.at(P.get() + 1) == W_MOVE) as usize;
    kind() == NAME && K_VALUE.at(P.get()) == W_GEN && EDITION.get() == 2024 && ahead(1 + moves) == OPEN_BRACE
}

fn read_generator() -> usize {
    let t = P.get();
    next();
    let moves = take_word(W_MOVE);
    let body = read_block();
    let closure = new_node(E_CLOSURE, 0, 0, body, t);
    N_D.put(closure, moves as usize);
    let back = P.get();
    let start = TOKENS.get();
    emit(b"_core::iter::from_coroutine", 0);
    P.set(finish_tokens(start));
    let path = read_path(true);
    P.set(back);
    new_node(E_CALL, new_node(E_PATH, path, 0, 0, t), closure, 0, t)
}

fn read_closure() -> usize {
    let t = P.get();
    let mut moves = 0;
    skip_for();
    take_word(W_CONST);
    take_word(W_STATIC);
    if take_word(W_ASYNC) {
        wrong(b"async is not supported");
    }
    if take_word(W_MOVE) {
        moves = 1;
    }
    let mut list = 0;
    if !take(OR_OR) {
        expect(OR);
        while !starts(OR) {
            skip_attributes();
            let place = P.get();
            let pattern = read_pattern_part();
            let mut of = 0;
            if take(COLON) {
                of = read_type();
            }
            list = join(list, new_node(A_ARGUMENT, pattern, of, 0, place));
            if !starts(OR) {
                expect(COMMA);
            }
        }
        take_start(OR);
    }
    let mut result = 0;
    let mut body = 0;
    if take(ARROW) {
        result = read_type_without_plus();
        body = read_block();
    } else {
        body = binary(1);
    }
    let e = new_node(E_CLOSURE, list, result, body, t);
    N_D.put(e, moves);
    e
}

fn read_loop(label: usize) -> usize {
    let t = P.get();
    if take_word(W_LOOP) {
        let block = read_block();
        return new_node(E_LOOP, block, label, 0, t);
    }
    if take_word(W_WHILE) {
        let when = read_condition();
        let block = read_block();
        return new_node(E_WHILE, when, block, label, t);
    }
    if take_word(W_FOR) {
        let pattern = read_pattern();
        expect_word(W_IN);
        let values = read_condition();
        let block = read_block();
        let e = new_node(E_FOR, pattern, values, block, t);
        N_D.put(e, label);
        return e;
    }
    let block = read_block();
    N_B.put(block, label);
    block
}

fn optional_expression() -> usize {
    if starts_expression() {
        return binary(1);
    }
    0
}

fn macro_expression(path: usize) -> usize {
    let t = P.get();
    next();
    let open = P.get();
    if !opens(kind()) {
        wrong(b"bracket expected");
    }
    let behind = K_VALUE.at(open) + 1;
    P.set(behind);
    if SKIM.get() != 0 {
        return new_node(E_TUPLE, 0, 0, 0, t);
    }
    P.set(expand(path, open));
    let e = expanded_expression();
    P.set(behind);
    e
}

// What a macro wrote, up to END
pub fn expanded_expression() -> usize {
    let t = P.get();
    let module = HERE.get();
    let before = NO_STRUCT.get();
    let start = BLOCK_START.get();
    NO_STRUCT.set(0);
    if OWN_MODULE.get() == 0 {
        BLOCK_START.set(DEFINITIONS.get());
    }
    let list = read_statements(END);
    BLOCK_START.set(start);
    NO_STRUCT.set(before);
    if HERE.get() == module && list != 0 && N_NEXT.at(list) == 0 && node(list) != S_LET {
        return N_A.at(list);
    }
    let block = new_node(E_BLOCK, list, 0, 0, t);
    if HERE.get() != module {
        N_D.put(block, HERE.get());
        HERE.set(module);
        OWN_MODULE.set(0);
    }
    block
}

// builtin # name(...): what macros of the crate core ask the compiler for
fn read_builtin() -> usize {
    next();
    next();
    let name = P.get();
    next();
    expect(OPEN);
    let e = new_node(E_BUILTIN, name, 0, 0, name);
    if is_name(K_VALUE.at(name), b"offset_of") || is_name(K_VALUE.at(name), b"field_of") {
        let of = read_type();
        N_B.put(e, of);
        expect(COMMA);
        let mut list = 0;
        while !is(CLOSE) {
            // a field after the other, each between invisible brackets if a macro wrote it
            if is(REAL) {
                fail_at(P.get(), b"field expected");
            }
            if !is(DOT) && !is(OPEN_GROUP) && !is(CLOSE_GROUP) {
                list = join(list, new_node(A_SEGMENT, P.get(), 0, 0, P.get()));
            }
            next();
        }
        N_C.put(e, list);
    } else {
        let of = expression();
        N_B.put(e, of);
        if take(COMMA) && !is(CLOSE) {
            let to = read_type();
            N_C.put(e, to);
        }
    }
    expect(CLOSE);
    e
}

pub fn primary() -> usize {
    let t = P.get();
    let k = kind();
    if k == OPEN_GROUP && K_CONTEXT.at(t) == EXPRESSION_GROUP {
        next();
        let e = expression();
        expect(CLOSE_GROUP);
        return e;
    }
    if k >= INTEGER && k <= BYTE {
        next();
        return new_node(E_LITERAL, t, 0, 0, t);
    }
    if starts_generator() {
        return read_generator();
    }
    if k == OPEN {
        next();
        let mut list = 0;
        let mut comma = false;
        while !is(CLOSE) {
            let wanted = element_attributes();
            let part = expression();
            if attributes_allow(wanted) {
                list = join(list, part);
            }
            if take(COMMA) {
                comma = true;
            } else if !is(CLOSE) {
                wrong(b", or ) expected");
            }
        }
        next();
        if list != 0 && N_NEXT.at(list) == 0 && !comma {
            return list;
        }
        return new_node(E_TUPLE, list, 0, 0, t);
    }
    if k == OPEN_SQUARE {
        next();
        if is(CLOSE_SQUARE) {
            next();
            return new_node(E_ARRAY, 0, 0, 0, t);
        }
        let wanted = element_attributes();
        let first = expression();
        if take(SEMICOLON) {
            let times = expression();
            expect(CLOSE_SQUARE);
            return new_node(E_REPEAT, first, times, 0, t);
        }
        let mut list = first;
        if !attributes_allow(wanted) {
            list = 0;
        }
        if !is(CLOSE_SQUARE) {
            expect(COMMA);
        }
        if is(CLOSE_SQUARE) {
            next();
        } else {
            let more = expression_list(CLOSE_SQUARE);
            list = join(list, more);
        }
        return new_node(E_ARRAY, list, 0, 0, t);
    }
    if k == OPEN_BRACE {
        return read_block();
    }
    if k == OR || k == OR_OR {
        return read_closure();
    }
    if k == LIFETIME {
        next();
        expect(COLON);
        return read_loop(t);
    }
    if k == NAME && is_reserved(value()) {
        let v = value();
        if v == W_TRUE || v == W_FALSE {
            next();
            return new_node(E_LITERAL, t, 0, 0, t);
        }
        if v == W_IF {
            return read_if();
        }
        if v == W_MATCH {
            return read_match();
        }
        if v == W_MOVE || v == W_STATIC || v == W_ASYNC || v == W_FOR && ahead(1) == LESS || v == W_CONST && ahead(1) != OPEN_BRACE {
            return read_closure();
        }
        if v == W_LOOP || v == W_WHILE || v == W_FOR {
            return read_loop(0);
        }
        if v == W_UNSAFE || v == W_CONST {
            next();
            let block = read_block();
            N_C.put(block, v);
            return block;
        }
        if v == W_LET {
            next();
            let pattern = read_pattern();
            expect(ASSIGN);
            let of = binary(5);
            return new_node(E_LET, pattern, of, 0, t);
        }
        if v == W_RETURN {
            next();
            let of = optional_expression();
            return new_node(E_RETURN, of, 0, 0, t);
        }
        if v == W_YIELD {
            next();
            let of = optional_expression();
            return new_node(E_YIELD, of, 0, 0, t);
        }
        if v == W_BREAK {
            next();
            let mut label = 0;
            if is(LIFETIME) {
                label = P.get();
                next();
            }
            let of = optional_expression();
            return new_node(E_BREAK, label, of, 0, t);
        }
        if v == W_CONTINUE {
            next();
            let mut label = 0;
            if is(LIFETIME) {
                label = P.get();
                next();
            }
            return new_node(E_CONTINUE, label, 0, 0, t);
        }
        if v == W_DO {
            next();
            if !is_name(value(), b"yeet") {
                wrong(b"yeet expected");
            }
            next();
            let mut of = optional_expression();
            if of == 0 {
                of = new_node(E_TUPLE, 0, 0, 0, t);
            }
            return new_node(E_TRY, of, 1, 0, t);
        }
        if v == W_TRY && ahead(1) == OPEN_BRACE {
            next();
            let block = read_block();
            N_C.put(block, W_TRY);
            return block;
        }
        if v == W_UNDERSCORE {
            next();
            return new_node(E_PATH, 0, 0, 0, t);
        }
    }
    if is_word(W_BUILTIN) && ahead(1) == HASH {
        return read_builtin();
    }
    if !is_path_start() {
        wrong(b"expression expected");
    }
    let path = read_path(true);
    if is(NOT) && ahead(1) >= OPEN && ahead(1) <= OPEN_BRACE && opens(ahead(1)) {
        return macro_expression(path);
    }
    if is(OPEN_BRACE) && NO_STRUCT.get() == 0 {
        next();
        let before = NO_STRUCT.get();
        let e = struct_fields(path, t);
        NO_STRUCT.set(before);
        return e;
    }
    new_node(E_PATH, path, 0, 0, t)
}

// ------ Blocks

pub fn is_block(e: usize) -> bool {
    let k = node(e);
    k == E_BLOCK || k == E_IF || k == E_MATCH || k == E_LOOP || k == E_WHILE || k == E_FOR
}

// An expression that ends behind } if it begins with a block
fn statement_expression() -> usize {
    let first = kind();
    let mut starts_block = first == OPEN_BRACE || first == LIFETIME;
    if first == NAME {
        let v = value();
        starts_block = v == W_IF || v == W_MATCH || v == W_LOOP || v == W_WHILE || v == W_FOR || (v == W_UNSAFE || v == W_CONST || v == W_TRY) && ahead(1) == OPEN_BRACE;
    }
    if !starts_block {
        return expression();
    }
    let e = primary();
    if is(DOT) || is(QUESTION) {
        let more = postfix(e);
        return operators(more, 1);
    }
    e
}

pub fn read_block() -> usize {
    let t = P.get();
    expect(OPEN_BRACE);
    if SKIM.get() != 0 {
        P.set(K_VALUE.at(t) + 1);
        SPLIT.set(0);
        return new_node(E_BLOCK, 0, 0, 0, t);
    }
    let module = HERE.get();
    let macros = MACROS.get();
    let no_struct = NO_STRUCT.get();
    let own = OWN_MODULE.get();
    let start = BLOCK_START.get();
    NO_STRUCT.set(0);
    OWN_MODULE.set(0);
    BLOCK_START.set(DEFINITIONS.get());
    skip_inner_attributes();
    let list = read_statements(CLOSE_BRACE);
    NO_STRUCT.set(no_struct);
    let block = new_node(E_BLOCK, list, 0, 0, t);
    if HERE.get() != module {
        N_D.put(block, HERE.get());
        HERE.set(module);
    }
    OWN_MODULE.set(own);
    BLOCK_START.set(start);
    MACROS.set(macros);
    block
}

// The module of the items in this block. The modules of blocks inside of it that came before its first item belong to it
fn block_module() {
    let outside = HERE.get();
    let d = new_definition(MODULE, 0, 0);
    for inside in BLOCK_START.get()..d {
        if has(inside, ANONYMOUS) && D_PARENT.at(inside) == outside {
            D_PARENT.put(inside, d);
            D_MODULE.put(inside, d);
        }
    }
    D_PARENT.put(d, outside);
    D_CRATE.put(d, D_CRATE.at(outside));
    D_MODULE.put(d, outside);
    D_MACROS.put(d, MACROS.get());
    set_flag(d, ANONYMOUS);
    HERE.set(d);
    OWN_MODULE.set(d);
}

fn read_let(t: usize) -> usize {
    next();
    let pattern = read_pattern();
    let mut of = 0;
    let mut initial = 0;
    if take(COLON) {
        of = read_type();
    }
    if take(ASSIGN) {
        initial = expression();
    }
    let one = new_node(S_LET, pattern, of, initial, t);
    if take_word(W_ELSE) {
        let other = read_block();
        N_D.put(one, other);
    }
    if !is(END) {
        expect(SEMICOLON);
    }
    one
}

// name! { ... } as a statement. Returns its statements, or 0 with the expression that goes on in GOES_ON
static GOES_ON: Number = Number::new();

fn statement_macro() -> usize {
    let start = P.get();
    let path = read_path(true);
    let bang = P.get();
    next();
    let open = P.get();
    let behind = K_VALUE.at(open) + 1;
    let braces = kind() == OPEN_BRACE;
    P.set(behind);
    let ends = is(SEMICOLON) || is(END);
    if ends || braces && !is(DOT) && !is(QUESTION) {
        if SKIM.get() != 0 {
            take(SEMICOLON);
            GOES_ON.set(0);
            return 0;
        }
        P.set(expand(path, open));
        let list = read_statements(END);
        P.set(behind);
        if take(SEMICOLON) && list != 0 {
            let mut last = list;
            while N_NEXT.at(last) != 0 {
                last = N_NEXT.at(last);
            }
            if node(last) == S_VALUE {
                N_KIND.put(last, S_DONE as u8);
            }
        }
        GOES_ON.set(0);
        return list;
    }
    P.set(bang);
    let e = macro_expression(path);
    let more = postfix(e);
    GOES_ON.set(operators(more, 1));
    N_TOKEN.put(GOES_ON.get(), start);
    0
}

fn is_macro_statement() -> bool {
    if !is_path_start() || starts(LESS) || kind() == OPEN_GROUP {
        return false;
    }
    let mut n = 0;
    if ahead(0) == COLONS {
        n = 1;
    }
    while ahead(n + 1) == COLONS && ahead(n + 2) == NAME {
        n += 2;
    }
    ahead(n + 1) == NOT && ahead(n + 2) >= OPEN && ahead(n + 2) <= OPEN_BRACE && opens(ahead(n + 2))
}

pub fn read_statements(end: usize) -> usize {
    let mut list = 0;
    while !is(end) {
        if take(SEMICOLON) {
            continue;
        }
        let first = P.get();
        let attributes = read_attributes(0);
        let wanted = attributes_allow(attributes);
        let t = P.get();
        let mut one = 0;
        // nothing is written for a macro that is not wanted
        let skim = SKIM.get();
        if !wanted {
            SKIM.set(1);
        }
        if is_word(W_SUPER) && word_ahead(1, W_LET) {
            next();
            one = read_let(t);
            N_D.put(one, SUPER_LET);
        } else if is_word(W_LET) {
            one = read_let(t);
        } else if is_item_start() {
            SKIM.set(skim);
            if !wanted {
                skip_item();
                continue;
            }
            if OWN_MODULE.get() == 0 {
                block_module();
            }
            P.set(first);
            let macros = MACROS.get();
            let definitions = DEFINITIONS.get();
            read_item(HERE.get(), 0);
            let mut of_macro = 0;
            if MACROS.get() != macros {
                of_macro = last_macro();
            } else if definitions < DEFINITIONS.get() && definition(definitions) == MACRO {
                of_macro = definitions;
            }
            if of_macro != 0 {
                let place = new_node(S_MACRO, of_macro, 0, 0, t);
                list = join(list, place);
            }
            continue;
        } else {
            if is_macro_statement() {
                let more = statement_macro();
                if GOES_ON.get() == 0 {
                    SKIM.set(skim);
                    if wanted {
                        list = join(list, more);
                    }
                    continue;
                }
                one = GOES_ON.get();
            } else {
                one = statement_expression();
            }
            if take(SEMICOLON) {
                one = new_node(S_DONE, one, 0, 0, t);
            } else {
                if !is(end) && !is_block(one) {
                    wrong(b"; expected");
                }
                one = new_node(S_VALUE, one, 0, 0, t);
            }
        }
        SKIM.set(skim);
        if wanted {
            list = join(list, one);
        }
    }
    next();
    list
}
