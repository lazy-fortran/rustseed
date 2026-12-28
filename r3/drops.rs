// The end of values: what a scope still holds is dropped when it is left, except what was moved away
use crate::*;

// ------ Paths: the parts of variables that are moved on their own

const MAX_PATHS: usize = 50000000;
pub static PATHS: Number = Number::new();
static PA_VARIABLE: Table<MAX_PATHS> = Table::new();
static PA_ABOVE: Table<MAX_PATHS> = Table::new(); // the path of the Box through which it is reached, 0: in the variable itself
static PA_PLACE: Table<MAX_PATHS> = Table::new();
static PA_TYPE: Table<MAX_PATHS> = Table::new();
static PA_FLAG: Table<MAX_PATHS> = Table::new(); // variable that is 1 when the value is gone, 0: it never goes
static PA_NEXT: Table<MAX_PATHS> = Table::new();
static VAR_PATHS: Table<100000000> = Table::new();

fn find_path(v: usize, above: usize, place: usize, t: usize) -> usize {
    let mut p = VAR_PATHS.at(v);
    while p != 0 && (PA_ABOVE.at(p) != above || PA_PLACE.at(p) != place || PA_TYPE.at(p) != t) {
        p = PA_NEXT.at(p);
    }
    p
}

fn path(v: usize, above: usize, place: usize, t: usize) -> usize {
    let mut p = find_path(v, above, place, t);
    if p == 0 {
        p = PATHS.next() + 1;
        limit(p, MAX_PATHS);
        PA_VARIABLE.put(p, v);
        PA_ABOVE.put(p, above);
        PA_PLACE.put(p, place);
        PA_TYPE.put(p, t);
        PA_FLAG.put(p, 0);
        PA_NEXT.put(p, VAR_PATHS.at(v));
        VAR_PATHS.put(v, p);
    }
    p
}

// The path of a place, 0 if it does not belong to a variable
pub fn path_of(x: usize, t: usize) -> usize {
    if operand(x) == X_VARIABLE {
        return path(X_OF.at(x), 0, X_LOW.at(x), t);
    }
    if operand(x) == X_MEMORY && X_PATH.at(x) != 0 {
        let above = X_PATH.at(x);
        return path(PA_VARIABLE.at(above), above, X_LOW.at(x), t);
    }
    0
}

// The value at this place was moved away
pub fn gone(x: usize, t: usize) {
    if !needs_drop(t) {
        return;
    }
    let p = path_of(x, t);
    if p != 0 {
        if PA_FLAG.at(p) == 0 {
            PA_FLAG.put(p, new_variable(Y_BOOL));
        }
        step(R_GONE, 0, 0, p, 0, 0);
    }
}

// Whether there is a part of type t at some place inside a type of the same size
fn holds_inside(of: usize, t: usize) -> bool {
    let k = kind_of(of);
    if k == Y_ARRAY {
        return first_of(of) == t || holds_inside(first_of(of), t);
    }
    if k == Y_DEFINED && definition(first_of(of)) == ENUM {
        let mut v = D_FIRST.at(first_of(of));
        while v != 0 {
            if one_holds(field_types(of, v), t) {
                return true;
            }
            v = D_NEXT.at(v);
        }
        return false;
    }
    if k == Y_TUPLE || k == Y_CLOSURE || k == Y_DEFINED && definition(first_of(of)) == STRUCT {
        return one_holds(field_types(of, 0), t);
    }
    false
}

fn one_holds(types: usize, t: usize) -> bool {
    for i in 0..list_count(types) {
        let part = list_at(types, i);
        if part == t || size_of(part) >= size_of(t) && holds_inside(part, t) {
            return true;
        }
    }
    false
}

// Whether path q lies inside the piece of type t at a place, but is not that itself
fn is_below(q: usize, above: usize, place: usize, t: usize) -> bool {
    let mut p = q;
    let mut inside = false;
    while PA_ABOVE.at(p) != above {
        p = PA_ABOVE.at(p);
        if p == 0 {
            return false;
        }
        inside = true;
    }
    let size = size_of(t);
    let at = PA_PLACE.at(p);
    let own = size_of(PA_TYPE.at(p));
    if at < place || at + own > place + size {
        return false;
    }
    if at == place && PA_TYPE.at(p) == t {
        return inside;
    }
    own < size || holds_inside(t, PA_TYPE.at(p))
}

fn moved_below(v: usize, above: usize, place: usize, t: usize) -> bool {
    let mut q = VAR_PATHS.at(v);
    while q != 0 {
        if PA_FLAG.at(q) != 0 && is_below(q, above, place, t) {
            return true;
        }
        q = PA_NEXT.at(q);
    }
    false
}

// ------ Scopes

const MAX_HELD: usize = 10000000;
static HELD: Table<MAX_HELD> = Table::new(); // variables whose values are to be dropped, the last one first
static HELD_FROM: Table<MAX_HELD> = Table::new(); // for a reserved place the last step before it
pub static HOLDS: Number = Number::new();

pub fn hold(v: usize) {
    if needs_drop(VAR_TYPE.at(v)) {
        limit(HOLDS.get(), MAX_HELD);
        HELD.put(HOLDS.next(), v);
    }
}

// The variable has got its value
pub fn full(v: usize) {
    if needs_drop(VAR_TYPE.at(v)) {
        step(R_FULL, 0, 0, v, 0, 0);
    }
}

// A variable without a value so far
pub fn hold_empty(v: usize) {
    if needs_drop(VAR_TYPE.at(v)) {
        gone(variable(v), VAR_TYPE.at(v));
        hold(v);
    }
}

// Everything held since the mark ends here, but is still held on other ways
pub fn drop_to(mark: usize) {
    let mut i = HOLDS.get();
    while i > mark {
        i -= 1;
        let v = HELD.at(i);
        if v != 0 {
            step(R_DROP, 0, 0, path(v, 0, 0, VAR_TYPE.at(v)), variable(v), 0);
        }
    }
}

pub fn end_scope(mark: usize) {
    drop_to(mark);
    HOLDS.set(mark);
}

// Places for values that live longer than their statement, to be filled later
pub fn reserve_holds(n: usize) {
    for _i in 0..n {
        HELD_FROM.put(HOLDS.get(), FUN_LAST.at(FUN.get()));
        HELD.put(HOLDS.next(), 0);
    }
}

// What was held since start is out of the way until show_held
pub fn hide_held(start: usize) {
    for i in start..HOLDS.get() {
        keep(HELD.at(i));
    }
    HOLDS.set(start);
}

pub fn show_held(start: usize, end: usize) {
    HOLDS.set(end);
    for i in start..end {
        HELD.put(start + end - 1 - i, take_kept());
    }
}

pub fn hold_at(place: usize, v: usize) {
    if !needs_drop(VAR_TYPE.at(v)) {
        return;
    }
    HELD.put(place, v);
    // Not every way leads here, as in  if a { &b() } else { c }.  So it is empty where its place was reserved
    let f = FUN.get();
    let from = HELD_FROM.at(place);
    let last = FUN_LAST.at(f);
    gone(variable(v), VAR_TYPE.at(v));
    let new = FUN_LAST.at(f);
    if new == last || from == last {
        return;
    }
    R_NEXT.put(last, 0);
    FUN_LAST.put(f, last);
    if from == 0 {
        R_NEXT.put(new, FUN_FIRST.at(f));
        FUN_FIRST.put(f, new);
    } else {
        R_NEXT.put(new, R_NEXT.at(from));
        R_NEXT.put(from, new);
    }
}

// The values held since start end here, but not those held since rest
pub fn end_middle(start: usize, rest: usize) {
    let end = HOLDS.get();
    HOLDS.set(rest);
    drop_to(start);
    for i in rest..end {
        HELD.put(start + i - rest, HELD.at(i));
    }
    HOLDS.set(start + end - rest);
}

// A new value goes to a place that may still have one
pub fn drop_before(x: usize, t: usize) {
    if !needs_drop(t) {
        return;
    }
    let p = path_of(x, t);
    if p == 0 {
        drop_at(x, t);
    } else {
        step(R_DROP, 0, 0, p, x, 0);
    }
}

pub fn again(x: usize, t: usize) {
    if !needs_drop(t) {
        return;
    }
    let p = path_of(x, t);
    if p != 0 {
        step(R_AGAIN, 0, 0, p, 0, 0);
    }
}

// ------ When the function is complete: the steps that depend on everything moved in it

fn set_flag_of(p: usize, value: usize) {
    if PA_FLAG.at(p) != 0 {
        move_value(variable(PA_FLAG.at(p)), number(value), Y_BOOL);
    }
}

fn expand_step(r: usize) {
    let k = R_KIND.at(r) as usize;
    let of = R_A.at(r);
    if k == R_FULL {
        let mut p = VAR_PATHS.at(of);
        while p != 0 {
            set_flag_of(p, 0);
            p = PA_NEXT.at(p);
        }
    } else if k == R_GONE {
        set_flag_of(of, 1);
    } else if k == R_AGAIN {
        set_flag_of(of, 0);
        let mut p = VAR_PATHS.at(PA_VARIABLE.at(of));
        while p != 0 {
            if PA_FLAG.at(p) != 0 && is_below(p, PA_ABOVE.at(of), PA_PLACE.at(of), PA_TYPE.at(of)) {
                set_flag_of(p, 0);
            }
            p = PA_NEXT.at(p);
        }
    } else {
        drop_piece(PA_VARIABLE.at(of), PA_ABOVE.at(of), PA_PLACE.at(of), PA_TYPE.at(of), R_B.at(r));
    }
}

pub fn finish_drops() {
    let f = FUN.get();
    let mut r = FUN_FIRST.at(f);
    FUN_FIRST.put(f, 0);
    FUN_LAST.put(f, 0);
    while r != 0 {
        let next = R_NEXT.at(r);
        if R_KIND.at(r) as usize >= R_FULL {
            expand_step(r);
        } else {
            R_NEXT.put(r, 0);
            if FUN_LAST.at(f) == 0 {
                FUN_FIRST.put(f, r);
            } else {
                R_NEXT.put(FUN_LAST.at(f), r);
            }
            FUN_LAST.put(f, r);
        }
        r = next;
    }
}

fn drop_fields(v: usize, above: usize, place: usize, t: usize, x: usize, variant: usize) {
    let types = field_types(t, variant);
    for i in 0..list_count(types) {
        let part = list_at(types, i);
        let at = field_place(t, variant, i);
        drop_piece(v, above, place + at, part, behind_by(x, at));
    }
}

fn drop_piece(v: usize, above: usize, place: usize, t: usize, x: usize) {
    if !needs_drop(t) {
        return;
    }
    let end = new_label();
    let p = find_path(v, above, place, t);
    if p != 0 && PA_FLAG.at(p) != 0 {
        jump_if(variable(PA_FLAG.at(p)), end);
    }
    if !moved_below(v, above, place, t) {
        drop_at(x, t);
    } else if is_box(t) {
        let inner = list_at(second_of(t), 0);
        let own = path(v, above, place, t);
        if is_sized(inner) {
            drop_piece(v, own, 0, inner, box_content(x, t, 0));
        } else {
            let q = find_path(v, own, 0, inner);
            if q != 0 && PA_FLAG.at(q) != 0 {
                let empty = new_label();
                jump_if(variable(PA_FLAG.at(q)), empty);
                drop_at(box_content(x, t, 0), inner);
                put_label(empty);
            } else {
                drop_at(box_content(x, t, 0), inner);
            }
        }
        free_box(x, t);
    } else if kind_of(t) == Y_DEFINED && definition(first_of(t)) == ENUM {
        let mut d = D_FIRST.at(first_of(t));
        while d != 0 {
            let types = field_types(t, d);
            let mut any = false;
            for i in 0..list_count(types) {
                let part = list_at(types, i);
                let at = place + field_place(t, d, i);
                let q = find_path(v, above, at, part);
                any = any || q != 0 && PA_FLAG.at(q) != 0 || moved_below(v, above, at, part);
            }
            if any {
                let other = new_label();
                jump_unless(is_variant(x, t, d), other);
                drop_fields(v, above, place, t, x, d);
                jump(end);
                put_label(other);
            }
            d = D_NEXT.at(d);
        }
        drop_at(x, t);
    } else if kind_of(t) == Y_ARRAY {
        let of = first_of(t);
        for i in 0..array_count(t) {
            // rustc begins with the last one if some are gone
            let at = (array_count(t) - 1 - i) * size_of(of);
            drop_piece(v, above, place + at, of, behind_by(x, at));
        }
    } else {
        drop_fields(v, above, place, t, x, 0);
    }
    put_label(end);
}

// ------ The end of a value of a type, as a function of its own

// A pointer to a place as a value
pub fn pointer_to(x: usize, t: usize) -> usize {
    if !is_wide(t) {
        return address(x);
    }
    let v = variable(new_variable(pointer(t, 1)));
    move_value(v, address(x), Y_USIZE);
    move_value(behind_by(v, 8), X_LENGTH.at(x), Y_USIZE);
    v
}

// The place to which a pointer value points
pub fn pointed_by(x: usize, t: usize) -> usize {
    let v = new_variable(Y_USIZE);
    move_value(variable(v), x, Y_USIZE);
    let place = new_operand(X_MEMORY, v, 0);
    if is_wide(t) {
        let length = kept(behind_by(x, 8), Y_USIZE);
        X_LENGTH.put(place, length);
    }
    place
}

pub fn drop_at(x: usize, t: usize) {
    if !needs_drop(t) {
        return;
    }
    let p = pointer_to(x, t);
    call(0, function_operand(function(F_DROP, t, 0)), new_argument(p, pointer(t, 1), 0), unit());
}

// What a Box holds. path: whether moves out of it are to be known
pub fn box_content(x: usize, t: usize, own: usize) -> usize {
    let inner = list_at(second_of(t), 0);
    let content = pointed_by(behind_by(x, field_place(t, 0, 0)), inner);
    if own != 0 {
        X_PATH.put(content, own);
    }
    content
}

// Gives back the memory of a Box whose content is gone
pub fn free_box(x: usize, t: usize) {
    let types = field_types(t, 0);
    if language(b"box_free") == 0 {
        // Drop for Box, then the allocator
        let method = member_with_kind(language(b"drop"), intern(b"drop"), FUNCTION);
        call_definition(variable(new_variable(unit())), method, list_of(t), new_argument(address(x), refer(t, 1), 0), unit());
        drop_at(behind_by(x, field_place(t, 0, 1)), list_at(types, 1));
        return;
    }
    let f = function(F_BODY, language(b"box_free"), second_of(t));
    let first = kept(behind_by(x, field_place(t, 0, 0)), list_at(types, 0));
    let second = kept(behind_by(x, field_place(t, 0, 1)), list_at(types, 1));
    let list = new_argument(first, list_at(types, 0), new_argument(second, list_at(types, 1), 0));
    call_function(0, f, list, unit());
}

fn drop_elements(place: usize, t: usize, count: usize) {
    // for i in 0..count
    let at = new_variable(Y_USIZE);
    let i = variable(new_variable(Y_USIZE));
    move_value(variable(at), address(place), Y_USIZE);
    move_value(i, number(0), Y_USIZE);
    let again = new_label();
    let end = new_label();
    put_label(again);
    jump_if(compute_step(R_EQUAL, Y_USIZE, i, count), end);
    drop_at(new_operand(X_MEMORY, at, 0), t);
    step(R_ADD, M_8, variable(at), variable(at), number(size_of(t)), 0);
    step(R_ADD, M_8, i, i, number(1), 0);
    jump(again);
    put_label(end);
}

pub fn build_drop(t: usize) {
    let p = new_variable(pointer(t, 1));
    FUN_INPUTS.put(FUN.get(), new_argument(variable(p), pointer(t, 1), 0));
    let place = pointed_by(variable(p), t);
    let k = kind_of(t);
    if !needs_drop(t) {
        // only someone who calls it by its name wants it
    } else if k == Y_ARRAY {
        drop_elements(place, first_of(t), number(array_count(t)));
    } else if k == Y_SLICE {
        drop_elements(place, first_of(t), X_LENGTH.at(place));
    } else if k == Y_OBJECT {
        let table = new_variable(Y_USIZE);
        move_value(variable(table), X_LENGTH.at(place), Y_USIZE);
        let f = kept(new_operand(X_MEMORY, table, 0), Y_USIZE);
        call(0, f, new_argument(address(place), Y_USIZE, 0), unit());
    } else if is_generator(t) {
        drop_generator(place, t);
    } else {
        let end = new_label();
        let d = drop_impl(t);
        if is_box(t) {
            let inner = list_at(second_of(t), 0);
            drop_at(box_content(place, t, 0), inner);
            free_box(place, t);
        } else if d != 0 {
            let f = resolved_method(language(b"drop"), b"drop", list_of(t));
            let list = new_argument(pointer_to(place, t), refer(t, 1), 0);
            call_function(0, f, list, unit());
        }
        if is_box(t) || k == Y_DEFINED && definition(first_of(t)) == UNION {
            put_label(end);
        } else if k == Y_DEFINED && definition(first_of(t)) == ENUM {
            let mut v = D_FIRST.at(first_of(t));
            while v != 0 {
                let types = field_types(t, v);
                let mut any = false;
                for i in 0..list_count(types) {
                    any = any || needs_drop(list_at(types, i));
                }
                if any {
                    let other = new_label();
                    jump_unless(is_variant(place, t, v), other);
                    drop_parts(place, t, v);
                    jump(end);
                    put_label(other);
                }
                v = D_NEXT.at(v);
            }
            put_label(end);
        } else {
            drop_parts(place, t, 0);
            put_label(end);
        }
    }
    step(R_RETURN, 0, 0, 0, 0, 0);
}

fn drop_parts(place: usize, t: usize, variant: usize) {
    let types = field_types(t, variant);
    for i in 0..list_count(types) {
        let part = list_at(types, i);
        if needs_drop(part) {
            drop_at(field_of(place, t, variant, i), part);
        }
    }
}

// ------ Fields, variants, sizes

// The i-th field of a value at a place
pub fn field_of(x: usize, t: usize, variant: usize, i: usize) -> usize {
    let types = field_types(t, variant);
    let part = list_at(types, i);
    let at = field_place(t, variant, i);
    if is_sized(part) {
        return field_at(x, at, part, t);
    }
    let length = X_LENGTH.at(x);
    let end = open_end(part);
    if kind_of(end) != Y_OBJECT {
        return with_length(behind_by(x, at), length);
    }
    // its place depends on the alignment of what is behind the dyn type
    let align = align_value(part, length);
    let start = round_up_step(number(at), align);
    let p = new_variable(Y_USIZE);
    step(R_ADD, M_8, variable(p), address(x), start, 0);
    with_length(new_operand(X_MEMORY, p, 0), length)
}

fn round_up_step(n: usize, align: usize) -> usize {
    if operand(n) == X_NUMBER && operand(align) == X_NUMBER {
        return number(round_up(X_LOW.at(n), X_LOW.at(align)));
    }
    // (n + align - 1) & -align
    let a = compute_step(R_ADD, Y_USIZE, n, align);
    let b = compute_step(R_SUB, Y_USIZE, a, number(1));
    let c = compute_step(R_SUB, Y_USIZE, number(0), align);
    compute_step(R_AND, Y_USIZE, b, c)
}

fn table_entry(table: usize, i: usize) -> usize {
    let v = new_variable(Y_USIZE);
    move_value(variable(v), table, Y_USIZE);
    kept(new_operand(X_MEMORY, v, 8 * i), Y_USIZE)
}

pub fn align_value(t: usize, length: usize) -> usize {
    let end = open_end(t);
    if end == 0 || kind_of(end) != Y_OBJECT {
        return number(align_of(t));
    }
    let of_end = table_entry(length, 2);
    let own = align_of(t);
    if own == 1 {
        return of_end;
    }
    let most = kept(of_end, Y_USIZE);
    let done = new_label();
    jump_if(compute_step(R_LESS, Y_USIZE, number(own), of_end), done);
    move_value(most, number(own), Y_USIZE);
    put_label(done);
    most
}

pub fn size_value(t: usize, length: usize) -> usize {
    if is_sized(t) {
        return number(size_of(t));
    }
    let k = kind_of(t);
    if k == Y_STR {
        return length;
    }
    if k == Y_SLICE {
        return compute_step(R_MUL, Y_USIZE, length, number(size_of(first_of(t))));
    }
    if k == Y_OBJECT {
        return table_entry(length, 1);
    }
    if k == Y_DEFINED && definition(first_of(t)) == FOREIGN_TYPE {
        return number(0);
    }
    let types = field_types(t, 0);
    let i = list_count(types) - 1;
    let part = list_at(types, i);
    let start = round_up_step(number(field_place(t, 0, i)), align_value(part, length));
    let all = compute_step(R_ADD, Y_USIZE, start, size_value(part, length));
    round_up_step(all, align_value(t, length))
}

// Whether the value at a place is this variant
pub fn is_variant(x: usize, t: usize, v: usize) -> usize {
    lay_out(t);
    let way = Z_WAY.at(t) as usize;
    if way == ONE_CASE {
        return number((D_INDEX.at(v) == Z_MAIN.at(t)) as usize);
    }
    let of = tag_type(t);
    let tag = kept(behind_by(x, Z_TAG_AT.at(t)), of);
    let width = Z_TAG_WIDTH.at(t) as usize;
    if way == BY_TAG {
        return compute_step(R_EQUAL, of, tag, number(variant_number(v) & greatest(width)));
    }
    let i = D_INDEX.at(v);
    let first = Z_TAG_FIRST.at(t);
    let others = Z_OTHERS.at(t);
    if i != Z_MAIN.at(t) {
        if i < Z_LOW.at(t) || i >= Z_LOW.at(t) + others {
            return number(0);
        }
        return compute_step(R_EQUAL, of, tag, number(first.wrapping_add(i - Z_LOW.at(t)) & greatest(width)));
    }
    if others == 1 {
        return compute_step(R_DIFFERENT, of, tag, number(first));
    }
    let distance = compute_step(R_SUB, of, tag, number(first));
    compute_step(R_LESS_EQUAL, of, number(others), distance)
}

pub fn variant_count(d: usize) -> usize {
    if D_LAST.at(d) == 0 {
        return 0;
    }
    D_INDEX.at(D_LAST.at(d)) + 1
}

pub fn tag_type(t: usize) -> usize {
    let width = Z_TAG_WIDTH.at(t) as usize;
    if width == 1 {
        return Y_U8;
    }
    if width == 2 {
        return Y_U16;
    }
    if width == 4 {
        return Y_U32;
    }
    if width == 8 {
        return Y_U64;
    }
    Y_U128
}

// Marks a place as this variant, whose fields are there already
pub fn set_variant(x: usize, t: usize, v: usize) {
    lay_out(t);
    let way = Z_WAY.at(t) as usize;
    let i = D_INDEX.at(v);
    let most = greatest(Z_TAG_WIDTH.at(t) as usize);
    let place = behind_by(x, Z_TAG_AT.at(t));
    if way == BY_TAG {
        move_value(place, number(variant_number(v) & most), tag_type(t));
    } else if way == BY_FREE && i != Z_MAIN.at(t) {
        move_value(place, number(Z_TAG_FIRST.at(t).wrapping_add(i.wrapping_sub(Z_LOW.at(t))) & most), tag_type(t));
    }
}

// The number of the variant at a place, as type of its discriminant
pub fn discriminant(x: usize, t: usize) -> usize {
    let of = discriminant_type(t);
    if kind_of(t) != Y_DEFINED || definition(first_of(t)) != ENUM {
        return number(0);
    }
    lay_out(t);
    let way = Z_WAY.at(t) as usize;
    if way == ONE_CASE {
        if variant_count(first_of(t)) == 0 {
            return number(0);
        }
        let mut v = D_FIRST.at(first_of(t));
        while D_INDEX.at(v) != Z_MAIN.at(t) {
            v = D_NEXT.at(v);
        }
        return number(variant_number(v));
    }
    let own = tag_type(t);
    let tag = kept(behind_by(x, Z_TAG_AT.at(t)), own);
    let result = variable(new_variable(of));
    if way == BY_TAG {
        let mut from = own;
        if Z_SIGNED.at(t) != 0 {
            from = own + Y_I8 - Y_U8;
        }
        step(R_CONVERT, form_of(of), result, tag, from, of);
        return result;
    }
    let distance = compute_step(R_SUB, own, tag, number(Z_TAG_FIRST.at(t)));
    let done = new_label();
    move_value(result, number(Z_MAIN.at(t)), of);
    jump_unless(compute_step(R_LESS, own, distance, number(Z_OTHERS.at(t))), done);
    step(R_CONVERT, form_of(of), result, distance, own, of);
    step(R_ADD, form_of(of), result, result, number(Z_LOW.at(t)), 0);
    put_label(done);
    result
}
