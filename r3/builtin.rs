// The macros that a compiler has to know, and derive. All of them write tokens
use crate::*;

fn attribute_of_macro(d: usize) -> usize {
    let t = attribute(d, b"rustc_builtin_macro");
    if t != 0 && K_KIND.at(t) as usize == OPEN {
        return K_VALUE.at(t + 1);
    }
    let text = attribute_text(d, b"rustc_builtin_macro");
    if text != 0 {
        return text;
    }
    D_NAME.at(d)
}

fn give(kind: usize, value: usize) {
    new_token(kind, value, 0, MESSAGE_PLACE.get());
}

// A macro among the arguments of one of these is used first. Appends the text of the literal at P to the present name
fn append_literal() {
    if is(OPEN_GROUP) {
        next();
        append_literal();
        expect(CLOSE_GROUP);
        return;
    }
    let k = kind();
    if k == TEXT {
        name_name(value());
        next();
    } else if k == REAL {
        let v = value();
        let mut length = NAME_LENGTH.at(v);
        if ends_with(v, b"f32") || ends_with(v, b"f64") {
            length -= 3;
        }
        for i in 0..length {
            name_byte(NAME_BYTES.at(NAME_START.at(v) + i));
        }
        next();
    } else if k == INTEGER {
        let l = value();
        name_number(L_LOW.at(l));
        next();
    } else if k == CHARACTER {
        name_character(value());
        next();
    } else if k == SUB {
        name_byte(b'-');
        next();
        append_literal();
    } else if is_word(W_TRUE) {
        name_text(b"true");
        next();
    } else if is_word(W_FALSE) {
        name_text(b"false");
        next();
    } else {
        // the name under construction has to wait
        let part = name_done();
        let text = macro_text();
        name_name(part);
        name_name(text);
    }
}

fn macro_text() -> usize {
    if !is_path_start() {
        wrong(b"literal expected");
    }
    let path = read_path(true);
    expect(NOT);
    let open = P.get();
    let after = behind(open);
    P.set(expand(path, open));
    append_literal();
    let text = name_done();
    P.set(after);
    text
}

// The text given as the argument at P
fn text_argument() -> usize {
    append_literal();
    name_done()
}

fn concat(close: usize) -> usize {
    let mut text = W_NOTHING;
    while P.get() < close {
        name_name(text);
        append_literal();
        text = name_done();
        if P.get() < close {
            expect(COMMA);
        }
    }
    text
}

fn hex_digit(d: usize) -> u8 {
    b"0123456789abcdef"[d]
}

fn name_escaped(c: usize, quote: u8) {
    if c == quote as usize || c == 92 {
        name_byte(92);
        name_byte(c as u8);
    } else if c == 10 {
        name_text(b"\\n");
    } else if c == 13 {
        name_text(b"\\r");
    } else if c == 9 {
        name_text(b"\\t");
    } else if c == 0 {
        name_text(b"\\0");
    } else {
        name_byte(c as u8);
    }
}

// The text of a token as in the program
pub fn append_token(t: usize) {
    let k = K_KIND.at(t) as usize;
    let v = K_VALUE.at(t);
    if k == TEXT || k == BYTE_TEXT {
        if k == BYTE_TEXT {
            name_byte(b'b');
        }
        name_byte(b'"');
        for i in 0..NAME_LENGTH.at(v) {
            let c = NAME_BYTES.at(NAME_START.at(v) + i) as usize;
            if k == BYTE_TEXT && (c >= 128 || c < 32) {
                name_text(b"\\x");
                name_byte(hex_digit(c / 16));
                name_byte(hex_digit(c % 16));
            } else {
                name_escaped(c, b'"');
            }
        }
        name_byte(b'"');
    } else if k == CHARACTER || k == BYTE {
        if k == BYTE {
            name_byte(b'b');
        }
        name_byte(b'\'');
        if v < 128 {
            name_escaped(v, b'\'');
        } else {
            name_character(v);
        }
        name_byte(b'\'');
    } else if k == INTEGER {
        name_name(L_TEXT.at(v));
    } else if k == DOLLAR_CRATE {
        name_text(b"$crate");
    } else if k == NAME || k == LIFETIME || k == REAL {
        name_name(v);
    } else if k != OPEN_GROUP && k != CLOSE_GROUP {
        append_kind(k);
    }
}

// Spaces as rustc writes them in most cases
fn needs_space(a: usize, b: usize) -> bool {
    let x = K_KIND.at(a) as usize;
    let y = K_KIND.at(b) as usize;
    if y == COMMA || y == SEMICOLON || y == DOT || y == CLOSE || y == CLOSE_SQUARE || y == QUESTION || y == COLONS || x == COLONS || x == DOT || x == OPEN || x == OPEN_SQUARE {
        return false;
    }
    if y == OPEN || y == OPEN_SQUARE || y == NOT {
        return !(x == NAME && K_VALUE.at(a) > LAST_WORD || x == CLOSE || x == CLOSE_SQUARE || x == NOT || x == NAME && K_VALUE.at(a) == W_SELF);
    }
    if x == AND || x == NOT || x == DOLLAR || x == HASH {
        return false;
    }
    if y == COLON {
        return false;
    }
    true
}

fn stringify(first: usize, close: usize) -> usize {
    let mut before = 0;
    for t in first..close {
        let k = K_KIND.at(t) as usize;
        if k == OPEN_GROUP || k == CLOSE_GROUP {
            continue;
        }
        if before != 0 && needs_space(before, t) {
            name_byte(32);
        }
        append_token(t);
        before = t;
    }
    name_done()
}

fn append_module(module: usize) {
    let m = real_module(module);
    if D_PARENT.at(m) != 0 {
        append_module(D_PARENT.at(m));
        name_text(b"::");
    }
    name_name(D_NAME.at(m));
}

pub fn finish_tokens(start: usize) -> usize {
    give(END, 0);
    pair_brackets(start);
    start
}

fn fails(text: usize) -> ! {
    say(b"compile_error: ");
    say_name(text);
    say(b"\n");
    fail(b"the program demands this error")
}

// cfg_select! { condition => tokens }: those of the first condition that holds
fn select(open: usize, call: usize) -> usize {
    let mut t = open + 1;
    while t < K_VALUE.at(open) {
        let mut wanted = true;
        if K_KIND.at(t) as usize == NAME && K_VALUE.at(t) == W_UNDERSCORE {
            t += 1;
        } else {
            wanted = condition_holds(t);
            t = behind_condition();
        }
        t += 1; // =>
        let first = t;
        if K_KIND.at(t) as usize == OPEN_BRACE {
            t = K_VALUE.at(t) + 1;
        } else {
            P.set(t);
            skip_expression();
            t = P.get();
        }
        if wanted {
            let start = TOKENS.get();
            if K_KIND.at(first) as usize == OPEN_BRACE {
                emit_copy(first + 1, t - 1);
            } else {
                emit_copy(first, t);
            }
            return finish_tokens(start);
        }
        if K_KIND.at(t) as usize == COMMA {
            t += 1;
        }
    }
    fail_at(call, b"no condition holds")
}

pub fn expand_builtin(d: usize, open: usize, context: usize, call: usize) -> usize {
    let name = attribute_of_macro(d);
    let close = K_VALUE.at(open);
    P.set(open + 1);
    SPLIT.set(0);
    if is_name(name, b"format_args") || is_name(name, b"format_args_nl") || is_name(name, b"const_format_args") {
        return format(close, is_name(name, b"format_args_nl"), context);
    }
    if is_name(name, b"cfg_select") {
        return select(open, call);
    }
    if is_name(name, b"include") {
        let file = find_file(join_folder(folder_of(F_NAME.at(file_at(place_of(call)))), text_argument()));
        if file == 0 {
            fail(b"included file is missing");
        }
        return read_tokens(F_START.at(file), F_END.at(file));
    }
    let mut kind = TEXT;
    let mut v = 0;
    if is_name(name, b"concat") {
        v = concat(close);
    } else if is_name(name, b"stringify") {
        v = stringify(open + 1, close);
    } else if is_name(name, b"line") || is_name(name, b"column") {
        let mut n = line_at(place_of(call));
        if is_name(name, b"column") {
            n = COLUMN.get();
        }
        name_number(n);
        let text = name_done();
        kind = INTEGER;
        v = new_integer(n, 0, intern(b"u32"), text);
    } else if is_name(name, b"file") {
        v = F_NAME.at(file_at(place_of(call)));
    } else if is_name(name, b"module_path") {
        append_module(HERE.get());
        v = name_done();
    } else if is_name(name, b"compile_error") {
        fails(text_argument());
    } else if is_name(name, b"include_str") || is_name(name, b"include_bytes") {
        let file = find_file(join_folder(folder_of(F_NAME.at(file_at(place_of(call)))), text_argument()));
        if file == 0 {
            fail(b"included file is missing");
        }
        for i in F_START.at(file)..F_END.at(file) {
            name_byte(SOURCE.at(i));
        }
        v = name_done();
        if is_name(name, b"include_bytes") {
            kind = BYTE_TEXT;
        }
    } else if is_name(name, b"env") || is_name(name, b"option_env") {
        let variable = text_argument();
        let x = setting(CRATE.get(), b'v', variable);
        if is_name(name, b"option_env") {
            let start = TOKENS.get();
            if x == 0 {
                emit(b"_core::option::Option::None::<&'static str>", context);
            } else {
                emit(b"_core::option::Option::Some(", context);
                give(TEXT, setting_value(x));
                give(CLOSE, 0);
            }
            return finish_tokens(start);
        }
        if x == 0 {
            fail_name(b"unknown variable of env!", variable);
        }
        v = setting_value(x);
    } else if is_name(name, b"concat_idents") {
        kind = NAME;
        for t in open + 1..close {
            if K_KIND.at(t) as usize == NAME {
                name_name(K_VALUE.at(t));
            }
        }
        v = name_done();
    } else if is_name(name, b"cfg") {
        kind = NAME;
        v = W_FALSE;
        if condition_holds(open + 1) {
            v = W_TRUE;
        }
    } else {
        return expand_code(name, open, context);
    }
    let start = TOKENS.get();
    give(kind, v);
    finish_tokens(start)
}

fn expand_code(name: usize, open: usize, context: usize) -> usize {
    let close = K_VALUE.at(open);
    if is_name(name, b"assert") {
        let nodes = NODES.get();
        let skim = SKIM.get();
        SKIM.set(1);
        expression();
        SKIM.set(skim);
        NODES.set(nodes);
        let end = P.get();
        let start = TOKENS.get();
        emit(b"if !", context);
        give(OPEN_GROUP, 0);
        K_CONTEXT.put(TOKENS.get() - 1, EXPRESSION_GROUP);
        emit_copy(open + 1, end);
        give(CLOSE_GROUP, 0);
        if is(COMMA) {
            next();
        }
        if P.get() == close {
            emit(b"{ _core::panicking::panic(", context);
            name_text(b"assertion failed: ");
            let head = name_done();
            let text = stringify(open + 1, end);
            name_name(head);
            name_name(text);
            give(TEXT, name_done());
            emit(b") }", context);
        } else {
            let mut std = STD.get();
            if C_NO_CORE.at(CRATE.get()) != 0 || std == 0 {
                std = CORE.get();
            }
            emit(b"{ ", context);
            give(DOLLAR_CRATE, std);
            emit(b"::panic!(", context);
            emit_copy(P.get(), close);
            emit(b") }", context);
        }
        return finish_tokens(start);
    }
    if is_name(name, b"core_panic") || is_name(name, b"std_panic") {
        let mut from = CORE.get();
        if is_name(name, b"std_panic") {
            from = STD.get();
        }
        let start = TOKENS.get();
        give(DOLLAR_CRATE, from);
        if EDITION.get() >= 2021 {
            emit(b"::panic::panic_2021!(", context);
        } else {
            emit(b"::panic::panic_2015!(", context);
        }
        emit_copy(open + 1, close);
        emit(b")", context);
        return finish_tokens(start);
    }
    if is_name(name, b"iter") {
        // iter!(|a| { ... yield v; ... }) is a closure that gives an iterator
        let mut body = open + 2;
        if K_KIND.at(open + 1) as usize == OR {
            while K_KIND.at(body) as usize != OR {
                body = behind(body);
            }
            body += 1;
        }
        let start = TOKENS.get();
        emit_copy(open + 1, body);
        emit(b"_core::iter::from_coroutine(move || ", context);
        emit_copy(body, close);
        emit(b")", context);
        return finish_tokens(start);
    }
    if is_name(name, b"unreachable") {
        let start = TOKENS.get();
        if EDITION.get() >= 2021 {
            emit(b"_core::panic::unreachable_2021!(", context);
        } else {
            emit(b"_core::panic::unreachable_2015!(", context);
        }
        emit_copy(open + 1, close);
        emit(b")", context);
        return finish_tokens(start);
    }
    if is_name(name, b"asm") || is_name(name, b"llvm_asm") {
        return without_assembly(open, close, context);
    }
    if is_name(name, b"global_asm") || is_name(name, b"trace_macros") || is_name(name, b"log_syntax") {
        return finish_tokens(TOKENS.get());
    }
    fail_name(b"this macro of the compiler is not supported", name)
}

// Assembly is not supported. An empty text needs nothing, and cpuid tells that the processor has no
// extensions: all its results are 0. Everything else stops the program
fn without_assembly(open: usize, close: usize, context: usize) -> usize {
    let start = TOKENS.get();
    if K_KIND.at(open + 1) as usize == TEXT && NAME_LENGTH.at(K_VALUE.at(open + 1)) == 0 {
        return finish_tokens(start);
    }
    let mut is_cpuid = false;
    for t in open + 1..close {
        is_cpuid = is_cpuid || K_KIND.at(t) as usize == TEXT && is_name(K_VALUE.at(t), b"cpuid");
    }
    if !is_cpuid {
        emit(b"_core::intrinsics::abort()", context);
        return finish_tokens(start);
    }
    // the results are the names behind lateout(...) and =>
    let mut t = open + 1;
    while t < close {
        if K_KIND.at(t) as usize == FAT_ARROW || K_KIND.at(t) as usize == NAME && is_name(K_VALUE.at(t), b"lateout") {
            if K_KIND.at(t) as usize == NAME {
                t = K_VALUE.at(t + 1);
            }
            emit_copy(t + 1, t + 2);
            emit(b"= 0;", context);
        }
        t += 1;
    }
    finish_tokens(start)
}

// ------ format_args

const MAX_FORMAT_ARGUMENTS: usize = 2000;
static G_START: Table<MAX_FORMAT_ARGUMENTS> = Table::new(); // arguments of the call
static G_END: Table<MAX_FORMAT_ARGUMENTS> = Table::new();
static G_NAME: Table<MAX_FORMAT_ARGUMENTS> = Table::new();
static GIVEN: Number = Number::new();
static U_ARGUMENT: Table<MAX_FORMAT_ARGUMENTS> = Table::new(); // argument and way of writing: each pair once
static U_TRAIT: Table<MAX_FORMAT_ARGUMENTS> = Table::new();
static USES: Number = Number::new();
static H_USE: Table<MAX_FORMAT_ARGUMENTS> = Table::new(); // { } in the text
static H_FILL: Table<MAX_FORMAT_ARGUMENTS> = Table::new();
static H_ALIGN: Table<MAX_FORMAT_ARGUMENTS> = Table::new();
static H_FLAGS: Table<MAX_FORMAT_ARGUMENTS> = Table::new();
static H_PRECISION: Table<MAX_FORMAT_ARGUMENTS> = Table::new(); // 0 none, 1 + 2 * number, 2 + 2 * use
static H_WIDTH: Table<MAX_FORMAT_ARGUMENTS> = Table::new();
static HOLES: Number = Number::new();
static W_AT: Number = Number::new(); // in the text
static W_STOP: Number = Number::new();
static POSITION: Number = Number::new();

fn mark() -> u8 {
    if W_AT.get() < W_STOP.get() {
        return NAME_BYTES.at(W_AT.get());
    }
    0
}

fn mark_behind() -> u8 {
    if W_AT.get() + 1 < W_STOP.get() {
        return NAME_BYTES.at(W_AT.get() + 1);
    }
    0
}

fn is_name_byte(c: u8) -> bool {
    c >= b'a' && c <= b'z' || c >= b'A' && c <= b'Z' || c == b'_' || c >= b'0' && c <= b'9' || c >= 128
}

fn read_count() -> usize {
    let mut n = 0;
    while mark() >= b'0' && mark() <= b'9' {
        n = n * 10 + mark() as usize - 48;
        W_AT.next();
    }
    n
}

fn new_format_use(argument: usize, how: usize) -> usize {
    for i in 0..USES.get() {
        if U_ARGUMENT.at(i) == argument && U_TRAIT.at(i) == how {
            return i;
        }
    }
    let u = USES.next();
    U_ARGUMENT.put(u, argument);
    U_TRAIT.put(u, how);
    u
}

fn argument_named(name: usize, context: usize) -> usize {
    for i in 0..GIVEN.get() {
        if plain_name(G_NAME.at(i)) == name {
            return i;
        }
    }
    // a variable of the program
    let i = GIVEN.next();
    let t = new_token(NAME, name, context, MESSAGE_PLACE.get());
    G_START.put(i, t);
    G_END.put(i, t + 1);
    G_NAME.put(i, name);
    i
}

fn read_word_name() -> usize {
    while is_name_byte(mark()) {
        name_byte(mark());
        W_AT.next();
    }
    name_done()
}

const AS_COUNT: usize = 1000;

// 5, 5$, name$ behind : or . Returns 0 none, 1 + 2 * number, 2 + 2 * use
fn read_size(context: usize) -> usize {
    let c = mark();
    if c >= b'0' && c <= b'9' {
        let n = read_count();
        if mark() == b'$' {
            W_AT.next();
            return 2 + 2 * new_format_use(n, AS_COUNT);
        }
        return 1 + 2 * n;
    }
    if is_name_byte(c) {
        let mut i = W_AT.get();
        while i < W_STOP.get() && is_name_byte(NAME_BYTES.at(i)) {
            i += 1;
        }
        if i < W_STOP.get() && NAME_BYTES.at(i) == b'$' {
            let name = read_word_name();
            W_AT.next();
            return 2 + 2 * new_format_use(argument_named(name, context), AS_COUNT);
        }
    }
    0
}

fn format_align(c: u8) -> usize {
    if c == b'<' {
        return 1;
    }
    if c == b'>' {
        return 2;
    }
    if c == b'^' {
        return 3;
    }
    0
}

fn character_length(c: u8) -> usize {
    if c >= 240 {
        return 4;
    }
    if c >= 224 {
        return 3;
    }
    if c >= 192 {
        return 2;
    }
    1
}

// { ... } behind the opening brace
fn read_hole(context: usize) {
    let h = HOLES.next();
    limit(h, MAX_FORMAT_ARGUMENTS);
    let mut argument = MAX_FORMAT_ARGUMENTS;
    let c = mark();
    if c >= b'0' && c <= b'9' {
        argument = read_count();
    } else if is_name_byte(c) {
        argument = argument_named(read_word_name(), context);
    }
    H_FILL.put(h, 32);
    H_ALIGN.put(h, 0);
    H_FLAGS.put(h, 0);
    H_PRECISION.put(h, 0);
    H_WIDTH.put(h, 0);
    let mut how = 0;
    if mark() == b':' {
        W_AT.next();
        let length = character_length(mark());
        if W_AT.get() + length < W_STOP.get() && format_align(NAME_BYTES.at(W_AT.get() + length)) != 0 {
            let mut fill = mark() as usize;
            if length > 1 {
                fill = fill % (128 >> length);
                for i in 1..length {
                    fill = fill * 64 + NAME_BYTES.at(W_AT.get() + i) as usize % 64;
                }
            }
            H_FILL.put(h, fill);
            W_AT.set(W_AT.get() + length);
        }
        if format_align(mark()) != 0 {
            H_ALIGN.put(h, format_align(mark()));
            W_AT.next();
        }
        let mut flags = 0;
        if mark() == b'+' {
            flags += 1;
            W_AT.next();
        } else if mark() == b'-' {
            flags += 2;
            W_AT.next();
        }
        if mark() == b'#' {
            flags += 4;
            W_AT.next();
        }
        if mark() == b'0' && mark_behind() != b'$' {
            flags += 8;
            W_AT.next();
        }
        H_WIDTH.put(h, read_size(context));
        if mark() == b'.' {
            W_AT.next();
            if mark() == b'*' {
                W_AT.next();
                H_PRECISION.put(h, 2 + 2 * new_format_use(POSITION.next(), AS_COUNT));
            } else {
                H_PRECISION.put(h, read_size(context));
            }
        }
        if mark_behind() == b'?' && (mark() == b'x' || mark() == b'X') {
            if mark() == b'x' {
                flags += 16;
            } else {
                flags += 32;
            }
            W_AT.next();
        }
        H_FLAGS.put(h, flags);
        if mark() != b'}' {
            how = mark() as usize;
            W_AT.next();
        }
    }
    while mark() == 32 {
        W_AT.next();
    }
    if mark() != b'}' {
        fail(b"} expected in the format");
    }
    W_AT.next();
    if argument == MAX_FORMAT_ARGUMENTS {
        argument = POSITION.next();
    }
    H_USE.put(h, new_format_use(argument, how));
}

fn emit_way(how: usize, context: usize) {
    if how == 0 {
        emit(b"Display", context);
    } else if how == b'?' as usize {
        emit(b"Debug", context);
    } else if how == b'x' as usize {
        emit(b"LowerHex", context);
    } else if how == b'X' as usize {
        emit(b"UpperHex", context);
    } else if how == b'o' as usize {
        emit(b"Octal", context);
    } else if how == b'b' as usize {
        emit(b"Binary", context);
    } else if how == b'e' as usize {
        emit(b"LowerExp", context);
    } else if how == b'E' as usize {
        emit(b"UpperExp", context);
    } else if how == b'p' as usize {
        emit(b"Pointer", context);
    } else {
        fail(b"unknown letter in the format");
    }
}

fn emit_size(size: usize, context: usize) {
    if size == 0 {
        emit(b"_core::fmt::rt::v1::Count::Implied", context);
    } else {
        if size % 2 == 1 {
            emit(b"_core::fmt::rt::v1::Count::Is(", context);
        } else {
            emit(b"_core::fmt::rt::v1::Count::Param(", context);
        }
        emit_integer((size - 1) / 2);
        emit(b")", context);
    }
}

fn read_given(close: usize) {
    GIVEN.set(0);
    let nodes = NODES.get();
    while P.get() < close {
        let i = GIVEN.next();
        limit(i, MAX_FORMAT_ARGUMENTS);
        G_NAME.put(i, 0);
        if kind() == NAME && ahead(1) == ASSIGN {
            G_NAME.put(i, value());
            next();
            next();
        }
        G_START.put(i, P.get());
        let skim = SKIM.get();
        SKIM.set(1);
        expression();
        SKIM.set(skim);
        G_END.put(i, P.get());
        if P.get() < close {
            expect(COMMA);
        }
    }
    NODES.set(nodes);
}

fn format(close: usize, line: bool, context: usize) -> usize {
    let name_context = K_CONTEXT.at(P.get());
    let mut text = text_argument();
    if line {
        name_name(text);
        name_byte(10);
        text = name_done();
    }
    if P.get() < close {
        expect(COMMA);
    }
    read_given(close);
    USES.set(0);
    HOLES.set(0);
    POSITION.set(0);
    W_AT.set(NAME_START.at(text));
    W_STOP.set(W_AT.get() + NAME_LENGTH.at(text));
    // pieces of text first, since names of arguments write tokens too
    let pieces = NODES.get();
    let mut list = 0;
    let mut plain = true;
    while W_AT.get() < W_STOP.get() {
        let c = mark();
        W_AT.next();
        if (c == b'{' || c == b'}') && mark() == c {
            name_byte(c);
            W_AT.next();
        } else if c == b'{' {
            let piece = name_done();
            let hole = HOLES.get();
            read_hole(name_context);
            list = join(list, new_node(LAST_PIECE, piece, 0, 0, 0));
            if H_USE.at(hole) != hole || H_FILL.at(hole) != 32 || H_ALIGN.at(hole) != 0 || H_FLAGS.at(hole) != 0 || H_PRECISION.at(hole) != 0 || H_WIDTH.at(hole) != 0 {
                plain = false;
            }
        } else {
            name_byte(c);
        }
    }
    let last = name_done();
    if last != W_NOTHING {
        list = join(list, new_node(LAST_PIECE, last, 0, 0, 0));
    }
    let start = TOKENS.get();
    if C_EDITION.at(CORE.get()) == 2024 {
        write_format(list, context);
        NODES.set(pieces);
        return finish_tokens(start);
    }
    if plain {
        emit(b"_core::fmt::Arguments::new_v1(&[", context);
    } else {
        emit(b"_core::fmt::Arguments::new_v1_formatted(&[", context);
    }
    while list != 0 {
        give(TEXT, N_A.at(list));
        give(COMMA, 0);
        list = N_NEXT.at(list);
    }
    NODES.set(pieces);
    emit(b"], &match (", context);
    emit_references(context);
    emit(b") { arguments => [", context);
    for i in 0..USES.get() {
        if U_TRAIT.at(i) == AS_COUNT {
            emit(b"_core::fmt::ArgumentV1::from_usize(arguments.", context);
            emit_integer(U_ARGUMENT.at(i));
            emit(b"), ", context);
        } else {
            emit(b"_core::fmt::ArgumentV1::new(arguments.", context);
            emit_integer(U_ARGUMENT.at(i));
            emit(b", _core::fmt::", context);
            emit_way(U_TRAIT.at(i), context);
            emit(b"::fmt), ", context);
        }
        if U_ARGUMENT.at(i) >= GIVEN.get() {
            fail(b"argument of the format is missing");
        }
    }
    emit(b"] }", context);
    if !plain {
        emit(b", &[", context);
        for h in 0..HOLES.get() {
            emit(b"_core::fmt::rt::v1::Argument { position: ", context);
            emit_integer(H_USE.at(h));
            emit(b", format: _core::fmt::rt::v1::FormatSpec { fill: ", context);
            give(CHARACTER, H_FILL.at(h));
            emit(b", align: _core::fmt::rt::v1::Alignment::", context);
            let align = H_ALIGN.at(h);
            if align == 0 {
                emit(b"Unknown", context);
            } else if align == 1 {
                emit(b"Left", context);
            } else if align == 2 {
                emit(b"Right", context);
            } else {
                emit(b"Center", context);
            }
            emit(b", flags: ", context);
            emit_integer(H_FLAGS.at(h));
            emit(b", precision: ", context);
            emit_size(H_PRECISION.at(h), context);
            emit(b", width: ", context);
            emit_size(H_WIDTH.at(h), context);
            emit(b"} }, ", context);
        }
        emit(b"]", context);
    }
    emit(b")", context);
    finish_tokens(start)
}

const LAST_PIECE: usize = 113;

fn name_number_of(n: usize, width: usize) {
    for i in 0..width {
        name_byte((n >> (8 * i)) as u8);
    }
}

// fmt::Arguments holds one text of bytes for the pieces and the { }. How it is written stands in library/core/src/fmt/mod.rs.
// The bytes behind { } are written first, since their own first byte says which ones there are
fn hole_bytes(h: usize, expected: usize) -> usize {
    let mut first = 192;
    let mut flags = H_FILL.at(h) | (H_ALIGN.at(h) + 3) % 4 << 29;
    let given = H_FLAGS.at(h);
    flags |= (given & 15) << 21 | (given >> 4) << 25;
    if H_WIDTH.at(h) != 0 {
        flags |= 1 << 27;
    }
    if H_PRECISION.at(h) != 0 {
        flags |= 1 << 28;
    }
    if flags != 32 + (3 << 29) {
        first += 1;
        name_number_of(flags, 4);
        for i in 0..2 {
            let mut size = H_WIDTH.at(h);
            if i == 1 {
                size = H_PRECISION.at(h);
            }
            if size > 1 {
                first += 2 << i;
                if size % 2 == 0 {
                    first += 16 << i;
                }
                name_number_of((size - 1) / 2, 2);
            }
        }
    }
    if H_USE.at(h) != expected {
        first += 8;
        name_number_of(H_USE.at(h), 2);
    }
    let rest = name_done();
    name_byte(first as u8);
    name_name(rest);
    name_done()
}

fn write_format(pieces: usize, context: usize) {
    if HOLES.get() == 0 {
        let mut text = W_NOTHING;
        if pieces != 0 {
            text = N_A.at(pieces);
        }
        emit(b"_core::fmt::Arguments::from_str(", context);
        give(TEXT, text);
        emit(b")", context);
        return;
    }
    let mut code = W_NOTHING;
    let mut list = pieces;
    let mut h = 0;
    while list != 0 || h < HOLES.get() {
        let mut hole = W_NOTHING;
        if h < HOLES.get() {
            let mut expected = 0;
            if h > 0 {
                expected = H_USE.at(h - 1) + 1;
            }
            hole = hole_bytes(h, expected);
        }
        name_name(code);
        if list != 0 {
            let piece = N_A.at(list);
            let length = NAME_LENGTH.at(piece);
            if length > 65535 {
                fail(b"text of the format is too long");
            }
            if length > 127 {
                name_byte(128);
                name_number_of(length, 2);
            } else if length > 0 {
                name_byte(length as u8);
            }
            name_name(piece);
            list = N_NEXT.at(list);
        }
        name_name(hole);
        code = name_done();
        h += 1;
    }
    name_name(code);
    name_byte(0);
    code = name_done();
    // the values live as long as those of the expression around the macro, or as the variable that gets it
    emit(b"{ super let arguments = (", context);
    emit_references(context);
    emit(b"); super let list = [", context);
    for i in 0..USES.get() {
        emit(b"_core::fmt::rt::Argument::", context);
        emit_new_argument(U_TRAIT.at(i), context);
        emit(b"(arguments.", context);
        emit_integer(U_ARGUMENT.at(i));
        emit(b"), ", context);
        if U_ARGUMENT.at(i) >= GIVEN.get() {
            fail(b"argument of the format is missing");
        }
    }
    emit(b"]; _core::fmt::Arguments::new(", context);
    give(BYTE_TEXT, code);
    emit(b", &list) }", context);
}

fn emit_new_argument(how: usize, context: usize) {
    if how == AS_COUNT {
        emit(b"from_usize", context);
    } else if how == 0 {
        emit(b"new_display", context);
    } else if how == b'?' as usize {
        emit(b"new_debug", context);
    } else if how == b'x' as usize {
        emit(b"new_lower_hex", context);
    } else if how == b'X' as usize {
        emit(b"new_upper_hex", context);
    } else if how == b'o' as usize {
        emit(b"new_octal", context);
    } else if how == b'b' as usize {
        emit(b"new_binary", context);
    } else if how == b'e' as usize {
        emit(b"new_lower_exp", context);
    } else if how == b'E' as usize {
        emit(b"new_upper_exp", context);
    } else if how == b'p' as usize {
        emit(b"new_pointer", context);
    } else {
        fail(b"unknown letter in the format");
    }
}

// &(a), &(b), ...
fn emit_references(context: usize) {
    for i in 0..GIVEN.get() {
        emit(b"&", context);
        give(OPEN_GROUP, 0);
        K_CONTEXT.put(TOKENS.get() - 1, EXPRESSION_GROUP);
        emit_copy(G_START.at(i), G_END.at(i));
        emit_group_end();
    }
}

fn emit_group_end() {
    give(CLOSE_GROUP, 0);
    give(COMMA, 0);
}

// ------ derive

// Pattern of a struct or variant: { a: a0, b: a1 }
fn emit_fields(d: usize, letter: &[u8]) {
    emit(b"{", 0);
    let mut f = D_FIRST.at(d);
    let mut i = 0;
    while f != 0 {
        emit_field_name(f);
        emit(b": ", 0);
        emit_variable(letter, i);
        emit(b",", 0);
        i += 1;
        f = D_NEXT.at(f);
    }
    emit(b"}", 0);
}

fn emit_variable(letter: &[u8], i: usize) {
    name_text(letter);
    name_number(i);
    emit_name(name_done(), 0);
}

fn emit_field_name(f: usize) {
    let t = D_TOKEN.at(f);
    if D_OTHER.at(D_PARENT.at(f)) == TUPLE_FORM {
        emit_integer(D_INDEX.at(f));
    } else {
        emit_name(K_VALUE.at(t), 0);
    }
}

fn emit_case(d: usize) {
    emit(b"Self", 0);
    if definition(d) == VARIANT {
        emit(b"::", 0);
        emit_name(D_NAME.at(d), 0);
    }
}

fn first_case(d: usize) -> usize {
    if definition(d) == ENUM {
        return D_FIRST.at(d);
    }
    d
}

fn next_case(d: usize) -> usize {
    if definition(d) == VARIANT {
        return D_NEXT.at(d);
    }
    0
}

fn has_word(d: usize, name: &[u8], word: &[u8]) -> bool {
    attribute_word(d, name, word) != 0
}

fn derive_clone(d: usize) {
    emit(b"{ #[inline] fn clone(&self) -> Self { ", 0);
    let generics = N_A.at(D_GENERICS.at(d));
    if definition(d) == UNION || has_word(d, b"derive", b"Copy") && generics == 0 {
        emit(b"*self", 0);
    } else if first_case(d) == 0 {
        emit(b"match *self {}", 0);
    } else {
        let packed = has_word(d, b"repr", b"packed");
        if packed {
            emit(b"match *self {", 0);
        } else {
            emit(b"match self {", 0);
        }
        let mut c = first_case(d);
        while c != 0 {
            emit_case(c);
            emit_fields(c, b"a");
            emit(b" => ", 0);
            emit_case(c);
            emit(b"{", 0);
            let mut f = D_FIRST.at(c);
            let mut i = 0;
            while f != 0 {
                emit_field_name(f);
                if packed {
                    emit(b": _core::clone::Clone::clone(&", 0);
                } else {
                    emit(b": _core::clone::Clone::clone(", 0);
                }
                emit_variable(b"a", i);
                emit(b"),", 0);
                i += 1;
                f = D_NEXT.at(f);
            }
            emit(b"},", 0);
            c = next_case(c);
        }
        emit(b"}", 0);
    }
    emit(b"} }", 0);
}

fn derive_debug(d: usize) {
    emit(b"{ fn fmt(&self, f: &mut _core::fmt::Formatter<'_>) -> _core::fmt::Result { ", 0);
    if first_case(d) == 0 {
        emit(b"match *self {}", 0);
    } else {
        if has_word(d, b"repr", b"packed") {
            emit(b"match *self {", 0);
        } else {
            emit(b"match self {", 0);
        }
        let mut c = first_case(d);
        while c != 0 {
            emit_case(c);
            emit_fields(c, b"a");
            let form = D_OTHER.at(c);
            if form == UNIT_FORM {
                emit(b"=> _core::fmt::Formatter::write_str(f, ", 0);
            } else if form == TUPLE_FORM {
                emit(b"=> { let mut b = _core::fmt::Formatter::debug_tuple(f, ", 0);
            } else {
                emit(b"=> { let mut b = _core::fmt::Formatter::debug_struct(f, ", 0);
            }
            give(TEXT, plain_name(D_NAME.at(c)));
            emit(b")", 0);
            let mut f = D_FIRST.at(c);
            let mut i = 0;
            while f != 0 {
                if form == NAMED_FORM {
                    emit(b"; _core::fmt::DebugStruct::field(&mut b, ", 0);
                    give(TEXT, plain_name(D_NAME.at(f)));
                    give(COMMA, 0);
                } else {
                    emit(b"; _core::fmt::DebugTuple::field(&mut b, ", 0);
                }
                emit(b"&", 0);
                emit_variable(b"a", i);
                emit(b")", 0);
                i += 1;
                f = D_NEXT.at(f);
            }
            if form == NAMED_FORM {
                emit(b"; _core::fmt::DebugStruct::finish(&mut b) }", 0);
            } else if form == TUPLE_FORM {
                emit(b"; _core::fmt::DebugTuple::finish(&mut b) }", 0);
            }
            emit(b",", 0);
            c = next_case(c);
        }
        emit(b"}", 0);
    }
    emit(b"} }", 0);
}

pub fn plain_name(name: usize) -> usize {
    if starts_with(name, b"r#") {
        for i in 2..NAME_LENGTH.at(name) {
            name_byte(NAME_BYTES.at(NAME_START.at(name) + i));
        }
        return name_done();
    }
    name
}

// match (self, other) { (A { a0 }, A { b0 }) => ..., with the comparison of the fields. way: 0 ==, 1 partial_cmp, 2 cmp
fn emit_pairs(d: usize, way: usize) {
    let packed = has_word(d, b"repr", b"packed"); // its fields come as values
    if packed {
        emit(b"match (*self, *other) {", 0);
    } else {
        emit(b"match (self, other) {", 0);
    }
    let mut c = first_case(d);
    while c != 0 {
        let mut f = D_FIRST.at(c);
        if f != 0 || definition(d) != ENUM {
            emit(b"(", 0);
            emit_case(c);
            emit_fields(c, b"a");
            emit(b",", 0);
            emit_case(c);
            emit_fields(c, b"b");
            emit(b") => {", 0);
            let mut i = 0;
            if way == 0 {
                emit(b"true ", 0);
            }
            while f != 0 {
                if way == 0 && packed {
                    emit(b"&& ", 0);
                    emit_variable(b"a", i);
                    emit(b" == ", 0);
                    emit_variable(b"b", i);
                } else if way == 0 {
                    emit(b"&& *", 0);
                    emit_variable(b"a", i);
                    emit(b" == *", 0);
                    emit_variable(b"b", i);
                } else {
                    if way == 1 {
                        emit(b"match _core::cmp::PartialOrd::partial_cmp(", 0);
                    } else {
                        emit(b"match _core::cmp::Ord::cmp(", 0);
                    }
                    if packed {
                        emit(b"&", 0);
                    }
                    emit_variable(b"a", i);
                    emit(b",", 0);
                    if packed {
                        emit(b"&", 0);
                    }
                    emit_variable(b"b", i);
                    if way == 1 {
                        emit(b") { _core::option::Option::Some(_core::cmp::Ordering::Equal) => {} result => return result, }", 0);
                    } else {
                        emit(b") { _core::cmp::Ordering::Equal => {} result => return result, }", 0);
                    }
                }
                i += 1;
                f = D_NEXT.at(f);
            }
            if way != 0 {
                emit_equal(way);
            }
            emit(b"}", 0);
        }
        c = next_case(c);
    }
    if definition(d) == ENUM {
        emit(b"_ => ", 0);
        if way == 0 {
            emit(b"true", 0);
        } else {
            emit_equal(way);
        }
    }
    emit(b"}", 0);
}

fn emit_equal(way: usize) {
    if way == 1 {
        emit(b"_core::option::Option::Some(_core::cmp::Ordering::Equal)", 0);
    } else {
        emit(b"_core::cmp::Ordering::Equal", 0);
    }
}

fn derive_comparison(d: usize, way: usize) {
    if way == 0 {
        emit(b"{ #[inline] fn eq(&self, other: &Self) -> bool { ", 0);
    } else if way == 1 {
        emit(b"{ #[inline] fn partial_cmp(&self, other: &Self) -> _core::option::Option<_core::cmp::Ordering> { ", 0);
    } else {
        emit(b"{ #[inline] fn cmp(&self, other: &Self) -> _core::cmp::Ordering { ", 0);
    }
    if first_case(d) == 0 {
        emit(b"match *self {}", 0);
    } else {
        if definition(d) == ENUM {
            emit(b"let a = _core::intrinsics::discriminant_value(self); let b = _core::intrinsics::discriminant_value(other);", 0);
            if way == 0 {
                emit(b"if a != b { return false; }", 0);
            } else if way == 1 {
                emit(b"if a != b { return _core::cmp::PartialOrd::partial_cmp(&a, &b); }", 0);
            } else {
                emit(b"if a != b { return _core::cmp::Ord::cmp(&a, &b); }", 0);
            }
        }
        emit_pairs(d, way);
    }
    emit(b"} }", 0);
}

fn derive_hash(d: usize) {
    emit(b"{ fn hash<__H: _core::hash::Hasher>(&self, state: &mut __H) { ", 0);
    if first_case(d) == 0 {
        emit(b"match *self {}", 0);
    } else {
        if definition(d) == ENUM && next_case(first_case(d)) != 0 {
            emit(b"_core::hash::Hash::hash(&_core::intrinsics::discriminant_value(self), state);", 0);
        }
        if has_word(d, b"repr", b"packed") {
            emit(b"match *self {", 0);
        } else {
            emit(b"match self {", 0);
        }
        let mut c = first_case(d);
        while c != 0 {
            emit_case(c);
            emit_fields(c, b"a");
            emit(b" => {", 0);
            let mut f = D_FIRST.at(c);
            let mut i = 0;
            while f != 0 {
                emit(b"_core::hash::Hash::hash(", 0);
                if has_word(d, b"repr", b"packed") {
                    emit(b"&", 0);
                }
                emit_variable(b"a", i);
                emit(b", state);", 0);
                i += 1;
                f = D_NEXT.at(f);
            }
            emit(b"}", 0);
            c = next_case(c);
        }
        emit(b"}", 0);
    }
    emit(b"} }", 0);
}

fn derive_default(d: usize) {
    let mut of = d;
    if definition(d) == ENUM {
        of = D_FIRST.at(d);
        while attribute(of, b"default") == 0 {
            of = D_NEXT.at(of);
        }
        emit(b"{ fn default() -> Self { Self::", 0);
        emit_name(D_NAME.at(of), 0);
        emit(b"{", 0);
    } else {
        emit(b"{ fn default() -> Self { Self {", 0);
    }
    let mut f = D_FIRST.at(of);
    let mut rest = false;
    while f != 0 {
        if D_BODY.at(f) != 0 {
            rest = true;
        } else {
            emit_field_name(f);
            emit(b": _core::default::Default::default(),", 0);
        }
        f = D_NEXT.at(f);
    }
    if rest {
        emit(b"..", 0);
    }
    emit(b"} } }", 0);
}

fn path_from(text: &[u8]) -> usize {
    let start = TOKENS.get();
    emit(text, 0);
    finish_tokens(start);
    let at = P.get();
    P.set(start);
    let path = read_path(false);
    P.set(at);
    path
}

// Whether a type is written as T::Item with a parameter T
fn is_projection(of: usize, parameters: usize) -> bool {
    if node(of) != T_PATH || N_B.at(N_A.at(of)) != 0 {
        return false;
    }
    let segment = N_A.at(N_A.at(of));
    let mut p = parameters;
    while p != 0 {
        if K_VALUE.at(N_A.at(p)) == K_VALUE.at(N_A.at(segment)) && N_NEXT.at(segment) != 0 {
            return true;
        }
        p = N_NEXT.at(p);
    }
    false
}

// Conditions T::Item: Trait for all such types in a type
fn projection_conditions(of: usize, parameters: usize, bound_path: usize, before: usize) -> usize {
    let k = node(of);
    let t = N_TOKEN.at(of);
    let mut list = before;
    if is_projection(of, parameters) {
        let one = new_node(A_CONDITION, of, new_node(A_BOUND, bound_path, 0, 0, t), 0, t);
        N_NEXT.put(one, list);
        return one;
    }
    let mut inner = 0;
    if k == T_PATH {
        let mut s = N_A.at(N_A.at(of));
        while s != 0 {
            inner = N_B.at(s);
            while inner != 0 {
                list = projection_conditions(inner, parameters, bound_path, list);
                inner = N_NEXT.at(inner);
            }
            s = N_NEXT.at(s);
        }
    } else if k == T_REFER || k == T_POINTER || k == T_SLICE || k == T_ARRAY {
        list = projection_conditions(N_A.at(of), parameters, bound_path, list);
    } else if k == T_TUPLE {
        inner = N_A.at(of);
        while inner != 0 {
            list = projection_conditions(inner, parameters, bound_path, list);
            inner = N_NEXT.at(inner);
        }
    }
    list
}

static MEMBERS: Number = Number::new(); // first token of the members of an impl

// impl<T: Trait> Trait for Name<T> without its members
fn new_impl(d: usize, of_trait: &[u8]) -> usize {
    let t = D_TOKEN.at(d);
    let generics = D_GENERICS.at(d);
    let path = path_from(of_trait);
    let mut parameters = 0;
    let mut arguments = 0;
    let mut p = N_A.at(generics);
    while p != 0 {
        let name = N_A.at(p);
        let one = new_node(A_PARAMETER, name, N_B.at(p), 0, name);
        N_D.put(one, N_D.at(p));
        if N_D.at(p) == 0 {
            let bound = new_node(A_BOUND, path, 0, 0, name);
            N_NEXT.put(bound, N_B.at(p));
            N_B.put(one, bound);
        }
        parameters = join(parameters, one);
        arguments = join(arguments, new_node(T_PATH, path_of_token(name), 0, 0, name));
        p = N_NEXT.at(p);
    }
    let mut conditions = 0;
    let mut c = first_case(d);
    while c != 0 {
        let mut f = D_FIRST.at(c);
        while f != 0 {
            conditions = projection_conditions(D_NODE.at(f), N_A.at(generics), path, conditions);
            f = D_NEXT.at(f);
        }
        c = next_case(c);
    }
    if conditions == 0 {
        conditions = N_B.at(generics);
    } else {
        join(conditions, N_B.at(generics));
    }
    let i = new_definition(IMPL, 0, D_PARENT.at(d));
    D_MODULE.put(i, HERE.get());
    D_TOKEN.put(i, t);
    D_MACROS.put(i, MACROS.get());
    D_GENERICS.put(i, new_node(A_GENERICS, parameters, conditions, 0, t));
    D_NODE.put(i, path);
    let own = path_of_token(t);
    N_B.put(N_A.at(own), arguments);
    N_C.put(N_A.at(own), 1);
    D_OTHER.put(i, new_node(T_PATH, own, 0, 0, t));
    IMPL_AT.put(IMPLS.next(), i);
    MEMBERS.set(TOKENS.get());
    i
}

fn derive_one(d: usize, name: usize) -> bool {
    let mut i = 0;
    if is_name(name, b"Copy") {
        new_impl(d, b"_core::marker::Copy");
        return true;
    } else if is_name(name, b"Eq") {
        new_impl(d, b"_core::cmp::Eq");
        return true;
    } else if is_name(name, b"ConstParamTy") {
        new_impl(d, b"_core::marker::ConstParamTy_");
        return true;
    } else if is_name(name, b"Clone") {
        i = new_impl(d, b"_core::clone::Clone");
        derive_clone(d);
    } else if is_name(name, b"Debug") {
        i = new_impl(d, b"_core::fmt::Debug");
        derive_debug(d);
    } else if is_name(name, b"PartialEq") {
        i = new_impl(d, b"_core::cmp::PartialEq");
        derive_comparison(d, 0);
    } else if is_name(name, b"PartialOrd") {
        i = new_impl(d, b"_core::cmp::PartialOrd");
        derive_comparison(d, 1);
    } else if is_name(name, b"Ord") {
        i = new_impl(d, b"_core::cmp::Ord");
        derive_comparison(d, 2);
    } else if is_name(name, b"Hash") {
        i = new_impl(d, b"_core::hash::Hash");
        derive_hash(d);
    } else if is_name(name, b"Default") {
        i = new_impl(d, b"_core::default::Default");
        derive_default(d);
    } else {
        return false;
    }
    finish_tokens(MEMBERS.get());
    P.set(MEMBERS.get());
    next();
    while !is(CLOSE_BRACE) {
        read_item(HERE.get(), i);
    }
    true
}

// The traits in #[derive(...)] of a struct, enum or union, whose item begins at the token first and ends at P
pub fn derive(d: usize, first: usize) {
    let at = P.get();
    let mut a = D_ATTRIBUTES.at(d);
    while a != 0 {
        let t = N_A.at(a);
        if K_KIND.at(t) as usize == NAME && (is_name(K_VALUE.at(t), b"derive") || is_name(K_VALUE.at(t), b"derive_const")) {
            let mut i = t + 2;
            while i < K_VALUE.at(t + 1) {
                while K_KIND.at(i + 1) as usize == COLONS || K_KIND.at(i) as usize == COLONS {
                    i += 1;
                }
                if !derive_one(d, K_VALUE.at(i)) {
                    P.set(at);
                    derive_program(d, first, i);
                }
                i += 1;
                if K_KIND.at(i) as usize == COMMA {
                    i += 1;
                }
            }
        }
        a = N_NEXT.at(a);
    }
    P.set(at);
}
