// gen { ... yield v; ... } and other closures that yield. The value is the state of the work between two yields: a number, what the
// closure holds, and the variables of its body. The number is 0 before the start, 2 at the end and 4, 6, ... at the yields. One more
// than that asks for the end: what is alive at this place is dropped.
// The function for resume is lowered as any other one. Then its variables are moved to the state, and it begins with a jump
use crate::*;

const ENDED: usize = 2;

pub fn is_generator(t: usize) -> bool {
    kind_of(t) == Y_CLOSURE && CL_YIELD.at(first_of(t)) != 0
}

pub fn in_generator() -> bool {
    FUN_KIND.at(FUN.get()) as usize == F_RESUME
}

// The number at the begin of the state, in the function for resume
fn progress() -> usize {
    new_operand(X_MEMORY, X_OF.at(input(0)), 0)
}

fn state_type() -> usize {
    VAR_TYPE.at(FUN_RESULT.at(FUN.get()))
}

fn state_variant(name: &[u8]) -> usize {
    first_named(first_of(state_type()), intern(name))
}

// Where return puts its value
pub fn return_place() -> usize {
    if in_generator() {
        return behind_by(result_place(), field_place(state_type(), state_variant(b"Complete"), 0));
    }
    result_place()
}

pub fn leave_function() {
    if in_generator() {
        set_variant(result_place(), state_type(), state_variant(b"Complete"));
        move_value(progress(), number(ENDED), Y_USIZE);
    }
    step(R_RETURN, 0, 0, 0, 0, 0);
}

pub fn yield_place() -> usize {
    behind_by(result_place(), field_place(state_type(), state_variant(b"Yielded"), 0))
}

pub fn lower_yield() {
    set_variant(result_place(), state_type(), state_variant(b"Yielded"));
    step(R_YIELD, 0, 0, 0, 0, 0);
    leave_if_unwanted();
}

pub fn leave_if_unwanted() {
    let last = compute_step(R_AND, Y_USIZE, progress(), number(1));
    let on = new_label();
    jump_if(compute_step(R_EQUAL, Y_USIZE, last, number(0)), on);
    drop_to(FLOOR.get());
    leave_function();
    put_label(on);
}

// ------ The state

static STATE_PLACE: Wide<MAX_VARIABLES> = Wide::new(); // of a variable. Before that the only block of steps with it, or MANY_BLOCKS
const MANY_BLOCKS: usize = 1 << 40;
const OUTSIDE: usize = 1 << 41; // stays a variable of the function
static BLOCK: Number = Number::new();
static STATE_SIZE: Number = Number::new();
static STATE_ALIGN: Number = Number::new();

fn meet(v: usize, block: usize) {
    if STATE_PLACE.at(v) == 0 {
        STATE_PLACE.put(v, block);
    } else if STATE_PLACE.at(v) != block && STATE_PLACE.at(v) != OUTSIDE {
        STATE_PLACE.put(v, MANY_BLOCKS);
    }
}

fn meet_operand(x: usize) {
    let k = operand(x);
    if k == X_ADDRESS && operand(X_OF.at(x)) == X_VARIABLE {
        meet(X_OF.at(X_OF.at(x)), MANY_BLOCKS);
    } else if k == X_ADDRESS {
        meet_operand(X_OF.at(x));
    } else if k == X_VARIABLE || k == X_MEMORY {
        meet(X_OF.at(x), BLOCK.get());
    }
}

fn in_state(v: usize) -> bool {
    STATE_PLACE.at(v) < OUTSIDE
}

fn carried(x: usize) -> usize {
    let k = operand(x);
    if k == X_ADDRESS {
        return address(carried(X_OF.at(x)));
    }
    if k != X_VARIABLE && k != X_MEMORY || !in_state(X_OF.at(x)) {
        return x;
    }
    let v = X_OF.at(x);
    let mut y = new_operand(X_MEMORY, X_OF.at(input(0)), STATE_PLACE.at(v));
    if k == X_VARIABLE {
        X_LOW.put(y, STATE_PLACE.at(v) + X_LOW.at(x));
    } else {
        let own = new_variable(VAR_TYPE.at(v));
        move_value(variable(own), y, VAR_TYPE.at(v));
        y = new_operand(X_MEMORY, own, X_LOW.at(x));
    }
    X_HIGH.put(y, X_HIGH.at(x));
    y
}

const MEET: usize = 0;
const MOVE_TO_STATE: usize = 1;

fn look_at(x: usize, way: usize) -> usize {
    if x != 0 && way == MOVE_TO_STATE {
        return carried(x);
    }
    if x != 0 {
        meet_operand(x);
    }
    x
}

// Does it for all operands of a step
fn look_at_step(r: usize, way: usize) {
    let k = R_KIND.at(r) as usize;
    if k == R_LABEL || k == R_JUMP || k == R_RETURN || k == R_NEVER || k == R_YIELD {
        return;
    }
    if k == R_CALL || k == R_HELP {
        let mut list = 0;
        let mut a = R_B.at(r);
        while a != 0 {
            let x = ARG_OPERAND.at(a);
            if way == MEET {
                meet_operand(x);
            } else {
                list = argument_behind(list, carried(x), ARG_TYPE.at(a));
            }
            a = ARG_NEXT.at(a);
        }
        if way == MOVE_TO_STATE {
            R_B.put(r, list);
        }
    }
    if k != R_HELP {
        R_A.put(r, look_at(R_A.at(r), way));
    }
    if k <= R_LAST_SIGNED && k != R_MOVE || k == R_COPY || k == R_FILL {
        R_B.put(r, look_at(R_B.at(r), way));
    }
    if k == R_FILL {
        R_C.put(r, look_at(R_C.at(r), way));
    }
    R_TO.put(r, look_at(R_TO.at(r), way));
}

// held: the variable with what the closure holds. It comes first
pub fn make_state(held: usize) {
    let f = FUN.get();
    let mut v = FUN_VARIABLES.at(f);
    while v != 0 {
        STATE_PLACE.put(v, 0);
        v = VAR_NEXT.at(v);
    }
    let mut a = FUN_INPUTS.at(f);
    while a != 0 {
        STATE_PLACE.put(X_OF.at(ARG_OPERAND.at(a)), OUTSIDE);
        a = ARG_NEXT.at(a);
    }
    STATE_PLACE.put(FUN_RESULT.at(f), OUTSIDE);
    STATE_PLACE.put(held, MANY_BLOCKS);
    BLOCK.set(1);
    let first = FUN_FIRST.at(f);
    let mut yields = 0;
    let mut r = first;
    while r != 0 {
        let k = R_KIND.at(r) as usize;
        if k == R_LABEL || k == R_YIELD {
            BLOCK.next();
            yields += (k == R_YIELD) as usize;
        }
        look_at_step(r, MEET);
        r = R_NEXT.at(r);
    }
    STATE_SIZE.set(8);
    STATE_ALIGN.set(8);
    give_place(held);
    v = FUN_VARIABLES.at(f);
    while v != 0 {
        if v != held && STATE_PLACE.at(v) == MANY_BLOCKS {
            give_place(v);
        } else if v != held {
            STATE_PLACE.put(v, OUTSIDE);
        }
        v = VAR_NEXT.at(v);
    }
    FUN_FIRST.put(f, 0);
    FUN_LAST.put(f, 0);
    begin_state(first, yields);
}

fn give_place(v: usize) {
    let t = VAR_TYPE.at(v);
    if t == Y_NEVER {
        STATE_PLACE.put(v, OUTSIDE);
        return;
    }
    let at = round_up(STATE_SIZE.get(), align_of(t));
    STATE_PLACE.put(v, at);
    STATE_SIZE.set(at + size_of(t));
    STATE_ALIGN.set(larger(STATE_ALIGN.get(), align_of(t)));
}

// Writes the steps again, now with the jumps to the yields in front
fn begin_state(first: usize, yields: usize) {
    let start = new_label();
    let place = compute_step(R_SHR, Y_USIZE, progress(), number(1));
    jump_if(compute_step(R_EQUAL, Y_USIZE, place, number(0)), start);
    let labels = new_labels(yields);
    for i in 0..yields {
        jump_if(compute_step(R_EQUAL, Y_USIZE, place, number(ENDED / 2 + 1 + i)), labels + i);
    }
    // it has ended already
    if size_of(first_part(list_behind(second_of(state_type()), 1))) == 0 {
        set_variant(result_place(), state_type(), state_variant(b"Complete"));
        step(R_RETURN, 0, 0, 0, 0, 0);
    } else {
        help(0, H_ABORT, 0, unit());
    }
    put_label(start);
    let mut passed = 0;
    let mut r = first;
    while r != 0 {
        let after = R_NEXT.at(r);
        if R_KIND.at(r) as usize == R_YIELD {
            move_value(progress(), number(ENDED + 2 + 2 * passed), Y_USIZE);
            step(R_RETURN, 0, 0, 0, 0, 0);
            put_label(labels + passed);
            passed += 1;
        } else {
            look_at_step(r, MOVE_TO_STATE);
            step(R_KIND.at(r) as usize, R_FORM.at(r) as usize, R_TO.at(r), R_A.at(r), R_B.at(r), R_C.at(r));
        }
        r = after;
    }
}

fn new_labels(n: usize) -> usize {
    let first = new_label();
    for _i in 1..n {
        new_label();
    }
    first
}

// ------ Its type

fn resume_function(t: usize) -> usize {
    let l = closure_types(t);
    let mut with = unit();
    if list_count(l) > 1 {
        with = list_at(l, 0);
    }
    function(F_RESUME, t, list_of_two(t, with))
}

// Size and alignment follow from the function. Returns where the closure keeps what it holds
pub fn lay_out_generator(t: usize) -> usize {
    build(resume_function(t));
    let size = GENERATOR_SIZE.at(t);
    if size == 0 {
        fail(b"compiler: size of a generator is needed too early");
    }
    GENERATOR_HELD.at(t)
}

pub static GENERATOR_SIZE: Table<MAX_SIZED> = Table::new();
pub static GENERATOR_ALIGN: Table<MAX_SIZED> = Table::new();
static GENERATOR_HELD: Table<MAX_SIZED> = Table::new();

pub fn keep_state(t: usize, held: usize) {
    GENERATOR_ALIGN.put(t, STATE_ALIGN.get());
    GENERATOR_SIZE.put(t, round_up(STATE_SIZE.get(), STATE_ALIGN.get()));
    GENERATOR_HELD.put(t, STATE_PLACE.at(held));
}

// Lets the function drop what is alive
pub fn drop_generator(place: usize, t: usize) {
    let end = new_label();
    jump_if(compute_step(R_EQUAL, Y_USIZE, place, number(ENDED)), end);
    step(R_ADD, M_8, place, place, number(1), 0);
    let f = resume_function(t);
    let l = signature_types(f);
    let with = new_argument(variable(new_variable(list_at(l, 1))), list_at(l, 1), 0);
    let result = list_at(l, 2);
    call_function(variable(new_variable(result)), f, new_argument(address(place), list_at(l, 0), with), result);
    put_label(end);
}
