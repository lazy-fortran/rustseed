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

pub const MAX_SIZED: usize = 50000000;
static Z_SIZE: Wide<MAX_SIZED> = Wide::new(); // without the last part if that has no fixed size
static Z_ALIGN: Table<MAX_SIZED> = Table::new(); // 0: not yet known
static Z_FORM: Bytes<MAX_SIZED> = Bytes::new();
static Z_FIELDS: Table<MAX_SIZED> = Table::new(); // where the places of its fields begin
static Z_FREE_AT: Table<MAX_SIZED> = Table::new(); // a number inside the type that has unused values
static Z_FREE_WIDTH: Bytes<MAX_SIZED> = Bytes::new();
static Z_FREE_FIRST: Wide<MAX_SIZED> = Wide::new(); // the first unused value
static Z_FREE_COUNT: Wide<MAX_SIZED> = Wide::new(); // 0: none

static Z_IMPOSSIBLE: Bytes<MAX_SIZED> = Bytes::new(); // 1: there is no value of this type

// Which variant an enum has
pub static Z_WAY: Bytes<MAX_SIZED> = Bytes::new();
pub const ONE_CASE: usize = 0;
pub const BY_TAG: usize = 1; // a number of its own
pub const BY_FREE: usize = 2; // unused values of the variant Z_MAIN
pub static Z_TAG_AT: Table<MAX_SIZED> = Table::new();
pub static Z_TAG_WIDTH: Bytes<MAX_SIZED> = Bytes::new();
pub static Z_TAG_FIRST: Wide<MAX_SIZED> = Wide::new(); // the value for the variant Z_LOW, the next one for the next variant
pub static Z_MAIN: Table<MAX_SIZED> = Table::new();
pub static Z_LOW: Table<MAX_SIZED> = Table::new();
pub static Z_OTHERS: Table<MAX_SIZED> = Table::new(); // how many variants from Z_LOW on have such a value
pub static Z_SIGNED: Bytes<MAX_SIZED> = Bytes::new(); // 1: the number of its own is less than 0 for some variant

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
const FREE_LAST: usize = 3; // LARGE_FIRST with the unused values as far back as possible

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

static TOP_ALIGN: Number = Number::new(); // of the fields that may be moved, as power of two
static TOP_FREE: Number = Number::new(); // most unused values among them

fn align_power(align: usize) -> usize {
    let mut n = 0;
    while align >> (n + 1) << (n + 1) == align {
        n += 1;
    }
    n
}

// What decides the order of the fields: the smallest number comes first. Fields are grouped by alignment, where a size that is a multiple
// of a larger power of two counts as well. In a group the field with most unused values is next to the end that others may use
fn order_of(t: usize, i: usize, way: usize, most: usize) -> usize {
    if way == AS_WRITTEN_DOWN {
        return i;
    }
    let mut free = Z_FREE_COUNT.at(t);
    let mut group = align_power(packed_align(t, most));
    if most == 0 && !is_nothing(t) && size_of(t) != 0 && !(way == FREE_LAST && free == TOP_FREE.get()) {
        let by_size = align_power(size_of(t));
        if by_size > group {
            group = by_size;
        }
        if TOP_FREE.get() != 0 && way != FREE_LAST && group > TOP_ALIGN.get() {
            group = TOP_ALIGN.get();
        }
    }
    if group > 31 {
        group = 31;
    }
    if free > MOST_FREE {
        free = MOST_FREE;
    }
    if way == SMALL_FIRST {
        return group << 56 | free << 16;
    }
    let mut place = 0;
    if way == LARGE_FIRST {
        if free != 0 {
            place = Z_FREE_AT.at(t);
        }
        free = MOST_FREE - free;
    } else if free != 0 {
        let behind = size_of(t) - Z_FREE_AT.at(t) - Z_FREE_WIDTH.at(t) as usize;
        if behind < 65535 {
            place = 65535 - behind;
        }
    }
    if place > 65535 {
        place = 65535;
    }
    (31 - group) << 56 | free << 16 | place
}

const MOST_FREE: usize = 1099511627775;

fn packed_align(t: usize, most: usize) -> usize {
    let own = align_of(t);
    if most != 0 && own > most {
        return most;
    }
    own
}

fn is_nothing(t: usize) -> bool {
    size_of(t) == 0 && is_sized(t)
}

// Puts the fields into places from start on. most: the largest alignment for packed, 0 if there is no limit.
// last_stays: the last field comes last, since it may have no fixed size
fn put_fields(types: usize, places: usize, start: usize, way: usize, last_stays: bool, most: usize) {
    let n = list_count(types);
    let mut at = start;
    let mut full = 0;
    for i in 0..n {
        lay_out(list_at(types, i)); // before the results of this one are written
    }
    TOP_ALIGN.set(0);
    TOP_FREE.set(0);
    for i in 0..n - (last_stays && n != 0) as usize {
        let t = list_at(types, i);
        TOP_ALIGN.set(larger(TOP_ALIGN.get(), align_power(align_of(t))));
        TOP_FREE.set(larger(TOP_FREE.get(), Z_FREE_COUNT.at(t)));
    }
    MOST_ALIGN.set(1);
    FREE_COUNT.set(0);
    ONLY_FORM.set(EMPTY);
    for i in 0..n {
        AT_PLACE.put(places + i, NOT_YET);
    }
    for _round in 0..n {
        let mut i = n;
        let mut least = NOT_YET;
        for j in 0..n {
            if AT_PLACE.at(places + j) == NOT_YET && !(last_stays && j == n - 1) {
                let order = order_of(list_at(types, j), j, way, most);
                if order < least {
                    least = order;
                    i = j;
                }
            }
        }
        if i == n {
            i = n - 1;
        }
        let t = list_at(types, i);
        let own = packed_align(t, most);
        at = round_up(at, own);
        AT_PLACE.put(places + i, at);
        if own > MOST_ALIGN.get() {
            MOST_ALIGN.set(own);
        }
        if Z_FREE_COUNT.at(t) != 0 {
            if way == FREE_LAST && Z_FREE_COUNT.at(t) == FREE_COUNT.get() {
                FREE_COUNT.set(0);
            }
            keep_free(at + Z_FREE_AT.at(t), Z_FREE_WIDTH.at(t) as usize, Z_FREE_FIRST.at(t), Z_FREE_COUNT.at(t));
        }
        if !is_nothing(t) {
            full += 1;
            ONLY_FORM.set(form_of(t));
            if at != 0 || !is_sized(t) {
                ONLY_FORM.set(PIECE);
            }
        }
        at += size_of(t);
    }
    if full != 1 {
        ONLY_FORM.set(PIECE);
    }
    END_PLACE.set(at);
}

const NOT_YET: usize = 1 << 62;

// Puts the fields so that the unused values are close to the begin or the end. The rest of the space may then hold another variant of an enum
fn put_best(types: usize, places: usize, last_stays: bool, most: usize) {
    put_fields(types, places, 0, LARGE_FIRST, last_stays, most);
    if last_stays || list_count(types) < 2 || FREE_COUNT.get() == 0 {
        return;
    }
    let room = free_room();
    if room != 0 {
        put_fields(types, places, 0, FREE_LAST, false, most);
        if free_room() >= room {
            put_fields(types, places, 0, LARGE_FIRST, false, most);
        }
    }
}

// The smaller part of the space before and behind the unused values
fn free_room() -> usize {
    let before = FREE_AT.get();
    let behind = round_up(END_PLACE.get(), MOST_ALIGN.get()) - before - FREE_WIDTH.get();
    if before < behind {
        return before;
    }
    behind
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

fn lay_out_fields(t: usize, types: usize, way: usize, last_stays: bool, most: usize, least: usize) {
    let places = new_places(list_count(types));
    if way == LARGE_FIRST {
        put_best(types, places, last_stays, most);
    } else {
        put_fields(types, places, 0, way, last_stays, most);
    }
    Z_IMPOSSIBLE.put(t, any_impossible(types) as u8);
    let mut align = MOST_ALIGN.get();
    if least > align {
        align = least;
    }
    Z_FIELDS.put(t, places);
    let mut size = END_PLACE.get();
    if list_count(types) == 0 || is_sized(list_at(types, list_count(types) - 1)) {
        size = round_up(size, align);
    }
    keep_layout(t, size, align, whole_form(size));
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
    let most = repr_number(d, b"packed");
    if attribute_word(d, b"repr", b"C") != 0 || attribute_word(d, b"repr", b"simd") != 0 || most == 1 {
        way = AS_WRITTEN_DOWN;
    }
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
    let last_stays = D_LAST.at(d) != 0 && !has_size(type_of(D_LAST.at(d)));
    lay_out_fields(t, types, way, last_stays, most, least);
    if attribute_word(d, b"repr", b"no_niche") != 0 {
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

// The number of a variant: that of the last one before it with a number in the program, and one more for each step
pub fn variant_number(v: usize) -> usize {
    if D_NUMBERED.at(v) == 0 {
        let d = D_PARENT.at(v);
        let mut start = D_FIRST.at(d);
        let mut one = start;
        while one != v {
            one = D_NEXT.at(one);
            if D_BODY.at(one) != 0 {
                start = one;
            }
        }
        let mut next = 0;
        if D_BODY.at(start) != 0 {
            keep_type(start, discriminant_type(defined(d, 0)));
            next = constant_number(start, 0);
        }
        one = start;
        loop {
            D_NUMBER.put(one, next);
            D_NUMBERED.put(one, 1);
            next = next.wrapping_add(1);
            one = D_NEXT.at(one);
            if one == 0 || D_BODY.at(one) != 0 {
                break;
            }
        }
    }
    D_NUMBER.at(v)
}

fn any_impossible(types: usize) -> bool {
    for i in 0..list_count(types) {
        let of = list_at(types, i);
        lay_out(of);
        if Z_IMPOSSIBLE.at(of) != 0 {
            return true;
        }
    }
    false
}

fn all_nothing(types: usize) -> bool {
    for i in 0..list_count(types) {
        if !is_nothing(list_at(types, i)) {
            return false;
        }
    }
    true
}

fn is_negative(n: usize) -> bool {
    n >> 63 != 0
}

// Bytes for numbers from least to most
fn width_for(least: usize, most: usize) -> usize {
    let mut width = 1;
    while width < 8 {
        if !is_negative(least) && most <= greatest(width) {
            return width;
        }
        let half = greatest(width) >> 1;
        if is_negative(least) && !least <= half && (most <= half || is_negative(most)) {
            return width;
        }
        width = width * 2;
    }
    8
}

// The variants of the enum at work
static CASE_TYPES: Table<100000> = Table::new(); // stack
static CASES: Number = Number::new();

// All variants in the space of the largest one, whose unused values tell them apart. main: the largest one. false if they do not fit
fn put_around(starts: usize, first: usize, main: usize) -> bool {
    let mut align = 1;
    let cases = CASES.get() - first;
    for i in 0..cases {
        put_best(CASE_TYPES.at(first + i), AT_PLACE.at(starts + i), false, 0);
        align = larger(align, MOST_ALIGN.get());
    }
    put_best(CASE_TYPES.at(first + main), AT_PLACE.at(starts + main), false, 0);
    let size = round_up(END_PLACE.get(), align);
    let tag_at = FREE_AT.get();
    let behind = tag_at + FREE_WIDTH.get();
    for i in 0..cases {
        let types = CASE_TYPES.at(first + i);
        let places = AT_PLACE.at(starts + i);
        if i != main {
            put_best(types, places, false, 0);
            let own = round_up(END_PLACE.get(), MOST_ALIGN.get());
            let from = round_up(behind, MOST_ALIGN.get());
            if own > tag_at {
                if from + own > size {
                    return false;
                }
                for j in 0..list_count(types) {
                    AT_PLACE.put(places + j, AT_PLACE.at(places + j) + from);
                }
            }
        }
    }
    put_best(CASE_TYPES.at(first + main), AT_PLACE.at(starts + main), false, 0);
    MOST_ALIGN.set(align);
    END_PLACE.set(size);
    true
}

// Every variant as a struct of its own. Returns the size, the alignment is in MOST_ALIGN
fn put_variants(starts: usize, first: usize, start: usize, way: usize) -> usize {
    let mut size = start;
    let mut align = 1;
    for i in 0..CASES.get() - first {
        put_fields(CASE_TYPES.at(first + i), AT_PLACE.at(starts + i), start, way, false, 0);
        if MOST_ALIGN.get() > align {
            align = MOST_ALIGN.get();
        }
        if END_PLACE.get() > size {
            size = END_PLACE.get();
        }
    }
    MOST_ALIGN.set(align);
    size
}

pub fn larger(a: usize, b: usize) -> usize {
    if a > b {
        return a;
    }
    b
}

fn lay_out_enum(t: usize) {
    let d = first_of(t);
    let first = CASES.get();
    let mut v = D_FIRST.at(d);
    let mut explicit = false;
    while v != 0 {
        let types = field_types(t, v);
        limit(CASES.get(), 100000);
        CASE_TYPES.put(CASES.next(), types);
        explicit = explicit || D_BODY.at(v) != 0;
        v = D_NEXT.at(v);
    }
    let cases = CASES.get() - first;
    let starts = new_places(cases);
    for i in 0..cases {
        AT_PLACE.put(starts + i, new_places(list_count(CASE_TYPES.at(first + i))));
    }
    Z_FIELDS.put(t, starts);
    lay_out_cases(t, starts, first, explicit);
    CASES.set(first);
}

fn lay_out_cases(t: usize, starts: usize, first: usize, explicit: bool) {
    let d = first_of(t);
    let cases = CASES.get() - first;
    let of_c = attribute_word(d, b"repr", b"C") != 0;
    let plain = repr_type(d) == 0 && !of_c;
    let align_given = larger(repr_number(d, b"align"), 1);
    // a variant that can not exist and holds nothing is left out
    let mut present = 0;
    let mut main = 0; // the largest variant
    let mut main_size = 0;
    let mut possible = 0;
    let mut least = 0;
    let mut most = 0;
    let mut only = 0;
    let mut v = D_FIRST.at(d);
    for i in 0..cases {
        let types = CASE_TYPES.at(first + i);
        let impossible = any_impossible(types);
        let nothing = all_nothing(types);
        if !(impossible && nothing) {
            present += 1;
            only = i;
        }
        if plain {
            put_best(types, AT_PLACE.at(starts + i), false, 0);
            let size = round_up(END_PLACE.get(), MOST_ALIGN.get());
            if size >= main_size {
                main = i;
                main_size = size;
            }
        }
        if !impossible {
            let n = variant_number(v);
            if possible == 0 || is_negative(n) && !is_negative(least) || is_negative(n) == is_negative(least) && n < least {
                least = n;
            }
            if possible == 0 || !is_negative(n) && is_negative(most) || is_negative(n) == is_negative(most) && n > most {
                most = n;
            }
            possible += 1;
        }
        v = D_NEXT.at(v);
    }
    if possible == 0 {
        Z_IMPOSSIBLE.put(t, 1);
    }
    if present == 0 {
        FREE_COUNT.set(0);
        keep_layout(t, 0, 1, EMPTY);
        return;
    }
    if present == 1 && plain {
        put_best(CASE_TYPES.at(first + only), AT_PLACE.at(starts + only), false, 0);
        let align = larger(MOST_ALIGN.get(), align_given);
        let size = round_up(END_PLACE.get(), align);
        Z_MAIN.put(t, only);
        keep_layout(t, size, align, whole_form(size));
        return;
    }
    // unused values of a field in the largest variant tell the others apart, if there are enough of them. The others are from low to high
    let mut low = cases;
    let mut high = 0;
    for i in 0..cases {
        let types = CASE_TYPES.at(first + i);
        if i != main && !(any_impossible(types) && all_nothing(types)) {
            if low == cases {
                low = i;
            }
            high = i;
        }
    }
    let mut free = 0;
    let mut free_size = 0;
    let others = high + 1 - low;
    let mut fits = false;
    if plain && !explicit && main_size != 0 {
        put_best(CASE_TYPES.at(first + main), AT_PLACE.at(starts + main), false, 0);
        if FREE_COUNT.get() >= others {
            free = FREE_COUNT.get() - others;
            fits = put_around(starts, first, main);
            free_size = round_up(END_PLACE.get(), align_given);
        }
    }
    // a number of its own
    let mut width = width_for(least, most);
    let mut way = SMALL_FIRST;
    if repr_type(d) != 0 {
        width = size_of(repr_type(d));
    } else if of_c {
        width = larger(width, 4);
    }
    let mut start = width;
    let mut align = larger(width, align_given);
    if !plain {
        way = AS_WRITTEN_DOWN;
    }
    if of_c {
        for i in 0..cases {
            let types = CASE_TYPES.at(first + i);
            for j in 0..list_count(types) {
                align = larger(align, align_of(list_at(types, j)));
            }
        }
        start = round_up(width, align);
    }
    if plain {
        // the number fills the space before the first field
        let mut space = 256;
        for i in 0..cases {
            let types = CASE_TYPES.at(first + i);
            for j in 0..list_count(types) {
                let of = list_at(types, j);
                if align_of(of) < space && !(is_nothing(of) && align_of(of) == 1) {
                    space = align_of(of);
                }
            }
        }
        if space <= 8 && space > width {
            width = space;
            start = space;
        }
    }
    align = larger(align, width);
    let mut size = put_variants(starts, first, start, way);
    align = larger(align, MOST_ALIGN.get());
    size = round_up(size, align);
    let tag_free = least.wrapping_sub(most).wrapping_sub(1) & greatest(width);
    if fits && (free_size < size || free_size == size && free > tag_free) {
        put_around(starts, first, main);
        align = larger(MOST_ALIGN.get(), align_given);
        let width = FREE_WIDTH.get();
        let start = FREE_FIRST.get();
        Z_WAY.put(t, BY_FREE as u8);
        Z_MAIN.put(t, main);
        Z_LOW.put(t, low);
        Z_OTHERS.put(t, others);
        Z_TAG_AT.put(t, FREE_AT.get());
        Z_TAG_WIDTH.put(t, width as u8);
        Z_TAG_FIRST.put(t, start);
        FREE_FIRST.set(start.wrapping_add(others) & greatest(width));
        FREE_COUNT.set(free);
        keep_layout(t, free_size, align, whole_form(free_size));
        return;
    }
    Z_WAY.put(t, BY_TAG as u8);
    Z_TAG_AT.put(t, 0);
    Z_TAG_WIDTH.put(t, width as u8);
    Z_SIGNED.put(t, is_negative(least) as u8);
    FREE_COUNT.set(0);
    if width <= 8 {
        keep_free(0, width, most.wrapping_add(1) & greatest(width), tag_free);
    }
    let mut form = PIECE;
    if size == width {
        form = form_of_width(width);
    }
    keep_layout(t, size, align, form);
}

// The form of a type with one field that fills it
fn whole_form(size: usize) -> usize {
    let form = ONLY_FORM.get();
    if form != EMPTY && form != PIECE && width_of_form(form) != size {
        return PIECE;
    }
    form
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

// Types with only some of the values of another one: from low to high, where low may be greater than high
static LIMITS: Number = Number::new();
static LIMIT_LOW: Wide<10000> = Wide::new();
static LIMIT_HIGH: Wide<10000> = Wide::new();

pub fn new_limits(low: usize, high: usize) -> usize {
    for i in 0..LIMITS.get() {
        if LIMIT_LOW.at(i) == low && LIMIT_HIGH.at(i) == high {
            return i;
        }
    }
    let i = LIMITS.next();
    LIMIT_LOW.put(i, low);
    LIMIT_HIGH.put(i, high);
    i
}

fn lay_out_limited(t: usize) {
    let of = first_of(t);
    let size = size_of(of);
    let low = LIMIT_LOW.at(second_of(t));
    let high = LIMIT_HIGH.at(second_of(t));
    FREE_COUNT.set(0);
    if kind_of(of) == Y_POINTER {
        keep_free(0, 8, 0, 1);
    } else if size == 16 {
        // everything but 0
        keep_free(0, 16, 0, (low == 1 && high == !0) as usize);
    } else {
        keep_free(0, size, high.wrapping_add(1) & greatest(size), low.wrapping_sub(high).wrapping_sub(1) & greatest(size));
    }
    keep_layout(t, size, align_of(of), form_of(of));
}

fn lay_out_simple(t: usize) {
    let sizes: [usize; 21] = [0, 1, 4, 0, 1, 2, 4, 8, 16, 8, 1, 2, 4, 8, 16, 8, 2, 4, 8, 16, 0];
    let size = sizes[t];
    FREE_COUNT.set(0);
    if t == Y_NEVER {
        Z_IMPOSSIBLE.put(t, 1);
    }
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
        } else if wide && kind_of(open_end(first_of(t))) == Y_OBJECT {
            keep_free(8, 8, 0, 1);
        }
        if wide {
            keep_layout(t, 16, 8, PIECE);
        } else {
            keep_layout(t, 8, 8, M_8);
        }
    } else if k == Y_LIMITED {
        lay_out_limited(t);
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
        if n > 0 {
            Z_IMPOSSIBLE.put(t, Z_IMPOSSIBLE.at(of));
        }
        keep_layout(t, size * n, align, PIECE);
    } else if k == Y_SLICE {
        let align = align_of(first_of(t));
        FREE_COUNT.set(0);
        keep_layout(t, 0, align, EMPTY);
    } else if k == Y_OBJECT {
        FREE_COUNT.set(0);
        keep_layout(t, 0, 1, EMPTY);
    } else if is_generator(t) {
        let types = field_types(t, 0);
        let start = lay_out_generator(t);
        let held = tuple(types);
        let places = new_places(list_count(types));
        for i in 0..list_count(types) {
            AT_PLACE.put(places + i, start + field_place(held, 0, i));
        }
        Z_FIELDS.put(t, places);
        FREE_COUNT.set(0);
        keep_layout(t, GENERATOR_SIZE.at(t), GENERATOR_ALIGN.at(t), PIECE);
    } else if k == Y_TUPLE || k == Y_CLOSURE {
        let types = field_types(t, 0);
        lay_out_fields(t, types, LARGE_FIRST, k == Y_TUPLE && types != 0, 0, 0);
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
    if is_generator(t) {
        return true;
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
