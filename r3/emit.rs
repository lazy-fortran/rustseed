// The C text of a program: all functions and data that its main function needs.
// Every number is held as unsigned one, everything else as a struct of its size
use crate::*;

// ------ What is still to be written

static QUEUE: Table<20000000> = Table::new();
static QUEUED: Number = Number::new();
static FUN_WANTED: Bytes<20000000> = Bytes::new();
static DATA_QUEUE: Table<50000000> = Table::new();
static DATA_QUEUED: Number = Number::new();

pub fn want_function(f: usize) {
    if FUN_WANTED.at(f) == 0 {
        FUN_WANTED.put(f, 1);
        QUEUE.put(QUEUED.next(), f);
    }
}

fn want_data(piece: usize) {
    if AL_STATE.at(piece) == 0 {
        AL_STATE.put(piece, 1);
        DATA_QUEUE.put(DATA_QUEUED.next(), piece);
    }
}

// ------ Things a file uses. They are declared in a second file, which it includes

const MAX_USED: usize = 10000000;
static FILE: Number = Number::new();
static USED_FUNCTION: Table<20000000> = Table::new(); // the last file that used it
static USED_DATA: Table<50000000> = Table::new();
static USED_FORM: Table<2000000> = Table::new(); // for names of struct types
static USED: Table<MAX_USED> = Table::new();
static USED_KIND: Bytes<MAX_USED> = Bytes::new();
static USED_COUNT: Number = Number::new();
const A_STRUCT: u8 = 1; // a type of this shape
const A_FUNCTION: u8 = 2;
const A_PIECE: u8 = 3;

fn use_one(n: usize, kind: u8) {
    limit(USED_COUNT.get(), MAX_USED);
    USED_KIND.put(USED_COUNT.get(), kind);
    USED.put(USED_COUNT.next(), n);
}

// ------ Types: u8 u16 u32 u64 u128 f32 f64, structs s_SIZE_ALIGNMENT

fn out_struct_name(t: usize) {
    out(b"s_");
    out_number(size_of(t));
    out(b"_");
    out_number(align_of(t));
}

fn use_struct(t: usize) {
    name_number(size_of(t));
    name_text(b"_");
    name_number(align_of(t));
    let name = name_done();
    if USED_FORM.at(name) != FILE.get() {
        USED_FORM.put(name, FILE.get());
        use_one(t, A_STRUCT);
    }
}

fn out_form(form: usize) {
    if form == M_F4 {
        out(b"f32");
    } else if form == M_F8 {
        out(b"f64");
    } else {
        out(b"u");
        out_number(8 * width_of_form(form));
    }
}

fn out_type(t: usize) {
    let form = form_of(t);
    if form == EMPTY {
        out(b"void");
    } else if form == PIECE {
        use_struct(t);
        out_struct_name(t);
    } else {
        out_form(form);
    }
}

// Some type for a form of a number
fn type_of_form(form: usize) -> usize {
    let types: [usize; 8] = [0, Y_U8, Y_U16, Y_U32, Y_U64, Y_U128, Y_F32, Y_F64];
    types[form]
}

// ------ Names of functions and data

fn out_function(f: usize) {
    if USED_FUNCTION.at(f) != FILE.get() {
        USED_FUNCTION.put(f, FILE.get());
        use_one(f, A_FUNCTION);
        want_function(f);
    }
    out_function_name(f);
}

fn is_of_c(f: usize) -> bool {
    FUN_KIND.at(f) as usize == F_EXTERN || FUN_KIND.at(f) as usize == F_NAMED
}

fn out_function_name(f: usize) {
    let k = FUN_KIND.at(f) as usize;
    let d = FUN_OF.at(f);
    if k == F_NAMED {
        out_name(d);
    } else if k == F_EXTERN || k == F_BODY && (attribute(d, b"no_mangle") != 0 || attribute_text(d, b"export_name") != 0) {
        out_name(symbol_name(d));
    } else {
        out(b"f_");
        out_number(f);
    }
}

fn out_piece_name(piece: usize) {
    let d = AL_STATIC.at(piece);
    if d != 0 && (has(d, FOREIGN) || attribute(d, b"no_mangle") != 0 || attribute_text(d, b"export_name") != 0) {
        out_name(symbol_name(d));
    } else {
        out(b"d_");
        out_number(piece);
    }
}

// An address in the memory of constants as u64
fn out_address(address: usize) {
    if is_function_address(address) {
        out(b"(u64)");
        out_function(function_at(address));
        return;
    }
    let piece = piece_at(address);
    if AL_SIZE.at(piece) == 0 {
        out_number(AL_ALIGN.at(piece));
        return;
    }
    if USED_DATA.at(piece) != FILE.get() {
        USED_DATA.put(piece, FILE.get());
        use_one(piece, A_PIECE);
        want_data(piece);
    }
    out(b"(u64)");
    out_piece_name(piece);
    let distance = address - AL_START.at(piece);
    if distance != 0 {
        out(b" + ");
        out_number(distance);
    }
}

// ------ Operands

fn out_hexadecimal(n: usize) {
    out(b"0x");
    let mut i = 16;
    let mut begun = false;
    while i > 0 {
        i -= 1;
        let digit = n >> (4 * i) & 15;
        if digit != 0 || begun || i == 0 {
            begun = true;
            if digit < 10 {
                out_byte(b'0' + digit as u8);
            } else {
                out_byte(b'a' + digit as u8 - 10);
            }
        }
    }
}

fn out_whole(n: usize) {
    if n < 100000 {
        out_number(n);
    } else {
        out_hexadecimal(n);
    }
}

fn out_constant(x: usize, form: usize) {
    let low = X_LOW.at(x) & greatest(width_of_form(form));
    if form == M_16 {
        out(b"((u128)");
        out_whole(X_HIGH.at(x));
        out(b"ul << 64 | ");
        out_whole(low);
        out(b"ul)");
        return;
    }
    if form == M_F4 || form == M_F8 {
        out_form(form);
        out(b"_of(");
        out_whole(low);
        out(b"ul)");
        return;
    }
    out_whole(low);
    if form == M_8 {
        out(b"ul");
    } else if form == M_4 {
        out(b"u");
    }
}

fn out_place_address(x: usize) {
    let k = operand(x);
    if k == X_VARIABLE {
        let v = X_OF.at(x);
        if form_of(VAR_TYPE.at(v)) == EMPTY {
            out_number(align_of(VAR_TYPE.at(v)));
            return;
        }
        out(b"(u64)&v");
        out_number(v);
    } else if k == X_MEMORY {
        out_value(variable(X_OF.at(x)), Y_USIZE);
    } else if k == X_DATA {
        out_address(X_LOW.at(x));
        return;
    } else {
        fail(b"compiler: place without address");
    }
    if X_LOW.at(x) != 0 {
        out(b" + ");
        out_whole(X_LOW.at(x));
    }
}

// The place as something of type t
fn out_place(x: usize, t: usize) {
    let form = form_of(t);
    if operand(x) == X_VARIABLE && X_LOW.at(x) == 0 {
        let own = VAR_TYPE.at(X_OF.at(x));
        if form_of(own) == form && (form != PIECE || size_of(own) == size_of(t) && align_of(own) == align_of(t)) {
            out(b"v");
            out_number(X_OF.at(x));
            return;
        }
    }
    out(b"*(");
    if FRESH.get() == 1 {
        out(b"volatile ");
    }
    if X_HIGH.at(x) != 0 && form != M_1 {
        out(b"loose_");
    }
    out_type(t);
    out(b" *)(");
    out_place_address(x);
    out(b")");
}

static FRESH: Number = Number::new(); // 1: the memory itself has to be read or written now

fn out_value(x: usize, t: usize) {
    let k = operand(x);
    let form = form_of(t);
    if k == X_NUMBER {
        out_constant(x, form);
    } else if k == X_ADDRESS {
        out(b"(");
        out_place_address(X_OF.at(x));
        out(b")");
    } else if k == X_FUNCTION {
        out(b"(u64)");
        out_function(X_OF.at(x));
    } else {
        if k == X_VARIABLE && X_LOW.at(x) == 0 && form < form_of(VAR_TYPE.at(X_OF.at(x))) && form_of(VAR_TYPE.at(X_OF.at(x))) <= M_16 {
            // the low part of a number
            out(b"(");
            out_form(form);
            out(b")v");
            out_number(X_OF.at(x));
            return;
        }
        out_place(x, t);
    }
}

// ------ Steps

fn out_target(x: usize, t: usize) {
    out_place(x, t);
    out(b" = ");
}

fn out_operator(k: usize) {
    let signs: [&[u8]; 16] = [b"", b"", b"+", b"-", b"*", b"/", b"%", b"&", b"|", b"^", b"<<", b">>", b"==", b"!=", b"<", b"<="];
    out(b" ");
    out(signs[k]);
    out(b" ");
}

fn out_whole_type(form: usize, signed: bool) {
    // in which numbers are computed
    if signed {
        out(b"s");
        out_number(8 * width_of_form(form));
    } else if form < M_4 {
        out(b"u32");
    } else {
        out_form(form);
    }
}

fn emit_two(r: usize) {
    let kind = R_KIND.at(r) as usize;
    let form = R_FORM.at(r) as usize;
    let t = type_of_form(form);
    let k = kind & 15;
    let mut result = t;
    if k >= R_EQUAL {
        result = Y_U8;
    }
    out_target(R_TO.at(r), result);
    if form == M_F4 || form == M_F8 {
        if k == R_REM {
            if form == M_F4 {
                out(b"__builtin_fmodf(");
            } else {
                out(b"__builtin_fmod(");
            }
            out_value(R_A.at(r), t);
            out(b", ");
            out_value(R_B.at(r), t);
            out(b");\n");
            return;
        }
        out_value(R_A.at(r), t);
        out_operator(k);
        out_value(R_B.at(r), t);
        out(b";\n");
        return;
    }
    let signed = kind & R_SIGNED != 0;
    out(b"(");
    out_type(result);
    out(b")((");
    out_whole_type(form, signed);
    out(b")");
    out_value(R_A.at(r), t);
    out_operator(k);
    if k == R_SHL || k == R_SHR {
        out_value(R_B.at(r), Y_U8);
    } else {
        out(b"(");
        out_whole_type(form, signed);
        out(b")");
        out_value(R_B.at(r), t);
    }
    out(b");\n");
}

fn out_exact_type(t: usize) {
    if is_real(t) {
        out_form(form_of(t));
        return;
    }
    if is_signed(t) {
        out(b"s");
    } else {
        out(b"u");
    }
    out_number(8 * size_of(t));
}

fn emit_convert(r: usize) {
    let from = R_B.at(r);
    let to = R_C.at(r);
    out_target(R_TO.at(r), to);
    if is_real(from) && !is_real(to) {
        out_exact_type(to);
        out(b"_");
        out_exact_type(from);
        out(b"(");
        out_value(R_A.at(r), from);
        out(b");\n");
        return;
    }
    out(b"(");
    out_type(to);
    out(b")");
    if is_signed(from) {
        out(b"(");
        out_exact_type(from);
        out(b")");
    }
    out_value(R_A.at(r), from);
    out(b";\n");
}

// Types of the inputs of a call, without empty ones
fn out_input_types(list: usize, variadic: usize) {
    let mut any = false;
    let mut a = list;
    let mut i = 0;
    out(b"(");
    while a != 0 {
        if form_of(ARG_TYPE.at(a)) != EMPTY && (variadic == 0 || i < variadic) {
            if any {
                out(b", ");
            }
            any = true;
            out_type(ARG_TYPE.at(a));
        }
        i += 1;
        a = ARG_NEXT.at(a);
    }
    if variadic != 0 {
        out(b", ...");
    } else if !any {
        out(b"void");
    }
    out(b")");
}

fn emit_call(r: usize) {
    let x = R_A.at(r);
    let list = R_B.at(r);
    let t = R_C.at(r);
    if R_TO.at(r) != 0 && form_of(t) != EMPTY {
        out_target(R_TO.at(r), t);
    }
    if operand(x) == X_FUNCTION && !is_of_c(X_OF.at(x)) {
        out_function(X_OF.at(x));
    } else {
        // the types of the call are the ones that count
        let mut variadic = 0;
        if operand(x) == X_FUNCTION && FUN_KIND.at(X_OF.at(x)) as usize == F_EXTERN && N_C.at(D_NODE.at(FUN_OF.at(X_OF.at(x)))) == 1 {
            variadic = list_count(signature_of(FUN_OF.at(X_OF.at(x)))) - 1;
        }
        out(b"((");
        out_type(t);
        out(b" (*)");
        out_input_types(list, variadic);
        out(b")");
        out_value(x, Y_USIZE);
        out(b")");
    }
    out(b"(");
    let mut any = false;
    let mut a = list;
    while a != 0 {
        if form_of(ARG_TYPE.at(a)) != EMPTY {
            if any {
                out(b", ");
            }
            any = true;
            out_value(ARG_OPERAND.at(a), ARG_TYPE.at(a));
        }
        a = ARG_NEXT.at(a);
    }
    out(b");\n");
}

fn emit_help(r: usize) {
    let names: [&[u8]; 24] = [b"", b"stop", b"ones", b"leading", b"trailing", b"swap_bytes", b"reverse", b"many", b"many_signed", b"fence", b"compare_swap", b"swap", b"fetch_add", b"fetch_and", b"fetch_or", b"fetch_xor", b"fetch_nand", b"fetch_max", b"fetch_min", b"fetch_max_signed", b"fetch_min_signed", b"plus", b"sign_of", b"barrier"];
    let what = R_A.at(r);
    let form = R_FORM.at(r) as usize;
    if R_TO.at(r) != 0 {
        out_target(R_TO.at(r), R_C.at(r));
    }
    out(names[what]);
    let mut a = R_B.at(r);
    if form != EMPTY {
        out(b"_");
        out_form(form);
    }
    out(b"(");
    while a != 0 {
        out_value(ARG_OPERAND.at(a), ARG_TYPE.at(a));
        a = ARG_NEXT.at(a);
        if a != 0 {
            out(b", ");
        }
    }
    out(b");\n");
}

fn out_label(l: usize) {
    out(b"L");
    out_number(l);
}

fn emit_step(r: usize, f: usize) {
    let k = R_KIND.at(r) as usize;
    if k == R_MOVE || k == R_FRESH {
        FRESH.set((k == R_FRESH) as usize);
        let t = R_B.at(r);
        out_target(R_TO.at(r), t);
        out_value(R_A.at(r), t);
        out(b";\n");
        FRESH.set(0);
    } else if k <= R_LAST_SIGNED {
        emit_two(r);
    } else if k == R_NEGATE || k == R_INVERT {
        let t = type_of_form(R_FORM.at(r) as usize);
        out_target(R_TO.at(r), t);
        if k == R_NEGATE {
            out(b"-");
        } else {
            out(b"~");
        }
        out_value(R_A.at(r), t);
        out(b";\n");
    } else if k == R_CONVERT {
        emit_convert(r);
    } else if k == R_COPY {
        out(b"__builtin_memmove((void *)");
        out_value(R_TO.at(r), Y_USIZE);
        out(b", (void *)");
        out_value(R_A.at(r), Y_USIZE);
        out(b", ");
        out_value(R_B.at(r), Y_USIZE);
        out(b");\n");
    } else if k == R_FILL {
        out(b"__builtin_memset((void *)");
        out_value(R_A.at(r), Y_USIZE);
        out(b", ");
        out_value(R_B.at(r), Y_U8);
        out(b", ");
        out_value(R_C.at(r), Y_USIZE);
        out(b");\n");
    } else if k == R_LABEL {
        out_label(R_A.at(r));
        out(b":;\n");
    } else if k == R_JUMP {
        out(b"goto ");
        out_label(R_A.at(r));
        out(b";\n");
    } else if k == R_IF || k == R_UNLESS {
        out(b"if (");
        if k == R_UNLESS {
            out(b"!");
        }
        out_value(R_A.at(r), Y_BOOL);
        out(b") goto ");
        out_label(R_B.at(r));
        out(b";\n");
    } else if k == R_CALL {
        emit_call(r);
    } else if k == R_HELP {
        emit_help(r);
    } else if k == R_RETURN {
        out(b"return");
        if result_type(f) != 0 {
            out(b" v");
            out_number(FUN_RESULT.at(f));
        }
        out(b";\n");
    } else if k == R_NEVER {
        out(b"stop();\n");
    } else {
        fail(b"compiler: unknown step");
    }
}

// ------ Functions

// 0 for an empty one
fn result_type(f: usize) -> usize {
    let v = FUN_RESULT.at(f);
    if v == 0 || form_of(VAR_TYPE.at(v)) == EMPTY {
        return 0;
    }
    VAR_TYPE.at(v)
}

static VAR_SEEN: Bytes<100000000> = Bytes::new();

fn see(x: usize) {
    let mut own = x;
    if operand(own) == X_ADDRESS {
        own = X_OF.at(own);
    }
    if operand(own) == X_VARIABLE || operand(own) == X_MEMORY {
        VAR_SEEN.put(X_OF.at(own), 1);
    }
}

fn see_step(r: usize) {
    let k = R_KIND.at(r) as usize;
    if k == R_LABEL || k == R_JUMP || k == R_RETURN || k == R_NEVER {
        return;
    }
    see(R_TO.at(r));
    if k != R_HELP {
        see(R_A.at(r));
    }
    if k <= R_LAST_SIGNED && k != R_MOVE || k == R_COPY || k == R_FILL {
        see(R_B.at(r));
    }
    if k == R_FILL {
        see(R_C.at(r));
    }
    if k == R_CALL || k == R_HELP {
        let mut a = R_B.at(r);
        while a != 0 {
            see(ARG_OPERAND.at(a));
            a = ARG_NEXT.at(a);
        }
    }
}

fn out_header(f: usize, names: bool) {
    let t = result_type(f);
    if t == 0 {
        out(b"void ");
    } else {
        out_type(t);
        out(b" ");
    }
    out_function_name(f);
    if !names {
        out_input_types(FUN_INPUTS.at(f), 0);
        return;
    }
    out(b"(");
    let mut any = false;
    let mut a = FUN_INPUTS.at(f);
    while a != 0 {
        if form_of(ARG_TYPE.at(a)) != EMPTY {
            if any {
                out(b", ");
            }
            any = true;
            out_type(ARG_TYPE.at(a));
            out(b" v");
            out_number(X_OF.at(ARG_OPERAND.at(a)));
        }
        a = ARG_NEXT.at(a);
    }
    if !any {
        out(b"void");
    }
    out(b")");
}

fn comment_name(f: usize) {
    let k = FUN_KIND.at(f) as usize;
    out(b"/* ");
    if k == F_BODY || k == F_CONSTANT || k == F_BUILD {
        out_name(D_NAME.at(FUN_OF.at(f)));
    } else if k == F_CLOSURE {
        out(b"closure in ");
        out_name(D_NAME.at(body_owner(FUN_OF.at(f))));
    } else if k == F_DROP {
        out(b"drop");
    }
    out(b" */\n");
}

// Small functions are also written into the files that use them
const SMALL: usize = 12; // steps

fn is_small(f: usize) -> bool {
    if is_of_c(f) || WRITTEN_IN.at(f) == FILE.get() {
        return false;
    }
    build(f);
    let mut n = 0;
    let mut r = FUN_FIRST.at(f);
    while r != 0 && n <= SMALL {
        n += 1;
        r = R_NEXT.at(r);
    }
    n <= SMALL
}

fn emit_small_functions() {
    let mut i = 0;
    while i < USED_COUNT.get() {
        if USED_KIND.at(i) == A_FUNCTION && is_small(USED.at(i)) {
            out(b"SMALL ");
            emit_function(USED.at(i));
        }
        i += 1;
    }
}

static WRITTEN_IN: Table<20000000> = Table::new(); // the file

fn emit_function(f: usize) {
    build(f);
    comment_name(f);
    out_header(f, true);
    out(b" {\n");
    let mut r = FUN_FIRST.at(f);
    while r != 0 {
        see_step(r);
        r = R_NEXT.at(r);
    }
    let mut a = FUN_INPUTS.at(f);
    while a != 0 {
        VAR_SEEN.put(X_OF.at(ARG_OPERAND.at(a)), 0);
        a = ARG_NEXT.at(a);
    }
    if result_type(f) != 0 {
        VAR_SEEN.put(FUN_RESULT.at(f), 1);
    }
    let mut v = FUN_VARIABLES.at(f);
    while v != 0 {
        if VAR_SEEN.at(v) != 0 && form_of(VAR_TYPE.at(v)) != EMPTY {
            out_type(VAR_TYPE.at(v));
            out(b" v");
            out_number(v);
            out(b";\n");
        }
        v = VAR_NEXT.at(v);
    }
    r = FUN_FIRST.at(f);
    while r != 0 {
        emit_step(r, f);
        r = R_NEXT.at(r);
    }
    out(b"}\n\n");
}

// ------ Data: as numbers of 8 bytes

fn emit_data(piece: usize) {
    let d = AL_STATIC.at(piece);
    if d != 0 && has(d, FOREIGN) {
        return;
    }
    finish_static(piece);
    let start = AL_START.at(piece);
    let size = AL_SIZE.at(piece);
    let count = (size + 7) / 8;
    let mut zero = true;
    for i in 0..count {
        zero = zero && word_of(start, size, i) == 0;
    }
    out_data_header(piece, count);
    if !zero {
        out(b" = {");
        for i in 0..count {
            if i % 8 == 0 {
                out(b"\n");
            }
            let n = word_of(start, size, i);
            if MARKED.get() == 1 {
                out_address(n);
            } else {
                out_whole(n);
                out(b"ul");
            }
            out(b", ");
        }
        out(b"}");
    }
    out(b";\n");
}

fn word_of(start: usize, size: usize, i: usize) -> usize {
    let rest = size - 8 * i;
    if rest >= 8 {
        return load(start + 8 * i, 8);
    }
    // the bytes behind the piece are not its own
    let mut n = 0;
    let mut j = rest;
    while j > 0 {
        j -= 1;
        n = n << 8 | load(start + 8 * i + j, 1);
    }
    n
}

fn out_data_header(piece: usize, count: usize) {
    out(b"u64 ");
    out_piece_name(piece);
    out(b"[");
    out_number(count);
    out(b"]");
    if AL_ALIGN.at(piece) > 8 {
        out(b" __attribute__((aligned(");
        out_number(AL_ALIGN.at(piece));
        out(b")))");
    }
    let d = AL_STATIC.at(piece);
    if d != 0 && attribute_text(d, b"link_section") != 0 {
        out(b" __attribute__((section(\"");
        out_name(attribute_text(d, b"link_section"));
        out(b"\")))");
    }
}

// ------ Files

fn declare_struct(t: usize) {
    let align = align_of(t);
    let mut unit = align;
    if align > 16 {
        unit = 16;
    }
    out(b"typedef struct { u");
    out_number(8 * unit);
    out(b" part[");
    out_number(size_of(t) / unit);
    out(b"]; } ");
    out_struct_name(t);
    if align > 16 {
        out(b" __attribute__((aligned(");
        out_number(align);
        out(b")))");
    }
    out(b";\ntypedef ");
    out_struct_name(t);
    out(b" loose_");
    out_struct_name(t);
    out(b" __attribute__((aligned(1)));\n");
}

fn declare_function(f: usize) {
    if is_of_c(f) {
        out(b"extern void ");
        out_function_name(f);
        out(b"();\n");
        return;
    }
    build(f);
    out_header(f, false);
    out(b";\n");
}

fn file_name(last: u8) -> usize {
    name_text(b"p");
    name_number(FILE.get());
    name_byte(b'.');
    name_byte(last);
    name_done()
}

fn begin_file() {
    FILE.set(FILE.get() + 1);
    USED_COUNT.set(0);
    out(b"#include \"");
    out_name(file_name(b'h'));
    out(b"\"\n\n");
}

fn end_file() {
    out_file(file_name(b'c'));
    // what the small functions use is declared before them, so they are written twice
    let end = OUT_END.get();
    emit_small_functions();
    OUT_END.set(end);
    // the headers may need more types: these are declared first
    let mut i = 0;
    while i < USED_COUNT.get() {
        if USED_KIND.at(i) == A_FUNCTION && !is_of_c(USED.at(i)) {
            build(USED.at(i));
            let mut a = FUN_INPUTS.at(USED.at(i));
            while a != 0 {
                if form_of(ARG_TYPE.at(a)) == PIECE {
                    use_struct(ARG_TYPE.at(a));
                }
                a = ARG_NEXT.at(a);
            }
            let t = result_type(USED.at(i));
            if t != 0 && form_of(t) == PIECE {
                use_struct(t);
            }
        }
        i += 1;
    }
    out(b"#include \"r3.h\"\n");
    for kind in 1..4 {
        for i in 0..USED_COUNT.get() {
            if USED_KIND.at(i) as usize == kind {
                let one = USED.at(i);
                if kind == 1 {
                    declare_struct(one);
                } else if kind == 2 {
                    declare_function(one);
                } else {
                    out(b"extern ");
                    out_data_header(one, (AL_SIZE.at(one) + 7) / 8);
                    out(b";\n");
                }
            }
        }
    }
    emit_small_functions();
    out_file(file_name(b'h'));
}

const FILE_SIZE: usize = 4000000;

// Writes the program that begins with this main function
pub fn emit_program(main: usize) {
    begin_file();
    let result = list_at(exact_list(signature_of(main)), 0);
    let own = function(F_BODY, main, 0);
    let start = function(F_BODY, language(b"start"), list_of(result));
    out(b"int main(int count, char **arguments) {\nreturn ");
    out_function(start);
    out(b"((u64)");
    out_function(own);
    out(b", count, (u64)arguments);\n}\n\n");
    for d in 1..DEFINITIONS.get() {
        if definition(d) == STATIC && attribute(d, b"used") != 0 {
            want_data(piece_at(static_place(d)));
        }
    }
    let mut i = 0;
    let mut j = 0;
    while i < QUEUED.get() || j < DATA_QUEUED.get() {
        if i < QUEUED.get() {
            if !is_of_c(QUEUE.at(i)) {
                WRITTEN_IN.put(QUEUE.at(i), FILE.get());
                emit_function(QUEUE.at(i));
            }
            i += 1;
        } else {
            emit_data(DATA_QUEUE.at(j));
            j += 1;
        }
        if OUT_END.get() > FILE_SIZE {
            end_file();
            begin_file();
        }
    }
    end_file();
    emit_prelude();
    out_file(intern(b"r3.h"));
}
