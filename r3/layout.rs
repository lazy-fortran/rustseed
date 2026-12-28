// Size and place of everything in memory. All types here are exact: without parameters, associated types and opaque types
use crate::*;

// How a value is held: a number of this kind, nothing at all, or a piece of memory
pub const EMPTY: usize = 0;
pub const M_1: usize = 1;
pub const M_2: usize = 2;
pub const M_4: usize = 3;
pub const M_8: usize = 4;
pub const M_16: usize = 5;
pub const M_F4: usize = 6;
pub const M_F8: usize = 7;
pub const PIECE: usize = 8;

const MAX_SIZED: usize = 50000000;
static Z_SIZE: Wide<MAX_SIZED> = Wide::new(); // without the last part if that has no fixed size
static Z_ALIGN: Table<MAX_SIZED> = Table::new(); // 0: not yet known
static Z_FORM: Bytes<MAX_SIZED> = Bytes::new();
static Z_FIELDS: Table<MAX_SIZED> = Table::new(); // where the places of its fields begin
static Z_FREE_AT: Table<MAX_SIZED> = Table::new(); // a number inside the type that has unused values
static Z_FREE_WIDTH: Bytes<MAX_SIZED> = Bytes::new();
static Z_FREE_FIRST: Wide<MAX_SIZED> = Wide::new(); // the first unused value
static Z_FREE_COUNT: Wide<MAX_SIZED> = Wide::new(); // 0: none

// Which variant an enum has
pub static Z_WAY: Bytes<MAX_SIZED> = Bytes::new();
pub const ONE_CASE: usize = 0;
pub const BY_TAG: usize = 1; // a number of its own
pub const BY_FREE: usize = 2; // unused values of the variant Z_MAIN
pub static Z_TAG_AT: Table<MAX_SIZED> = Table::new();
pub static Z_TAG_WIDTH: Bytes<MAX_SIZED> = Bytes::new();
pub static Z_TAG_FIRST: Wide<MAX_SIZED> = Wide::new(); // the value for the first other variant
pub static Z_MAIN: Table<MAX_SIZED> = Table::new();

const MAX_PLACES: usize = 100000000;
static PLACES: Number = Number::new();
static AT_PLACE: Wide<MAX_PLACES> = Wide::new();

fn new_places(n: usize) -> usize {
    if PLACES.get() == 0 {
        PLACES.set(1);
    }
    let start = PLACES.get();
    PLACES.set(start + n);
    limit(start + n, MAX_PLACES);
    start
}

// The type with everything known
pub fn exact(t: usize) -> usize {
    if !has_associated(t) {
        return t;
    }
    let before = EXACT.get();
    let environment = ENVIRONMENT.get();
    EXACT.set(1);
    ENVIRONMENT.set(1);
    let waits = WAITING.get();
    let mut of = normalize(t);
    if has_open(of) || WAITING.get() > waits {
        settle_waiting(waits, true);
        of = normalize(resolved(of));
    }
    WAITING.set(waits);
    ENVIRONMENT.set(environment);
    EXACT.set(before);
    of
}

pub fn exact_list(l: usize) -> usize {
    if !list_has(l, HAS_ASSOCIATED) {
        return l;
    }
    let m = mark_list();
    for i in 0..list_count(l) {
        let t = exact(list_at(l, i));
        push(t);
    }
    new_list(m)
}

pub fn round_up(n: usize, align: usize) -> usize {
    (n + align - 1) / align * align
}

pub fn size_of(t: usize) -> usize {
    lay_out(t);
    Z_SIZE.at(t)
}

pub fn align_of(t: usize) -> usize {
    lay_out(t);
    Z_ALIGN.at(t)
}

pub fn form_of(t: usize) -> usize {
    lay_out(t);
    Z_FORM.at(t) as usize
}

pub fn form_of_width(width: usize) -> usize {
    if width == 1 {
        return M_1;
    }
    if width == 2 {
        return M_2;
    }
    if width == 4 {
        return M_4;
    }
    if width == 8 {
        return M_8;
    }
    M_16
}

pub fn width_of_form(form: usize) -> usize {
    let widths: [usize; 9] = [0, 1, 2, 4, 8, 16, 4, 8, 0];
    widths[form]
}

// Types of the fields of a struct, tuple, closure or variant (d: the variant, else 0)
pub fn field_types(t: usize, variant: usize) -> usize {
    let k = kind_of(t);
    if k == Y_TUPLE {
        return second_of(t);
    }
    let m = mark_list();
    if k == Y_CLOSURE {
        check_body(body_owner(first_of(t)));
        let mut c = captures_of(first_of(t));
        while c != 0 {
            let of = exact(put_in(capture_type(c), second_of(t)));
            push(of);
            c = N_NEXT.at(c);
        }
        return new_list(m);
    }
    let mut d = first_of(t);
    if variant != 0 {
        d = variant;
    }
    let mut f = D_FIRST.at(d);
    while f != 0 {
        let of = exact(put_in(type_of(f), second_of(t)));
        push(of);
        f = D_NEXT.at(f);
    }
    new_list(m)
}

// The function whose body holds a closure
pub fn body_owner(closure: usize) -> usize {
    let mut d = closure;
    while definition(d) == CLOSURE {
        d = D_INDEX.at(d);
    }
    d
}

// Where the i-th field begins
pub fn field_place(t: usize, variant: usize, i: usize) -> usize {
    lay_out(t);
    if kind_of(t) == Y_DEFINED && definition(first_of(t)) == ENUM {
        return AT_PLACE.at(AT_PLACE.at(Z_FIELDS.at(t) + D_INDEX.at(variant)) + i);
    }
    if Z_FIELDS.at(t) == 0 {
        return 0;
    }
    AT_PLACE.at(Z_FIELDS.at(t) + i)
}

// ------ Fields one behind the other

const AS_WRITTEN_DOWN: usize = 0;
const LARGE_FIRST: usize = 1;
const SMALL_FIRST: usize = 2;

static END_PLACE: Number = Number::new();
static MOST_ALIGN: Number = Number::new();
static FREE_AT: Number = Number::new();
static FREE_WIDTH: Number = Number::new();
static FREE_FIRST: Number = Number::new();
static FREE_COUNT: Number = Number::new();
static ONLY_FORM: Number = Number::new(); // of the only field that is not empty, if there is just one

fn keep_free(at: usize, width: usize, first: usize, free: usize) {
    if free > FREE_COUNT.get() {
        FREE_AT.set(at);
        FREE_WIDTH.set(width);
        FREE_FIRST.set(first);
        FREE_COUNT.set(free);
    }
}

// Puts the fields into places from start on. most: the largest alignment for packed, 0 if there is no limit
fn put_fields(types: usize, places: usize, start: usize, way: usize, most: usize) {
    let n = list_count(types);
    let mut at = start;
    let mut full = 0;
    MOST_ALIGN.set(1);
    FREE_COUNT.set(0);
    ONLY_FORM.set(EMPTY);
    let mut fixed = n;
    if way == AS_WRITTEN_DOWN || n > 0 && !is_sized(list_at(types, n - 1)) {
        fixed = 0;
    }
    let mut align = 4096;
    if way == SMALL_FIRST {
        align = 1;
    }
    // with a free order the fields come by their alignment
    let mut round = 0;
    while round < 14 {
        for i in 0..n {
            let t = list_at(types, i);
            let mut own = align_of(t);
            if most != 0 && own > most {
                own = most;
            }
            let last_round = round == 13;
            let in_order = way == AS_WRITTEN_DOWN || i == n - 1 && fixed == 0;
            if last_round && in_order || !last_round && !in_order && own == align {
                at = round_up(at, own);
                AT_PLACE.put(places + i, at);
                if own > MOST_ALIGN.get() {
                    MOST_ALIGN.set(own);
                }
                if Z_FREE_COUNT.at(t) != 0 {
                    keep_free(at + Z_FREE_AT.at(t), Z_FREE_WIDTH.at(t) as usize, Z_FREE_FIRST.at(t), Z_FREE_COUNT.at(t));
                }
                if size_of(t) > 0 || !is_sized(t) {
                    full += 1;
                    ONLY_FORM.set(form_of(t));
                    if at != 0 || !is_sized(t) {
                        ONLY_FORM.set(PIECE);
                    }
                }
                at += size_of(t);
            }
        }
        if way == SMALL_FIRST {
            align = align * 2;
        } else {
            align = align / 2;
        }
        round += 1;
    }
    if full != 1 {
        ONLY_FORM.set(PIECE);
    }
    END_PLACE.set(at);
}

fn keep_layout(t: usize, size: usize, align: usize, form: usize) {
    Z_SIZE.put(t, size);
    let mut of = form;
    if size == 0 {
        of = EMPTY;
    }
    Z_FORM.put(t, of as u8);
    if FREE_COUNT.get() != 0 {
        Z_FREE_AT.put(t, FREE_AT.get());
        Z_FREE_WIDTH.put(t, FREE_WIDTH.get() as u8);
        Z_FREE_FIRST.put(t, FREE_FIRST.get());
        Z_FREE_COUNT.put(t, FREE_COUNT.get());
    }
    Z_ALIGN.put(t, align);
}

fn lay_out_fields(t: usize, types: usize, way: usize, most: usize, least: usize) {
    let places = new_places(list_count(types));
    put_fields(types, places, 0, way, most);
    let mut align = MOST_ALIGN.get();
    if least > align {
        align = least;
    }
    Z_FIELDS.put(t, places);
    let mut size = END_PLACE.get();
    let mut form = ONLY_FORM.get();
    if list_count(types) == 0 || is_sized(list_at(types, list_count(types) - 1)) {
        size = round_up(size, align);
    }
    if form != EMPTY && form != PIECE && width_of_form(form) != size {
        form = PIECE;
    }
    keep_layout(t, size, align, form);
}

// The number in repr(align(N)) or repr(packed(N)), 0 without it
fn repr_number(d: usize, word: &[u8]) -> usize {
    let mut a = D_ATTRIBUTES.at(d);
    let mut most = 0;
    while a != 0 {
        let t = N_A.at(a);
        if K_KIND.at(t) as usize == NAME && is_name(K_VALUE.at(t), b"repr") && K_KIND.at(t + 1) as usize == OPEN {
            for i in t + 2..K_VALUE.at(t + 1) {
                if K_KIND.at(i) as usize == NAME && is_name(K_VALUE.at(i), word) {
                    let mut n = 1;
                    if K_KIND.at(i + 1) as usize == OPEN {
                        n = L_LOW.at(K_VALUE.at(i + 2));
                    }
                    if n > most {
                        most = n;
                    }
                }
            }
        }
        a = N_NEXT.at(a);
    }
    most
}

// The number in an attribute as name(5), or none
fn attribute_number(d: usize, name: &[u8]) -> usize {
    let t = attribute(d, name);
    if t == 0 {
        return NO_NUMBER;
    }
    L_LOW.at(K_VALUE.at(t + 1))
}

const NO_NUMBER: usize = 1 << 63;

fn lay_out_struct(t: usize) {
    let d = first_of(t);
    let types = field_types(t, 0);
    let mut way = LARGE_FIRST;
    if attribute_word(d, b"repr", b"C") != 0 || attribute_word(d, b"repr", b"transparent") != 0 || attribute_word(d, b"repr", b"simd") != 0 {
        way = AS_WRITTEN_DOWN;
    }
    let most = repr_number(d, b"packed");
    let mut least = repr_number(d, b"align");
    if attribute_word(d, b"repr", b"simd") != 0 {
        let mut size = 0;
        for i in 0..list_count(types) {
            size += size_of(list_at(types, i));
        }
        least = 1;
        while least < size {
            least = least * 2;
        }
    }
    lay_out_fields(t, types, way, most, least);
    if d == language(b"unsafe_cell") {
        Z_FREE_COUNT.put(t, 0);
    }
    // #[rustc_layout_scalar_valid_range_...]
    let start = attribute_number(d, b"rustc_layout_scalar_valid_range_start");
    let end = attribute_number(d, b"rustc_layout_scalar_valid_range_end");
    if start != NO_NUMBER || end != NO_NUMBER {
        let mut i = 0;
        while size_of(list_at(types, i)) == 0 {
            i += 1;
        }
        let mut width = size_of(list_at(types, i));
        if width > 8 {
            width = 8;
        }
        Z_FREE_AT.put(t, field_place(t, 0, i));
        Z_FREE_WIDTH.put(t, width as u8);
        if end == NO_NUMBER || end == greatest(width) {
            Z_FREE_FIRST.put(t, 0);
            Z_FREE_COUNT.put(t, start);
        } else {
            let mut free = greatest(width) - end;
            if start != NO_NUMBER {
                free += start;
            }
            Z_FREE_FIRST.put(t, end + 1);
            Z_FREE_COUNT.put(t, free);
        }
        if size_of(list_at(types, i)) > 8 && kind_of(list_at(types, i)) != Y_POINTER {
            Z_FREE_COUNT.put(t, 0);
        }
    }
}

pub fn greatest(width: usize) -> usize {
    if width >= 8 {
        return !0;
    }
    (1 << (8 * width)) - 1
}

fn lay_out_union(t: usize) {
    let d = first_of(t);
    let types = field_types(t, 0);
    let most = repr_number(d, b"packed");
    let mut align = 1;
    let mut size = 0;
    for i in 0..list_count(types) {
        let of = list_at(types, i);
        let mut own = align_of(of);
        if most != 0 && own > most {
            own = most;
        }
        if own > align {
            align = own;
        }
        if size_of(of) > size {
            size = size_of(of);
        }
    }
    let least = repr_number(d, b"align");
    if least > align {
        align = least;
    }
    Z_FIELDS.put(t, 0);
    FREE_COUNT.set(0);
    keep_layout(t, round_up(size, align), align, PIECE);
}

// ------ Enums

// The type of the number that tells the variants of an enum apart
pub fn discriminant_type(of: usize) -> usize {
    if kind_of(of) != Y_DEFINED || definition(first_of(of)) != ENUM {
        return Y_U8;
    }
    let t = repr_type(first_of(of));
    if t == 0 {
        return Y_ISIZE;
    }
    t
}

fn repr_type(d: usize) -> usize {
    let words: [&[u8]; 12] = [b"u8", b"u16", b"u32", b"u64", b"u128", b"usize", b"i8", b"i16", b"i32", b"i64", b"i128", b"isize"];
    for i in 0..12 {
        if attribute_word(d, b"repr", words[i]) != 0 {
            return Y_U8 + i;
        }
    }
    0
}

static D_NUMBER: Wide<MAX_DEFINITIONS> = Wide::new();
static D_NUMBERED: Bytes<MAX_DEFINITIONS> = Bytes::new();

// The number of a variant
pub fn variant_number(v: usize) -> usize {
    let d = D_PARENT.at(v);
    if D_NUMBERED.at(d) == 0 {
        D_NUMBERED.put(d, 1);
        let of = discriminant_type(defined(d, 0));
        let mut next = 0;
        let mut one = D_FIRST.at(d);
        while one != 0 {
            if D_BODY.at(one) != 0 {
                keep_type(one, of);
                next = constant_number(one, 0);
            }
            D_NUMBER.put(one, next);
            next = next.wrapping_add(1);
            one = D_NEXT.at(one);
        }
    }
    D_NUMBER.at(v)
}

fn fits_width(n: usize, width: usize) -> bool {
    // as signed or as unsigned number
    let above = n >> (8 * width - 1);
    width == 8 || above == 0 || above == (!0 >> (8 * width - 1))
}

fn tag_width(t: usize) -> usize {
    let d = first_of(t);
    let of = repr_type(d);
    if of != 0 {
        return size_of(of);
    }
    if attribute_word(d, b"repr", b"C") != 0 {
        return 4;
    }
    let mut least = 0;
    let mut most = 0;
    let mut v = D_FIRST.at(d);
    while v != 0 {
        let n = variant_number(v);
        if n >> 63 != 0 {
            if least == 0 || n < least {
                least = n;
            }
        } else if n > most {
            most = n;
        }
        v = D_NEXT.at(v);
    }
    let mut width = 1;
    while width < 8 {
        let mut fits = fits_width(least, width) || least == 0;
        if least == 0 {
            fits = most <= greatest(width);
        } else {
            fits = fits && most >> (8 * width - 1) == 0;
        }
        if fits {
            return width;
        }
        width = width * 2;
    }
    8
}

fn lay_out_enum(t: usize) {
    let d = first_of(t);
    let mut cases = 0;
    let mut v = D_FIRST.at(d);
    while v != 0 {
        cases += 1;
        v = D_NEXT.at(v);
    }
    let starts = new_places(cases);
    // the variant that has the most in it, and whether it is the only one with something in it
    let mut main = 0;
    let mut most = 0;
    let mut full = 0;
    v = D_FIRST.at(d);
    while v != 0 {
        let types = field_types(t, v);
        AT_PLACE.put(starts + D_INDEX.at(v), new_places(list_count(types)));
        let mut size = 0;
        for i in 0..list_count(types) {
            size += size_of(list_at(types, i));
            if size_of(list_at(types, i)) == 0 && align_of(list_at(types, i)) > 1 {
                size += 1;
            }
        }
        if size > 0 {
            full += 1;
        }
        if size > most || main == 0 {
            most = size;
            main = v;
        }
        v = D_NEXT.at(v);
    }
    Z_FIELDS.put(t, starts);
    let plain = repr_type(d) == 0 && attribute_word(d, b"repr", b"C") == 0;
    if cases == 0 {
        FREE_COUNT.set(0);
        keep_layout(t, 0, 1, EMPTY);
        return;
    }
    if plain && full <= 1 && most > 0 || plain && cases == 1 {
        put_fields(field_types(t, main), AT_PLACE.at(starts + D_INDEX.at(main)), 0, LARGE_FIRST, 0);
        if cases == 1 || FREE_COUNT.get() >= cases - 1 {
            let align = MOST_ALIGN.get();
            let size = round_up(END_PLACE.get(), align);
            let mut form = ONLY_FORM.get();
            if form != EMPTY && form != PIECE && width_of_form(form) != size {
                form = PIECE;
            }
            Z_MAIN.put(t, D_INDEX.at(main));
            if cases > 1 {
                Z_WAY.put(t, BY_FREE as u8);
                Z_TAG_AT.put(t, FREE_AT.get());
                Z_TAG_WIDTH.put(t, FREE_WIDTH.get() as u8);
                Z_TAG_FIRST.put(t, FREE_FIRST.get());
                FREE_FIRST.set(FREE_FIRST.get().wrapping_add(cases - 1) & greatest(FREE_WIDTH.get()));
                FREE_COUNT.set(FREE_COUNT.get() - (cases - 1));
            }
            keep_layout(t, size, align, form);
            return;
        }
    }
    let width = tag_width(t);
    let mut align = width;
    let mut size = width;
    let mut start = width;
    let mut way = SMALL_FIRST;
    if !plain {
        way = AS_WRITTEN_DOWN;
    }
    if attribute_word(d, b"repr", b"C") != 0 {
        v = D_FIRST.at(d);
        while v != 0 {
            let types = field_types(t, v);
            for i in 0..list_count(types) {
                if align_of(list_at(types, i)) > align {
                    align = align_of(list_at(types, i));
                }
            }
            v = D_NEXT.at(v);
        }
        start = round_up(width, align);
    }
    let mut greatest_number = 0;
    let mut in_a_row = true;
    v = D_FIRST.at(d);
    while v != 0 {
        put_fields(field_types(t, v), AT_PLACE.at(starts + D_INDEX.at(v)), start, way, 0);
        if MOST_ALIGN.get() > align {
            align = MOST_ALIGN.get();
        }
        if END_PLACE.get() > size {
            size = END_PLACE.get();
        }
        let n = variant_number(v);
        if n > greatest_number {
            greatest_number = n;
        }
        in_a_row = in_a_row && n < 1 << 32;
        v = D_NEXT.at(v);
    }
    let least = repr_number(d, b"align");
    if least > align {
        align = least;
    }
    size = round_up(size, align);
    Z_WAY.put(t, BY_TAG as u8);
    Z_TAG_AT.put(t, 0);
    Z_TAG_WIDTH.put(t, width as u8);
    FREE_COUNT.set(0);
    if in_a_row && greatest_number < greatest(width) {
        keep_free(0, width, greatest_number + 1, greatest(width) - greatest_number);
    }
    let mut form = PIECE;
    if size == width {
        form = form_of_width(width);
    }
    keep_layout(t, size, align, form);
}

// ------ All types

pub fn is_sized(t: usize) -> bool {
    let k = kind_of(t);
    if k == Y_STR || k == Y_SLICE || k == Y_OBJECT {
        return false;
    }
    if k == Y_DEFINED && definition(first_of(t)) == FOREIGN_TYPE {
        return false;
    }
    let tail = last_field_type(t);
    if tail != 0 {
        return is_sized(tail);
    }
    true
}

// The last field of a struct or tuple, which may have no fixed size. 0 for everything else
pub fn last_field_type(t: usize) -> usize {
    let k = kind_of(t);
    if k == Y_DEFINED && definition(first_of(t)) == STRUCT && D_LAST.at(first_of(t)) != 0 {
        let f = D_LAST.at(first_of(t));
        let written = type_of(f);
        if kind_of(written) <= LAST_SIMPLE && kind_of(written) != Y_STR || kind_of(written) == Y_REFER || kind_of(written) == Y_POINTER {
            return 0;
        }
        return exact(put_in(written, second_of(t)));
    }
    if k == Y_TUPLE && second_of(t) != 0 {
        return list_at(second_of(t), list_count(second_of(t)) - 1);
    }
    0
}

// The part without a fixed size at the end of a type: [T], str, a dyn type or a foreign type, 0 if there is none
pub fn open_end(t: usize) -> usize {
    let k = kind_of(t);
    if k == Y_STR || k == Y_SLICE || k == Y_OBJECT || k == Y_DEFINED && definition(first_of(t)) == FOREIGN_TYPE {
        return t;
    }
    let tail = last_field_type(t);
    if tail == 0 {
        return 0;
    }
    open_end(tail)
}

// Whether a pointer to this type holds a second number: a length or a table of methods
pub fn is_wide(t: usize) -> bool {
    let end = open_end(t);
    end != 0 && kind_of(end) != Y_DEFINED
}

fn lay_out_simple(t: usize) {
    let sizes: [usize; 19] = [0, 1, 4, 0, 1, 2, 4, 8, 16, 8, 1, 2, 4, 8, 16, 8, 4, 8, 0];
    let size = sizes[t];
    FREE_COUNT.set(0);
    if t == Y_BOOL {
        keep_free(0, 1, 2, 254);
    }
    if t == Y_CHAR {
        keep_free(0, 4, 1114112, 4294967296 - 1114112);
    }
    let mut form = form_of_width(size);
    if t == Y_F32 {
        form = M_F4;
    }
    if t == Y_F64 {
        form = M_F8;
    }
    if size == 0 {
        keep_layout(t, 0, 1, EMPTY);
    } else {
        keep_layout(t, size, size, form);
    }
}

static LAYING: Bytes<MAX_SIZED> = Bytes::new();

pub fn lay_out(t: usize) {
    if Z_ALIGN.at(t) != 0 {
        return;
    }
    if LAYING.at(t) != 0 {
        say_type(t);
        fail(b" contains itself");
    }
    LAYING.put(t, 1);
    let k = kind_of(t);
    if t <= LAST_SIMPLE {
        lay_out_simple(t);
    } else if k == Y_REFER || k == Y_POINTER || k == Y_FUNCTION {
        let wide = k != Y_FUNCTION && is_wide(first_of(t));
        FREE_COUNT.set(0);
        if k != Y_POINTER {
            keep_free(0, 8, 0, 1);
        }
        if wide {
            keep_layout(t, 16, 8, PIECE);
        } else {
            keep_layout(t, 8, 8, M_8);
        }
    } else if k == Y_ITEM {
        FREE_COUNT.set(0);
        keep_layout(t, 0, 1, EMPTY);
    } else if k == Y_ARRAY {
        let of = first_of(t);
        let n = array_count(t);
        let size = size_of(of);
        let align = align_of(of);
        FREE_COUNT.set(0);
        if n > 0 && Z_FREE_COUNT.at(of) != 0 {
            keep_free(Z_FREE_AT.at(of), Z_FREE_WIDTH.at(of) as usize, Z_FREE_FIRST.at(of), Z_FREE_COUNT.at(of));
        }
        keep_layout(t, size * n, align, PIECE);
    } else if k == Y_SLICE {
        let align = align_of(first_of(t));
        FREE_COUNT.set(0);
        keep_layout(t, 0, align, EMPTY);
    } else if k == Y_OBJECT {
        FREE_COUNT.set(0);
        keep_layout(t, 0, 1, EMPTY);
    } else if k == Y_TUPLE || k == Y_CLOSURE {
        lay_out_fields(t, field_types(t, 0), LARGE_FIRST, 0, 0);
    } else if k == Y_DEFINED {
        let what = definition(first_of(t));
        if what == STRUCT {
            lay_out_struct(t);
        } else if what == UNION {
            lay_out_union(t);
        } else if what == ENUM {
            lay_out_enum(t);
        } else {
            FREE_COUNT.set(0);
            keep_layout(t, 0, 1, EMPTY);
        }
    } else {
        say_type(t);
        fail(b" has no place in memory");
    }
    LAYING.put(t, 0);
}

pub fn array_count(t: usize) -> usize {
    let n = compute(second_of(t));
    if kind_of(n) != Y_VALUE {
        say_type(t);
        fail(b": length is not known");
    }
    constant_value(n)
}

// ------ What has to be done when a value ends

static Z_DROP: Bytes<MAX_SIZED> = Bytes::new(); // 1: nothing, 2: something

// The impl of Drop for a type, 0 if there is none
pub fn drop_impl(t: usize) -> usize {
    if kind_of(t) != Y_DEFINED {
        return 0;
    }
    let v = first_impl(language(b"drop"), head_of(t));
    if v == 0 {
        return 0;
    }
    entered_impl(v)
}

pub fn needs_drop(t: usize) -> bool {
    if t <= LAST_SIMPLE {
        return false;
    }
    if Z_DROP.at(t) != 0 {
        return Z_DROP.at(t) == 2;
    }
    Z_DROP.put(t, 1); // for a type that contains itself behind a pointer
    let needs = find_drop(t);
    if needs {
        Z_DROP.put(t, 2);
    }
    needs
}

fn any_drops(types: usize) -> bool {
    for i in 0..list_count(types) {
        if needs_drop(list_at(types, i)) {
            return true;
        }
    }
    false
}

fn find_drop(t: usize) -> bool {
    let k = kind_of(t);
    if k == Y_OBJECT {
        return true;
    }
    if k == Y_ARRAY {
        return needs_drop(first_of(t)) && array_count(t) > 0;
    }
    if k == Y_SLICE {
        return needs_drop(first_of(t));
    }
    if k == Y_TUPLE || k == Y_CLOSURE {
        return any_drops(field_types(t, 0));
    }
    if k != Y_DEFINED {
        return false;
    }
    let d = first_of(t);
    if drop_impl(t) != 0 || is_box(t) {
        return true;
    }
    if d == language(b"manually_drop") || definition(d) == UNION || definition(d) == FOREIGN_TYPE {
        return false;
    }
    if definition(d) == STRUCT {
        return any_drops(field_types(t, 0));
    }
    let mut v = D_FIRST.at(d);
    while v != 0 {
        if any_drops(field_types(t, v)) {
            return true;
        }
        v = D_NEXT.at(v);
    }
    false
}
