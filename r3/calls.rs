// Which function a call means once all types are known, and the functions that no program writes
use crate::*;

// ------ Names of functions for the linker

const SYMBOL_HASHES: usize = 65536;
static SYMBOL_HASH: Table<SYMBOL_HASHES> = Table::new();
static SY_NAME: Table<1000000> = Table::new();
static SY_OF: Table<1000000> = Table::new();
static SY_NEXT: Table<1000000> = Table::new();
static SYMBOLS: Number = Number::new();

// The name under which the linker knows a definition, 0 if it has none
pub fn symbol_name(d: usize) -> usize {
    let mut name = attribute_text(d, b"export_name");
    if name == 0 {
        name = attribute_text(d, b"link_name");
    }
    if name == 0 && (has(d, FOREIGN) || attribute(d, b"no_mangle") != 0 || attribute(d, b"rustc_std_internal_symbol") != 0) {
        name = D_NAME.at(d);
    }
    if attribute(d, b"panic_handler") != 0 || is_name(attribute_text(d, b"lang"), b"panic_impl") {
        name = intern(b"rust_begin_unwind");
    }
    if attribute(d, b"alloc_error_handler") != 0 || is_name(attribute_text(d, b"lang"), b"oom") {
        name = intern(b"rust_oom");
    }
    if name != 0 && starts_with(name, b"r#") {
        return plain_name(name);
    }
    name
}

pub fn enter_symbols() {
    for d in 1..DEFINITIONS.get() {
        let k = definition(d);
        if (k == FUNCTION || k == STATIC) && !has(d, FOREIGN) && D_ATTRIBUTES.at(d) != 0 {
            let name = symbol_name(d);
            if name != 0 {
                let s = SYMBOLS.next() + 1;
                let h = name % SYMBOL_HASHES;
                SY_NAME.put(s, name);
                SY_OF.put(s, d);
                SY_NEXT.put(s, SYMBOL_HASH.at(h));
                SYMBOL_HASH.put(h, s);
            }
        }
    }
}

// What a program declares as foreign may be defined in another crate
pub fn find_symbol(name: usize) -> usize {
    let mut s = SYMBOL_HASH.at(name % SYMBOL_HASHES);
    while s != 0 {
        if SY_NAME.at(s) == name {
            return SY_OF.at(s);
        }
        s = SY_NEXT.at(s);
    }
    0
}

// ------ Choosing

pub static WAY: Number = Number::new();
pub const DIRECT: usize = 0; // the function is the result
pub const BY_TABLE: usize = 1; // the result is its place in the table of methods
pub const INTRINSIC: usize = 2; // the compiler knows it: the result is its definition

fn foreign_target(d: usize) -> usize {
    let abi = N_D.at(D_NODE.at(d));
    if abi != 0 && (is_name(abi, b"rust-intrinsic") || is_name(abi, b"platform-intrinsic") || is_name(abi, b"llvm-intrinsic")) {
        WAY.set(INTRINSIC);
        return d;
    }
    let name = symbol_name(d);
    if starts_with(name, b"__rust_no_alloc_shim") {
        // only a mark for linkers
        WAY.set(INTRINSIC);
        return d;
    }
    let mut own = find_symbol(name);
    if is_name(name, b"__rust_alloc_error_handler") {
        own = find_symbol(intern(b"__rdl_oom"));
        if find_symbol(intern(b"rust_oom")) != 0 {
            own = find_symbol(intern(b"__rg_oom"));
        }
    }
    if own == 0 && starts_with(name, b"__rust_") {
        // the memory functions of std, unless the program brings its own
        for i in 7..NAME_LENGTH.at(name) {
            if i == 7 {
                name_text(b"__rdl_");
            }
            name_byte(NAME_BYTES.at(NAME_START.at(name) + i));
        }
        own = find_symbol(name_done());
    }
    if own != 0 {
        return function(F_BODY, own, 0);
    }
    function(F_EXTERN, d, 0)
}

// The impl that has a trait method for these exact types. Its arguments are in CHOSEN_LIST, 0: the choice is in WAY
fn choose_exact(of_trait: usize, arguments: usize) -> usize {
    let environment = ENVIRONMENT.get();
    let before = EXACT.get();
    ENVIRONMENT.set(1);
    EXACT.set(1);
    let waits = WAITING.get();
    let r = choose(of_trait, arguments);
    if r == BY_IMPL {
        take_impl(arguments);
        // the work below chooses other ones
        let chosen = CHOSEN_IMPL.get();
        let own = CHOSEN_LIST.get();
        settle_waiting(waits, true);
        let inside = normal_list(resolved_list(own));
        CHOSEN_IMPL.set(chosen);
        CHOSEN_LIST.set(inside);
    }
    WAITING.set(waits);
    ENVIRONMENT.set(environment);
    EXACT.set(before);
    r
}

// The function that definition d means with these arguments, see WAY
pub fn target_of(d: usize, list: usize) -> usize {
    for i in 0..list_count(list) {
        if has_open(list_at(list, i)) {
            say_definition(d);
            say_types(list);
            fail(b": compiler: a type is still open");
        }
    }
    let f = find_target(d, list);
    if WAY.get() == DIRECT && FUN_KIND.at(f) as usize == F_BODY && D_BODY.at(FUN_OF.at(f)) == 0 && D_TREE.at(FUN_OF.at(f)) == 0 {
        say_definition(d);
        say_types(list);
        fail(b": this function has no body");
    }
    f
}

fn find_target(d: usize, list: usize) -> usize {
    WAY.set(DIRECT);
    if definition(d) != FUNCTION {
        return function(F_BUILD, d, list);
    }
    if has(d, FOREIGN) {
        return foreign_target(d);
    }
    if attribute(d, b"rustc_intrinsic") != 0 && (D_BODY.at(d) == 0 || is_own_intrinsic(d)) {
        WAY.set(INTRINSIC);
        return d;
    }
    if d == language(b"drop_in_place") || d == language(b"drop_glue") {
        return function(F_DROP, list_at(list, 0), 0);
    }
    let owner = D_PARENT.at(d);
    if owner == 0 || definition(owner) != TRAIT {
        return function(F_BODY, d, list);
    }
    let count = parameter_count(owner);
    let arguments = list_before(list, count);
    let r = choose_exact(owner, arguments);
    if r == BY_IMPL {
        let own = CHOSEN_LIST.get();
        let mut member = member_with_kind(CHOSEN_IMPL.get(), D_NAME.at(d), FUNCTION);
        let mut inside = own;
        if member == 0 {
            let before = EXACT.get();
            EXACT.set(1);
            let waits = WAITING.get();
            member = general_member(CHOSEN_IMPL.get(), d);
            let general = CHOSEN_LIST.get();
            settle_waiting(waits, true);
            CHOSEN_LIST.set(general);
            WAITING.set(waits);
            EXACT.set(before);
            if member == 0 {
                return function(F_BODY, d, list);
            }
            inside = exact_list(resolved_list(CHOSEN_LIST.get()));
        }
        let m = mark_list();
        push_list(inside);
        push_list(list_behind(list, count));
        return function(F_BODY, member, new_list(m));
    }
    if r == BY_OBJECT {
        if D_BODY.at(d) != 0 && !is_dispatched(d) {
            return function(F_BODY, d, list);
        }
        WAY.set(BY_TABLE);
        return table_place(list_at(list, 0), d, list);
    }
    if r == BY_LANGUAGE {
        if owner == language(b"fn") {
            return function(F_CALL, 0, list);
        }
        if owner == language(b"fn_mut") {
            return function(F_CALL, 1, list);
        }
        if owner == language(b"fn_once") {
            return function(F_CALL, 2, list);
        }
        if owner == language(b"coroutine") {
            return function(F_RESUME, list_at(list, 0), list);
        }
        if is_name(D_NAME.at(d), b"clone") {
            return function(F_CLONE, list_at(list, 0), 0);
        }
        return function(F_BODY, d, list);
    }
    say_definition(d);
    say_types(list);
    fail(b": no function for this call")
}

pub fn resolved_method(of_trait: usize, name: &[u8], list: usize) -> usize {
    target_of(member_with_kind(of_trait, intern(name), FUNCTION), list)
}

// ------ Tables of methods for dyn types: drop, size, alignment, then the methods of the traits above and of the trait itself.
// So the table begins as that of the first trait above it. Tables of other traits above stand in front of it as addresses

const MAX_IN_TABLE: usize = 100000;
static IT_TRAIT: Table<MAX_IN_TABLE> = Table::new();
static IT_LIST: Table<MAX_IN_TABLE> = Table::new();
static IN_TABLE: Number = Number::new();

fn add_table_trait(of_trait: usize, arguments: usize) {
    for i in 0..IN_TABLE.get() {
        if IT_TRAIT.at(i) == of_trait && IT_LIST.at(i) == arguments {
            return;
        }
    }
    let mut q = traits_above(of_trait);
    while q > 1 {
        if Q_ITEM.at(q) == 0 {
            add_table_trait(Q_TRAIT.at(q), exact_list(put_in_list(Q_LIST.at(q), arguments)));
        }
        q = Q_NEXT.at(q);
    }
    let i = IN_TABLE.next();
    IT_TRAIT.put(i, of_trait);
    IT_LIST.put(i, arguments);
}

fn has_methods(of_trait: usize) -> bool {
    let mut d = D_FIRST.at(of_trait);
    while d != 0 {
        if is_dispatched(d) {
            return true;
        }
        d = D_NEXT.at(d);
    }
    false
}

// Puts what a table needs on the stack of lists, which keeps it while the work goes on: trait, arguments and the number of the
// address in front of the table, 0 if this table can be used for the trait itself
fn push_table(object: usize, t: usize) {
    if first_of(object) == 0 {
        return;
    }
    let m = mark_list();
    IN_TABLE.set(0);
    add_table_trait(first_of(object), exact_list(object_arguments(object, t)));
    for i in 0..IN_TABLE.get() {
        if has_methods(IT_TRAIT.at(i)) {
            push(IT_TRAIT.at(i));
            push(IT_LIST.at(i));
            push(0);
        }
    }
    let end = mark_list();
    let mut addresses = 0;
    let mut i = m + 3;
    while i < end {
        // the methods up to this trait are those of its own table, or not
        IN_TABLE.set(0);
        add_table_trait(stack_at(i), stack_at(i + 1));
        let mut at = m;
        let mut same = true;
        for j in 0..IN_TABLE.get() {
            if has_methods(IT_TRAIT.at(j)) {
                same = same && stack_at(at) == IT_TRAIT.at(j) && stack_at(at + 1) == IT_LIST.at(j);
                at += 3;
            }
        }
        if !same || at != i + 3 {
            addresses += 1;
            change_stack(i + 2, addresses);
        }
        i += 3;
    }
}

fn drop_table(m: usize) {
    while mark_list() > m {
        drop_last();
    }
}

// From the table of one dyn type to that of one with a trait above: 0 if it is the same, or the number of its address
pub fn way_up(from: usize, to: usize) -> usize {
    let m = mark_list();
    push_table(from, from);
    let mut result = 0;
    let mut i = m;
    while i < mark_list() {
        if first_of(to) == stack_at(i) && exact_list(object_arguments(to, from)) == stack_at(i + 1) {
            result = stack_at(i + 2);
        }
        i += 3;
    }
    drop_table(m);
    result
}

// Whether a method can be called through a table
fn is_dispatched(d: usize) -> bool {
    if definition(d) != FUNCTION || !has(d, HAS_SELF) || own_parameters(d) != 0 {
        return false;
    }
    let mut q = bounds_of(d);
    while q > 1 {
        if Q_TRAIT.at(q) == language(b"sized") && kind_of(first_part(Q_LIST.at(q))) == Y_PARAMETER && first_of(first_part(Q_LIST.at(q))) == 0 {
            return false;
        }
        q = Q_NEXT.at(q);
    }
    true
}

fn table_place(object: usize, d: usize, list: usize) -> usize {
    let owner = D_PARENT.at(d);
    let arguments = list_before(list, parameter_count(owner));
    IN_TABLE.set(0);
    add_table_trait(first_of(object), exact_list(object_arguments(object, object)));
    let mut place = 3;
    for i in 0..IN_TABLE.get() {
        let mut one = D_FIRST.at(IT_TRAIT.at(i));
        while one != 0 {
            if one == d && IT_TRAIT.at(i) == owner && IT_LIST.at(i) == arguments {
                return place;
            }
            if is_dispatched(one) {
                place += 1;
            }
            one = D_NEXT.at(one);
        }
    }
    say_definition(d);
    fail(b" is not in the table of methods")
}

const TABLE_HASHES: usize = 1048576;
static TABLE_HASH: Table<TABLE_HASHES> = Table::new();
static TB_TYPE: Table<4000000> = Table::new();
static TB_OBJECT: Table<4000000> = Table::new();
static TB_PLACE: Wide<4000000> = Wide::new();
static TB_NEXT: Table<4000000> = Table::new();
static TABLES: Number = Number::new();

// Address of the table for a type seen as a dyn type
pub fn method_table(t: usize, object: usize) -> usize {
    let plain = plain_object(object);
    let h = (t * 1000003 + plain) % TABLE_HASHES;
    let mut b = TABLE_HASH.at(h);
    while b != 0 {
        if TB_TYPE.at(b) == t && TB_OBJECT.at(b) == plain {
            return TB_PLACE.at(b);
        }
        b = TB_NEXT.at(b);
    }
    let m = mark_list();
    push_table(object, t);
    let end = mark_list();
    let mut entries = 3;
    let mut addresses = 0;
    let mut i = m;
    while i < end {
        let mut d = D_FIRST.at(stack_at(i));
        while d != 0 {
            if is_dispatched(d) {
                entries += 1;
            }
            d = D_NEXT.at(d);
        }
        addresses = larger(addresses, stack_at(i + 2));
        i += 3;
    }
    let place = new_data(8 * (addresses + entries), 8) + 8 * addresses;
    b = TABLES.next() + 1;
    limit(b, 4000000);
    TB_TYPE.put(b, t);
    TB_OBJECT.put(b, plain);
    TB_PLACE.put(b, place);
    TB_NEXT.put(b, TABLE_HASH.at(h));
    TABLE_HASH.put(h, b);
    let mut ends = function(F_NOTHING, 0, 0);
    if needs_drop(t) {
        ends = function(F_DROP, t, 0);
    }
    put_function(place, ends);
    put_number(place + 8, size_of(t), 8);
    put_number(place + 16, align_of(t), 8);
    let mut at = place + 24;
    i = m;
    while i < end {
        let mut d = D_FIRST.at(stack_at(i));
        while d != 0 {
            if is_dispatched(d) {
                if can_be_called(d, stack_at(i + 1)) {
                    put_function(at, table_function(d, stack_at(i + 1)));
                }
                at += 8;
            }
            d = D_NEXT.at(d);
        }
        if stack_at(i + 2) != 0 {
            let above = method_table(t, object_of(stack_at(i), stack_at(i + 1)));
            put_address(place - 8 * stack_at(i + 2), above);
        }
        i += 3;
    }
    drop_table(m);
    place
}

// Whether the conditions of a method hold for these arguments. If not, its place in the table stays empty
fn can_be_called(d: usize, list: usize) -> bool {
    let environment = ENVIRONMENT.get();
    let waits = WAITING.get();
    ENVIRONMENT.set(1);
    let mut q = bounds_of(d);
    let mut holds = true;
    while q > 1 && holds {
        holds = evaluate(Q_TRAIT.at(q), exact_list(put_in_list(Q_LIST.at(q), list))) != NOTHING;
        q = Q_NEXT.at(q);
    }
    ENVIRONMENT.set(environment);
    WAITING.set(waits);
    holds
}

fn table_function(d: usize, list: usize) -> usize {
    let f = target_of(d, list);
    if WAY.get() != DIRECT {
        fail(b"a dyn type behind a dyn type");
    }
    if kind_of(list_at(signature_of(d), 0)) == Y_PARAMETER {
        // Self itself: the caller has only a pointer to it
        return function(F_BY_POINTER, without_place(f), 0);
    }
    without_place(f)
}

// ------ Inputs and result of a function

// Inputs and result of an exact closure type
pub fn closure_types(t: usize) -> usize {
    exact_list(put_in_list(CL_SIGNATURE.at(first_of(t)), second_of(t)))
}

pub fn signature_types(f: usize) -> usize {
    let k = FUN_KIND.at(f) as usize;
    let of = FUN_OF.at(f);
    let list = FUN_LIST.at(f);
    if k == F_BODY || k == F_EXTERN || k == F_BUILD || k == F_THROUGH {
        return exact_list(put_in_list(signature_of(of), list));
    }
    if k == F_NAMED {
        return list;
    }
    if k == F_RESUME {
        let method = member_with_kind(language(b"coroutine"), intern(b"resume"), FUNCTION);
        return exact_list(put_in_list(signature_of(method), list));
    }
    let m = mark_list();
    if k == F_CALL {
        let t = list_at(list, 0);
        if of == 2 {
            push(t);
        } else {
            push(refer(t, of));
        }
        push(list_at(list, 1));
        if kind_of(t) == Y_CLOSURE {
            let l = closure_types(t);
            push(list_at(l, list_count(l) - 1));
        } else {
            call_inputs(t);
            let result = exact(CALL_RESULT.get());
            push(result);
        }
    } else if k == F_CLONE {
        push(refer(of, 0));
        push(of);
    } else if k == F_BY_POINTER {
        let l = signature_types(of);
        push(pointer(list_at(l, 0), 1));
        push_list(list_behind(l, 1));
    } else if k == F_PLACED {
        push_list(signature_types(of));
    } else if k == F_POINTER {
        push_list(closure_types(of));
    } else {
        fail(b"compiler: function without signature");
    }
    new_list(m)
}

pub static FLOOR: Number = Number::new(); // where the scopes of the function at work begin

pub fn new_inputs(l: usize) {
    let mut list = 0;
    for i in 0..list_count(l) - 1 {
        let t = list_at(l, i);
        list = argument_behind(list, variable(new_variable(t)), t);
    }
    let f = FUN.get();
    FUN_INPUTS.put(f, list);
    let result = list_at(l, list_count(l) - 1);
    FUN_RESULT.put(f, new_variable(result));
}

pub fn input(i: usize) -> usize {
    let mut a = FUN_INPUTS.at(FUN.get());
    for _n in 0..i {
        a = ARG_NEXT.at(a);
    }
    ARG_OPERAND.at(a)
}

pub fn result_place() -> usize {
    variable(FUN_RESULT.at(FUN.get()))
}

// ------ Calls

// Calls definition d with exact arguments. The operands are values, a value without fixed size is its place
pub fn call_definition(to: usize, d: usize, list: usize, arguments: usize, result: usize) {
    let f = target_of(d, list);
    let way = WAY.get();
    if way == INTRINSIC {
        lower_intrinsic(to, d, list, arguments, result);
        return;
    }
    if way == BY_TABLE {
        let first = ARG_OPERAND.at(arguments);
        let table = new_variable(Y_USIZE);
        let mut data = 0;
        if is_sized(ARG_TYPE.at(arguments)) {
            move_value(variable(table), behind_by(first, 8), Y_USIZE);
            data = kept(first, Y_USIZE);
        } else {
            move_value(variable(table), X_LENGTH.at(first), Y_USIZE);
            data = address(first);
        }
        let own = kept(new_operand(X_MEMORY, table, 8 * f), Y_USIZE);
        call(to, own, new_argument(data, Y_USIZE, ARG_NEXT.at(arguments)), result);
        return;
    }
    if arguments != 0 && !is_sized(ARG_TYPE.at(arguments)) {
        fail(b"a value without fixed size as argument");
    }
    call_function(to, f, arguments, result);
}

// ------ Functions that want to know the place of their call: #[track_caller]

pub fn wants_place(f: usize) -> bool {
    if FUN_KIND.at(f) as usize != F_BODY {
        return false;
    }
    let d = FUN_OF.at(f);
    if attribute(d, b"track_caller") != 0 {
        return true;
    }
    // what a trait says holds for its impls too
    let owner = D_PARENT.at(d);
    if definition(owner) != IMPL || D_NODE.at(owner) == 0 {
        return false;
    }
    let own = member_with_kind(Q_TRAIT.at(impl_bound(owner)), D_NAME.at(d), FUNCTION);
    own != 0 && attribute(own, b"track_caller") != 0
}

fn without_place(f: usize) -> usize {
    if wants_place(f) {
        return function(F_PLACED, f, 0);
    }
    f
}

pub fn call_function(to: usize, f: usize, arguments: usize, result: usize) {
    let mut list = arguments;
    if wants_place(f) {
        list = argument_behind(list, call_place(), Y_USIZE);
    }
    call(to, function_operand(f), list, result);
}

// The present place, or that of the call if this function wants to know it too
pub fn call_place() -> usize {
    let own = FUN_PLACE.at(FUN.get());
    if own != 0 {
        return variable(own);
    }
    location_data(PANIC_PLACE.get())
}

fn build_placed(f: usize) {
    let l = signature_types(FUN.get());
    new_inputs(l);
    PANIC_PLACE.set(place_of(D_TOKEN.at(FUN_OF.at(f))));
    call_function(result_place(), f, FUN_INPUTS.at(FUN.get()), list_at(l, list_count(l) - 1));
    finish_function();
}

pub fn is_callable(t: usize) -> bool {
    let k = kind_of(t);
    k == Y_ITEM || k == Y_FUNCTION || k == Y_CLOSURE
}

// Calls the function whose address is x, of this type
pub fn call_pointer(to: usize, t: usize, x: usize, arguments: usize, result: usize) {
    step(R_CALL, first_of(t) & 1, to, x, arguments, result);
}

// Calls the function, pointer or closure at a place with separate arguments
pub fn call_value(to: usize, t: usize, x: usize, arguments: usize, result: usize) {
    let k = kind_of(t);
    if k == Y_ITEM {
        call_definition(to, first_of(t), second_of(t), arguments, result);
    } else if k == Y_FUNCTION {
        call_pointer(to, t, kept(x, t), arguments, result);
    } else {
        let f = function(F_CLOSURE, first_of(t), second_of(t));
        call(to, function_operand(f), new_argument(address(x), Y_USIZE, arguments), result);
    }
}

// The parts of a tuple as arguments
pub fn spread(x: usize, t: usize) -> usize {
    let mut list = 0;
    let types = second_of(t);
    for i in 0..list_count(types) {
        list = argument_behind(list, behind_by(x, field_place(t, 0, i)), list_at(types, i));
    }
    list
}

// The address of a function or closure as a function pointer
pub fn function_pointer_of(t: usize) -> usize {
    if kind_of(t) == Y_CLOSURE {
        return function(F_POINTER, t, 0);
    }
    let f = target_of(first_of(t), second_of(t));
    if WAY.get() != DIRECT {
        return function(F_THROUGH, first_of(t), second_of(t));
    }
    without_place(f)
}

// ------ The functions that no program writes

pub fn finish_function() {
    finish_drops();
    step(R_RETURN, 0, 0, 0, 0, 0);
}

fn build_call(way: usize, list: usize) {
    let l = signature_types(FUN.get());
    new_inputs(l);
    let t = list_at(list, 0);
    let mut x = input(0);
    if way < 2 {
        x = pointed_by(x, t);
    } else if kind_of(t) != Y_CLOSURE || !takes_itself(first_of(t)) {
        hold(X_OF.at(x));
        full(X_OF.at(x));
    }
    let result = list_at(l, 2);
    call_value(result_place(), t, x, spread(input(1), list_at(list, 1)), result);
    end_scope(FLOOR.get());
    finish_function();
}

fn build_clone(t: usize) {
    new_inputs(signature_types(FUN.get()));
    let x = pointed_by(input(0), t);
    let to = result_place();
    if copies(t) {
        move_value(to, x, t);
    } else if kind_of(t) == Y_ARRAY {
        let of = first_of(t);
        let i = variable(new_variable(Y_USIZE));
        let from = new_variable(Y_USIZE);
        let place = new_variable(Y_USIZE);
        move_value(i, number(0), Y_USIZE);
        move_value(variable(from), address(x), Y_USIZE);
        move_value(variable(place), address(to), Y_USIZE);
        let again = new_label();
        let end = new_label();
        put_label(again);
        jump_if(compute_step(R_EQUAL, Y_USIZE, i, number(array_count(t))), end);
        clone_value(new_operand(X_MEMORY, place, 0), new_operand(X_MEMORY, from, 0), of);
        step(R_ADD, M_8, variable(from), variable(from), number(size_of(of)), 0);
        step(R_ADD, M_8, variable(place), variable(place), number(size_of(of)), 0);
        step(R_ADD, M_8, i, i, number(1), 0);
        jump(again);
        put_label(end);
    } else {
        let types = field_types(t, 0);
        for i in 0..list_count(types) {
            let at = field_place(t, 0, i);
            clone_value(behind_by(to, at), behind_by(x, at), list_at(types, i));
        }
    }
    finish_function();
}

fn clone_value(to: usize, x: usize, t: usize) {
    if copies(t) {
        move_value(to, x, t);
        return;
    }
    let f = resolved_method(language(b"clone"), b"clone", list_of(t));
    call_function(to, f, new_argument(address(x), refer(t, 0), 0), t);
}

// Whether an exact type is Copy
pub fn copies(t: usize) -> bool {
    if t <= LAST_SIMPLE {
        return true;
    }
    if needs_drop(t) {
        return false;
    }
    let environment = ENVIRONMENT.get();
    let before = EXACT.get();
    ENVIRONMENT.set(1);
    EXACT.set(1);
    let result = is_copy(t);
    ENVIRONMENT.set(environment);
    EXACT.set(before);
    result
}

fn build_by_pointer(f: usize) {
    let l = signature_types(FUN.get());
    let own = signature_types(f);
    new_inputs(l);
    let t = list_at(own, 0);
    let place = pointed_by(input(0), t);
    let list = new_argument(place, t, ARG_NEXT.at(FUN_INPUTS.at(FUN.get())));
    call(result_place(), function_operand(f), list, list_at(own, list_count(own) - 1));
    finish_function();
}

fn build_pointer(t: usize) {
    let l = signature_types(FUN.get());
    new_inputs(l);
    let f = function(F_CLOSURE, first_of(t), second_of(t));
    let list = new_argument(number(1), Y_USIZE, FUN_INPUTS.at(FUN.get()));
    call(result_place(), function_operand(f), list, list_at(l, list_count(l) - 1));
    finish_function();
}

fn build_case(d: usize) {
    let l = signature_types(FUN.get());
    new_inputs(l);
    let t = list_at(l, list_count(l) - 1);
    let mut variant = 0;
    if definition(d) == VARIANT {
        variant = d;
    }
    for i in 0..list_count(l) - 1 {
        move_value(behind_by(result_place(), field_place(t, variant, i)), input(i), list_at(l, i));
    }
    if variant != 0 {
        set_variant(result_place(), t, variant);
    }
    finish_function();
}

// Makes the steps of a function, if they are not there yet
pub fn build(f: usize) {
    if FUN_STATE.at(f) != 0 {
        return;
    }
    FUN_STATE.put(f, 1);
    let k = FUN_KIND.at(f) as usize;
    let of = FUN_OF.at(f);
    keep(FUN.get());
    keep(FLOOR.get());
    FLOOR.set(HOLDS.get());
    FUN.set(f);
    FUN_FIRST.put(f, 0);
    FUN_LAST.put(f, 0);
    FUN_VARIABLES.put(f, 0);
    if k == F_DROP {
        build_drop(of);
    } else if k == F_CALL {
        build_call(of, FUN_LIST.at(f));
    } else if k == F_CLONE {
        build_clone(of);
    } else if k == F_BY_POINTER {
        build_by_pointer(of);
    } else if k == F_THROUGH {
        let l = signature_types(f);
        new_inputs(l);
        call_definition(result_place(), of, FUN_LIST.at(f), FUN_INPUTS.at(f), list_at(l, list_count(l) - 1));
        finish_function();
    } else if k == F_PLACED {
        build_placed(of);
    } else if k == F_POINTER {
        build_pointer(of);
    } else if k == F_BUILD {
        build_case(of);
    } else if k == F_NOTHING {
        FUN_INPUTS.put(f, new_argument(variable(new_variable(Y_USIZE)), Y_USIZE, 0));
        step(R_RETURN, 0, 0, 0, 0, 0);
    } else if k != F_EXTERN && k != F_NAMED {
        lower_function(f);
    }
    HOLDS.set(FLOOR.get());
    FLOOR.set(take_kept());
    FUN.set(take_kept());
}
