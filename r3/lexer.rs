// Text to tokens
use crate::*;

pub const MAX_TOKENS: usize = 200000000;
const MAX_LITERALS: usize = 20000000;

// Kinds of tokens. The value of a name, a lifetime or a text is a name, of a character its code, of a number its literal,
// of a bracket the place of the other one
pub const END: usize = 0;
pub const NAME: usize = 1;
pub const LIFETIME: usize = 2;
pub const INTEGER: usize = 3;
pub const REAL: usize = 4;
pub const TEXT: usize = 5;
pub const BYTE_TEXT: usize = 6;
pub const C_TEXT: usize = 7; // with the 0 at its end
pub const CHARACTER: usize = 8;
pub const BYTE: usize = 9;
pub const DOLLAR_CRATE: usize = 10; // value: the crate
pub const OPEN: usize = 12; // ( [ { and an invisible one, each followed by its closing one
pub const CLOSE: usize = 13;
pub const OPEN_SQUARE: usize = 14;
pub const CLOSE_SQUARE: usize = 15;
pub const OPEN_BRACE: usize = 16;
pub const CLOSE_BRACE: usize = 17;
pub const OPEN_GROUP: usize = 18;
pub const CLOSE_GROUP: usize = 19;

// Operators in the order of OPERATORS
pub const SHL_ASSIGN: usize = 20;
pub const SHR_ASSIGN: usize = 21;
pub const DOTS3: usize = 22;
pub const DOTS_EQUAL: usize = 23;
pub const COLONS: usize = 24;
pub const ARROW: usize = 25;
pub const FAT_ARROW: usize = 26;
pub const EQUAL: usize = 27;
pub const NOT_EQUAL: usize = 28;
pub const LESS_EQUAL: usize = 29;
pub const GREATER_EQUAL: usize = 30;
pub const AND_AND: usize = 31;
pub const OR_OR: usize = 32;
pub const ADD_ASSIGN: usize = 33;
pub const SUB_ASSIGN: usize = 34;
pub const MUL_ASSIGN: usize = 35;
pub const DIV_ASSIGN: usize = 36;
pub const REM_ASSIGN: usize = 37;
pub const XOR_ASSIGN: usize = 38;
pub const AND_ASSIGN: usize = 39;
pub const OR_ASSIGN: usize = 40;
pub const SHL: usize = 41;
pub const SHR: usize = 42;
pub const DOTS: usize = 43;
pub const ADD: usize = 44;
pub const SUB: usize = 45;
pub const MUL: usize = 46;
pub const DIV: usize = 47;
pub const REM: usize = 48;
pub const XOR: usize = 49;
pub const NOT: usize = 50;
pub const AND: usize = 51;
pub const OR: usize = 52;
pub const ASSIGN: usize = 53;
pub const LESS: usize = 54;
pub const GREATER: usize = 55;
pub const AT_SIGN: usize = 56;
pub const DOT: usize = 57;
pub const COMMA: usize = 58;
pub const SEMICOLON: usize = 59;
pub const COLON: usize = 60;
pub const HASH: usize = 61;
pub const DOLLAR: usize = 62;
pub const QUESTION: usize = 63;
pub const TILDE: usize = 64;
const OPERATORS: &[u8] =
    b"<<= >>= ... ..= :: -> => == != <= >= && || += -= *= /= %= ^= &= |= << >> .. + - * / % ^ ! & | = < > @ . , ; : # $ ? ~ ";
const LAST_OPERATOR: usize = 64;

// Words of the language: names 1 to 43
pub const W_AS: usize = 1;
pub const W_BREAK: usize = 2;
pub const W_CONST: usize = 3;
pub const W_CONTINUE: usize = 4;
pub const W_CRATE: usize = 5;
pub const W_DYN: usize = 6;
pub const W_ELSE: usize = 7;
pub const W_ENUM: usize = 8;
pub const W_EXTERN: usize = 9;
pub const W_FALSE: usize = 10;
pub const W_FN: usize = 11;
pub const W_FOR: usize = 12;
pub const W_IF: usize = 13;
pub const W_IMPL: usize = 14;
pub const W_IN: usize = 15;
pub const W_LET: usize = 16;
pub const W_LOOP: usize = 17;
pub const W_MATCH: usize = 18;
pub const W_MOD: usize = 19;
pub const W_MOVE: usize = 20;
pub const W_MUT: usize = 21;
pub const W_PUB: usize = 22;
pub const W_REF: usize = 23;
pub const W_RETURN: usize = 24;
pub const W_SELF: usize = 25;
pub const W_SELF_TYPE: usize = 26;
pub const W_STATIC: usize = 27;
pub const W_STRUCT: usize = 28;
pub const W_SUPER: usize = 29;
pub const W_TRAIT: usize = 30;
pub const W_TRUE: usize = 31;
pub const W_TYPE: usize = 32;
pub const W_UNSAFE: usize = 33;
pub const W_USE: usize = 34;
pub const W_WHERE: usize = 35;
pub const W_WHILE: usize = 36;
pub const W_ASYNC: usize = 37;
pub const W_AWAIT: usize = 38;
pub const W_BOX: usize = 39;
pub const W_YIELD: usize = 40;
pub const W_MACRO: usize = 41;
pub const W_TRY: usize = 42;
pub const W_UNDERSCORE: usize = 43;
pub const LAST_WORD: usize = 43;
// Names that are no reserved words
pub const W_UNION: usize = 44;
pub const W_DEFAULT: usize = 45;
pub const W_AUTO: usize = 46;
pub const W_MACRO_RULES: usize = 47;
pub const W_RAW: usize = 49;
pub const W_SAFE: usize = 50;
pub const W_GEN: usize = 51; // reserved since 2024
pub const W_BUILTIN: usize = 52;
pub const W_FINAL: usize = 53;
pub const W_NOTHING: usize = 54;
const WORDS: &[u8] = b"as break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self \
static struct super trait true type unsafe use where while async await box yield macro try _ union default auto macro_rules 'static raw safe gen builtin final ";

pub static TOKENS: Number = Number::new();
pub static K_KIND: Bytes<MAX_TOKENS> = Bytes::new();
pub static K_VALUE: Table<MAX_TOKENS> = Table::new();
pub static K_CONTEXT: Table<MAX_TOKENS> = Table::new(); // 0 or the use of a macro that wrote it, of an invisible bracket what it holds
pub static K_PLACE: Table<MAX_TOKENS> = Table::new(); // in SOURCE

pub static LITERALS: Number = Number::new();
pub static L_LOW: Wide<MAX_LITERALS> = Wide::new();
pub static L_HIGH: Wide<MAX_LITERALS> = Wide::new();
pub static L_SUFFIX: Table<MAX_LITERALS> = Table::new();
pub static L_TEXT: Table<MAX_LITERALS> = Table::new();

pub static MESSAGE_PLACE: Number = Number::new(); // where the compiler is at work

pub fn start_words() {
    for i in 0..WORDS.len() {
        if WORDS[i] == b' ' {
            name_done();
        } else {
            name_byte(WORDS[i]);
        }
    }
    let nothing = name_done();
    if nothing != W_NOTHING {
        fail(b"words");
    }
}

pub fn file_at(place: usize) -> usize {
    let mut low = 1;
    let mut high = FILES.get() + 1;
    while high - low > 1 {
        let middle = (low + high) / 2;
        if F_START.at(middle) <= place {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

static LAST_FILE: Number = Number::new();
static LAST_PLACE: Number = Number::new();
static LAST_LINE: Number = Number::new();
pub static COLUMN: Number = Number::new();

pub fn line_at(place: usize) -> usize {
    let file = file_at(place);
    if file != LAST_FILE.get() || place < LAST_PLACE.get() {
        LAST_FILE.set(file);
        LAST_PLACE.set(F_START.at(file));
        LAST_LINE.set(1);
    }
    for i in LAST_PLACE.get()..place {
        if SOURCE.at(i) == 10 {
            LAST_LINE.next();
        }
    }
    LAST_PLACE.set(place);
    let mut start = place;
    while start > F_START.at(file) && SOURCE.at(start - 1) != 10 {
        start -= 1;
    }
    COLUMN.set(place - start + 1);
    LAST_LINE.get()
}

pub fn say_place(place: usize) {
    say_name(F_NAME.at(file_at(place)));
    say(b":");
    say_number(line_at(place));
    say(b": ");
}

pub fn fail(s: &[u8]) -> ! {
    say_place(MESSAGE_PLACE.get());
    say(s);
    say(b"\n");
    say_work();
    stop(1)
}

pub fn fail_at(token: usize, s: &[u8]) -> ! {
    MESSAGE_PLACE.set(K_PLACE.at(token));
    fail(s)
}

pub fn fail_name(s: &[u8], name: usize) -> ! {
    say_name(name);
    say(b"\n");
    fail(s)
}

pub fn new_token(kind: usize, value: usize, context: usize, place: usize) -> usize {
    let t = TOKENS.next();
    limit(t, MAX_TOKENS);
    K_KIND.put(t, kind as u8);
    K_VALUE.put(t, value);
    K_CONTEXT.put(t, context);
    K_PLACE.put(t, place);
    t
}

pub fn new_integer(low: usize, high: usize, suffix: usize, text: usize) -> usize {
    let l = LITERALS.next();
    limit(l, MAX_LITERALS);
    L_LOW.put(l, low);
    L_HIGH.put(l, high);
    L_SUFFIX.put(l, suffix);
    L_TEXT.put(l, text);
    l
}

// ------ The text at AT, up to STOP

static AT: Number = Number::new();
static STOP: Number = Number::new();
static PLACE: Number = Number::new(); // of the token, or fixed for texts made by the compiler
static FIXED: Number = Number::new();
static WORD_CONTEXT: Number = Number::new();

const MAX_DEPTH: usize = 10000;
static DEPTH: Number = Number::new();
static OPENED: Table<MAX_DEPTH> = Table::new();

fn byte(ahead: usize) -> u8 {
    if AT.get() + ahead < STOP.get() {
        return SOURCE.at(AT.get() + ahead);
    }
    0
}

fn skip(n: usize) {
    AT.set(AT.get() + n);
}

fn is_digit(c: u8) -> bool {
    c >= b'0' && c <= b'9'
}

fn is_letter(c: u8) -> bool {
    c >= b'a' && c <= b'z' || c >= b'A' && c <= b'Z' || c == b'_' || c >= 128
}

// Length of a white space outside of ASCII: end of line, marks of direction, separators of lines and paragraphs. 0 for all else
fn other_space() -> usize {
    if byte(0) == 226 && byte(1) == 128 && (byte(2) == 142 || byte(2) == 143 || byte(2) == 168 || byte(2) == 169) {
        return 3;
    }
    if byte(0) == 194 && byte(1) == 133 {
        return 2;
    }
    0
}

fn digit(c: u8) -> usize {
    if is_digit(c) {
        return (c - b'0') as usize;
    }
    if c >= b'a' && c <= b'f' {
        return (c - b'a') as usize + 10;
    }
    if c >= b'A' && c <= b'F' {
        return (c - b'A') as usize + 10;
    }
    99
}

fn put(kind: usize, value: usize) {
    let mut place = PLACE.get();
    if FIXED.get() != 0 {
        place = FIXED.get();
    }
    new_token(kind, value, WORD_CONTEXT.get(), place);
}

fn skip_line() {
    while AT.get() < STOP.get() && byte(0) != 10 {
        skip(1);
    }
}

fn skip_comment() {
    let mut depth = 0;
    loop {
        if byte(0) == b'/' && byte(1) == b'*' {
            depth += 1;
            skip(2);
        } else if byte(0) == b'*' && byte(1) == b'/' {
            depth -= 1;
            skip(2);
            if depth == 0 {
                return;
            }
        } else if AT.get() >= STOP.get() {
            fail(b"comment without end");
        } else {
            skip(1);
        }
    }
}

static BRACKETS: Number = Number::new(); // how many are open
static MACRO_BRACKET: Number = Number::new(); // the one that holds the arguments of a macro, 0 outside

fn follow_bracket(k: usize) {
    if closes(k) {
        if BRACKETS.get() == MACRO_BRACKET.get() {
            MACRO_BRACKET.set(0);
        }
        BRACKETS.set(BRACKETS.get() - 1);
        return;
    }
    BRACKETS.next();
    let t = TOKENS.get();
    if MACRO_BRACKET.get() == 0 && (K_KIND.at(t - 1) as usize == NOT || K_KIND.at(t - 1) as usize == NAME && K_KIND.at(t - 2) as usize == NOT) {
        MACRO_BRACKET.set(BRACKETS.get());
    }
}

// Macros see the text for the documentation as an attribute
fn comment() {
    let from = AT.get();
    let c = byte(1);
    let inner = byte(2) == b'!';
    let documents = inner || byte(2) == c && byte(3) != c && byte(3) != b'/';
    if c == b'/' {
        skip_line();
    } else {
        skip_comment();
    }
    if !documents || MACRO_BRACKET.get() == 0 {
        return;
    }
    let mut end = AT.get();
    if c == b'*' {
        end -= 2;
    } else if SOURCE.at(end - 1) == 13 {
        end -= 1;
    }
    put(HASH, 0);
    if inner {
        put(NOT, 0);
    }
    put(OPEN_SQUARE, 0);
    put(NAME, intern(b"doc"));
    put(ASSIGN, 0);
    for i in from + 3..end {
        name_byte(SOURCE.at(i));
    }
    put(TEXT, name_done());
    put(CLOSE_SQUARE, 0);
}

pub fn name_character(c: usize) {
    if c < 128 {
        name_byte(c as u8);
    } else if c < 2048 {
        name_byte((192 + c / 64) as u8);
        name_byte((128 + c % 64) as u8);
    } else if c < 65536 {
        name_byte((224 + c / 4096) as u8);
        name_byte((128 + c / 64 % 64) as u8);
        name_byte((128 + c % 64) as u8);
    } else {
        name_byte((240 + c / 262144) as u8);
        name_byte((128 + c / 4096 % 64) as u8);
        name_byte((128 + c / 64 % 64) as u8);
        name_byte((128 + c % 64) as u8);
    }
}

// Behind a backslash
fn escape() -> usize {
    let c = byte(0);
    skip(1);
    if c == b'n' {
        return 10;
    }
    if c == b'r' {
        return 13;
    }
    if c == b't' {
        return 9;
    }
    if c == b'0' {
        return 0;
    }
    if c == b'x' {
        let n = digit(byte(0)) * 16 + digit(byte(1));
        skip(2);
        return n;
    }
    if c == b'u' {
        let mut n = 0;
        skip(1);
        while byte(0) != b'}' {
            if byte(0) != b'_' {
                n = n * 16 + digit(byte(0));
            }
            skip(1);
        }
        skip(1);
        return n;
    }
    c as usize
}

fn character() -> usize {
    let c = byte(0) as usize;
    let mut length = 1;
    let mut n = c;
    if c >= 240 {
        length = 4;
        n = c % 8;
    } else if c >= 224 {
        length = 3;
        n = c % 16;
    } else if c >= 192 {
        length = 2;
        n = c % 32;
    }
    for i in 1..length {
        n = n * 64 + byte(i) as usize % 64;
    }
    skip(length);
    n
}

fn text(kind: usize) {
    skip(1);
    while byte(0) != b'"' {
        if AT.get() >= STOP.get() {
            fail(b"text without end");
        }
        if byte(0) == b'\\' {
            skip(1);
            if byte(0) == 10 || byte(0) == 13 {
                while byte(0) == 32 || byte(0) == 9 || byte(0) == 10 || byte(0) == 13 {
                    skip(1);
                }
            } else {
                let is_byte = byte(0) == b'x' && kind == C_TEXT || kind == BYTE_TEXT;
                let c = escape();
                if is_byte {
                    name_byte(c as u8);
                } else {
                    name_character(c);
                }
            }
        } else if byte(0) == 13 && byte(1) == 10 {
            skip(1);
        } else {
            name_byte(byte(0));
            skip(1);
        }
    }
    skip(1);
    finish_text(kind);
}

fn finish_text(kind: usize) {
    if kind == C_TEXT {
        name_byte(0);
    }
    put(kind, name_done());
}

fn raw_text(kind: usize) {
    let mut hashes = 0;
    while byte(0) == b'#' {
        hashes += 1;
        skip(1);
    }
    skip(1);
    loop {
        if AT.get() >= STOP.get() {
            fail(b"text without end");
        }
        if byte(0) == b'"' {
            let mut n = 0;
            while n < hashes && byte(1 + n) == b'#' {
                n += 1;
            }
            if n == hashes {
                skip(1 + hashes);
                break;
            }
        }
        name_byte(byte(0));
        skip(1);
    }
    finish_text(kind);
}

fn word() -> usize {
    while (is_letter(byte(0)) || is_digit(byte(0))) && other_space() == 0 {
        name_byte(byte(0));
        skip(1);
    }
    name_done()
}

fn read_number() {
    let start = AT.get();
    let mut base = 10;
    let mut is_real = false;
    let mut low = 0;
    let mut high = 0;
    if byte(0) == b'0' {
        if byte(1) == b'x' {
            base = 16;
        } else if byte(1) == b'o' {
            base = 8;
        } else if byte(1) == b'b' {
            base = 2;
        }
        if base != 10 {
            skip(2);
        }
    }
    while digit(byte(0)) < base || byte(0) == b'_' {
        if byte(0) != b'_' {
            // 128 bits: low half times base in two steps
            let a = (low & 4294967295) * base + digit(byte(0));
            let b = (low >> 32) * base + (a >> 32);
            high = high * base + (b >> 32);
            low = (b & 4294967295) << 32 | a & 4294967295;
        }
        skip(1);
    }
    if base == 10 {
        if byte(0) == b'.' && byte(1) != b'.' && !is_letter(byte(1)) {
            is_real = true;
            skip(1);
            while is_digit(byte(0)) || byte(0) == b'_' {
                skip(1);
            }
        }
        if byte(0) == b'e' || byte(0) == b'E' {
            let mut ahead = 1;
            if byte(1) == b'+' || byte(1) == b'-' {
                ahead = 2;
            }
            if is_digit(byte(ahead)) {
                is_real = true;
                skip(ahead);
                while is_digit(byte(0)) || byte(0) == b'_' {
                    skip(1);
                }
            }
        }
    }
    let suffix = word();
    if base == 10 && starts_with(suffix, b"f") {
        is_real = true;
    }
    for i in start..AT.get() {
        if SOURCE.at(i) != b'_' || !is_real {
            name_byte(SOURCE.at(i));
        }
    }
    let whole = name_done();
    if is_real {
        put(REAL, whole);
    } else {
        put(INTEGER, new_integer(low, high, suffix, whole));
    }
}

// 'a' or 'a
fn quote() {
    if byte(1) != b'\\' && byte(2) != b'\'' && is_letter(byte(1)) && byte(1) < 128 {
        skip(1);
        name_byte(b'\'');
        if byte(0) == b'r' && byte(1) == b'#' {
            skip(2);
        }
        put(LIFETIME, word());
        return;
    }
    skip(1);
    if byte(0) == b'\\' {
        skip(1);
        put(CHARACTER, escape());
    } else {
        put(CHARACTER, character());
    }
    if byte(0) != b'\'' {
        fail(b"character without end");
    }
    skip(1);
}

fn name_or_text() {
    let c = byte(0);
    if c == b'r' && byte(1) == b'"' || c == b'r' && byte(1) == b'#' && (byte(2) == b'"' || byte(2) == b'#') {
        skip(1);
        raw_text(TEXT);
    } else if c == b'b' && byte(1) == b'r' && (byte(2) == b'"' || byte(2) == b'#') {
        skip(2);
        raw_text(BYTE_TEXT);
    } else if c == b'c' && byte(1) == b'r' && (byte(2) == b'"' || byte(2) == b'#') {
        skip(2);
        raw_text(C_TEXT);
    } else if c == b'b' && byte(1) == b'"' {
        skip(1);
        text(BYTE_TEXT);
    } else if c == b'c' && byte(1) == b'"' {
        skip(1);
        text(C_TEXT);
    } else if c == b'b' && byte(1) == b'\'' {
        skip(2);
        if byte(0) == b'\\' {
            skip(1);
            put(BYTE, escape());
        } else {
            put(BYTE, byte(0) as usize);
            skip(1);
        }
        skip(1);
    } else if c == b'r' && byte(1) == b'#' && is_letter(byte(2)) {
        skip(2);
        let mut name = word();
        if name <= LAST_WORD {
            name_text(b"r#");
            name_name(name);
            name = name_done();
        }
        put(NAME, name);
    } else {
        put(NAME, word());
    }
}

fn bracket(c: u8) -> usize {
    if c == b'(' {
        return OPEN;
    }
    if c == b')' {
        return CLOSE;
    }
    if c == b'[' {
        return OPEN_SQUARE;
    }
    if c == b']' {
        return CLOSE_SQUARE;
    }
    if c == b'{' {
        return OPEN_BRACE;
    }
    if c == b'}' {
        return CLOSE_BRACE;
    }
    0
}

fn operator() {
    let mut at = 0;
    for kind in SHL_ASSIGN..LAST_OPERATOR + 1 {
        let mut length = 0;
        let mut same = true;
        while OPERATORS[at + length] != b' ' {
            same = same && OPERATORS[at + length] == byte(length);
            length += 1;
        }
        if same {
            skip(length);
            put(kind, 0);
            return;
        }
        at += length + 1;
    }
    fail(b"unknown character");
}

pub fn opens(kind: usize) -> bool {
    kind >= OPEN && kind <= CLOSE_GROUP && kind % 2 == 0
}

pub fn closes(kind: usize) -> bool {
    kind >= OPEN && kind <= CLOSE_GROUP && kind % 2 == 1
}

// Joins the brackets of the tokens from first to the end
pub fn pair_brackets(first: usize) {
    let depth = DEPTH.get();
    for t in first..TOKENS.get() {
        let kind = K_KIND.at(t) as usize;
        if opens(kind) {
            OPENED.put(DEPTH.next(), t);
        } else if closes(kind) {
            if DEPTH.get() == depth {
                fail_at(t, b"closing bracket without the opening one");
            }
            DEPTH.set(DEPTH.get() - 1);
            let open = OPENED.at(DEPTH.get());
            if K_KIND.at(open) as usize + 1 != kind {
                fail_at(t, b"other closing bracket expected");
            }
            K_VALUE.put(open, t);
            K_VALUE.put(t, open);
        }
    }
    if DEPTH.get() != depth {
        fail_at(OPENED.at(DEPTH.get() - 1), b"bracket is not closed");
    }
}

// Tokens of a part of SOURCE. Returns the first one, END is behind the last one
pub fn read_tokens(start: usize, end: usize) -> usize {
    let first = TOKENS.get();
    BRACKETS.set(0);
    MACRO_BRACKET.set(0);
    AT.set(start);
    STOP.set(end);
    if byte(0) == 239 && byte(1) == 187 {
        skip(3);
    }
    if byte(0) == b'#' && byte(1) == b'!' && byte(2) != b'[' {
        skip_line();
    }
    while AT.get() < end {
        let c = byte(0);
        PLACE.set(AT.get());
        MESSAGE_PLACE.set(AT.get());
        if c == 32 || c >= 9 && c <= 13 {
            skip(1);
        } else if other_space() != 0 {
            skip(other_space());
        } else if c == b'/' && (byte(1) == b'/' || byte(1) == b'*') {
            comment();
        } else if c == b'"' {
            text(TEXT);
        } else if c == b'\'' {
            quote();
        } else if is_digit(c) {
            read_number();
        } else if is_letter(c) {
            name_or_text();
        } else if bracket(c) != 0 {
            follow_bracket(bracket(c));
            put(bracket(c), 0);
            skip(1);
        } else {
            operator();
        }
    }
    put(END, 0);
    pair_brackets(first);
    first
}

// Tokens of a text made by the compiler. No END. _core is the crate core
pub fn emit(s: &[u8], context: usize) {
    let start = SOURCE_END.get();
    for i in 0..s.len() {
        SOURCE.put(start + i, s[i]);
    }
    read_text(start, start + s.len(), context, MESSAGE_PLACE.get());
}

// Tokens of a part of SOURCE as if they stood at place. No END
pub fn read_text(start: usize, end: usize, context: usize, place: usize) {
    let at = AT.get();
    let stop = STOP.get();
    let message = MESSAGE_PLACE.get();
    FIXED.set(place);
    WORD_CONTEXT.set(context);
    AT.set(start);
    STOP.set(end);
    while AT.get() < STOP.get() {
        let c = byte(0);
        if c == 32 || c == 10 {
            skip(1);
        } else if c == b'"' {
            text(TEXT);
        } else if c == b'\'' {
            quote();
        } else if is_digit(c) {
            read_number();
        } else if is_letter(c) {
            name_or_text();
            let t = TOKENS.get() - 1;
            if K_KIND.at(t) as usize == NAME && is_name(K_VALUE.at(t), b"_core") {
                K_KIND.put(t, DOLLAR_CRATE as u8);
                K_VALUE.put(t, CORE.get());
            }
        } else if bracket(c) != 0 {
            put(bracket(c), 0);
            skip(1);
        } else {
            operator();
        }
    }
    FIXED.set(0);
    WORD_CONTEXT.set(0);
    MESSAGE_PLACE.set(message);
    AT.set(at);
    STOP.set(stop);
}

pub fn emit_name(name: usize, context: usize) {
    new_token(NAME, name, context, MESSAGE_PLACE.get());
}

pub fn emit_integer(n: usize) {
    name_number(n);
    let text = name_done();
    new_token(INTEGER, new_integer(n, 0, W_NOTHING, text), 0, MESSAGE_PLACE.get());
}

pub fn emit_copy(from: usize, to: usize) {
    for t in from..to {
        new_token(K_KIND.at(t) as usize, K_VALUE.at(t), K_CONTEXT.at(t), K_PLACE.at(t));
    }
}

// The name written by a token: also 0 for a field of a tuple
pub fn token_name(t: usize) -> usize {
    let k = K_KIND.at(t) as usize;
    if k == INTEGER {
        return L_TEXT.at(K_VALUE.at(t));
    }
    K_VALUE.at(t)
}

pub fn say_kind(k: usize) {
    if k == NAME {
        say(b"name");
    } else if k == END {
        say(b"end");
    } else if k == OPEN || k == CLOSE || k >= OPEN_SQUARE && k <= CLOSE_BRACE {
        say(&b"()[]{}"[k - OPEN..k - OPEN + 1]);
    } else if k >= SHL_ASSIGN {
        let mut at = 0;
        for _i in SHL_ASSIGN..k {
            while OPERATORS[at] != b' ' {
                at += 1;
            }
            at += 1;
        }
        while OPERATORS[at] != b' ' {
            put_error_byte(OPERATORS[at] as usize);
            at += 1;
        }
    } else {
        say(b"token ");
        say_number(k);
    }
}

pub fn append_kind(k: usize) {
    if k <= CLOSE_BRACE {
        name_byte(b"()[]{}"[k - OPEN]);
        return;
    }
    let mut at = 0;
    for _i in SHL_ASSIGN..k {
        while OPERATORS[at] != b' ' {
            at += 1;
        }
        at += 1;
    }
    while OPERATORS[at] != b' ' {
        name_byte(OPERATORS[at]);
        at += 1;
    }
}

pub fn say_token(t: usize) {
    let k = K_KIND.at(t) as usize;
    if k == NAME || k == LIFETIME || k == TEXT || k == REAL {
        say_name(K_VALUE.at(t));
    } else if k == INTEGER {
        say_name(L_TEXT.at(K_VALUE.at(t)));
    } else {
        say_kind(k);
    }
}

// The token tree behind the one at t
pub fn behind(t: usize) -> usize {
    if opens(K_KIND.at(t) as usize) {
        return K_VALUE.at(t) + 1;
    }
    t + 1
}
