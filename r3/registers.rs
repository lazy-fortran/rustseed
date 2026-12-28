// Where the variables of a function are: in a register, or in its frame below t7. Variables that live at different times share a place.
// A variable whose address is taken has a place of its own for the whole function
use crate::*;

const NEVER_SEEN: usize = 0;
static FROM: Table<MAX_VARIABLES> = Table::new(); // first and last step where it lives, 0: nowhere
static UNTIL: Table<MAX_VARIABLES> = Table::new();
static WEIGHT: Table<MAX_VARIABLES> = Table::new(); // how often it is used, more in loops
static USE_COUNT: Table<MAX_VARIABLES> = Table::new();
static SORT: Bytes<MAX_VARIABLES> = Bytes::new();
const IN_MEMORY: u8 = 1; // never in a register
const HAS_ADDRESS: u8 = 2;
const READ_FIRST: u8 = 4;
static REGISTER: Bytes<MAX_VARIABLES> = Bytes::new(); // 0: in the frame
static FRAME_PLACE: Table<MAX_VARIABLES> = Table::new(); // distance from t7 + MIDDLE
const MIDDLE: usize = 2147483648;

pub const FIRST_FREE: usize = 3; // t3 to t5 hold variables, a function gives them back as they were
const REGISTERS: usize = 3;

pub fn register_of(v: usize) -> usize {
    REGISTER.at(v) as usize
}

// The distance from t7, below 0 for own variables
pub fn frame_place(v: usize) -> usize {
    FRAME_PLACE.at(v).wrapping_sub(MIDDLE)
}

pub fn is_used(v: usize) -> bool {
    FROM.at(v) != NEVER_SEEN
}

// Its place in the frame holds its address, because the frame is only aligned to 8
pub fn is_apart(v: usize) -> bool {
    align_of(VAR_TYPE.at(v)) > 8
}

pub fn uses_of(v: usize) -> usize {
    USE_COUNT.at(v)
}

// ------ The steps in which a variable lives

static HERE_NOW: Number = Number::new(); // number of the step
static FACTOR: Number = Number::new();
const MAX_SEEN: usize = 20000000;
static SEEN: Table<MAX_SEEN> = Table::new(); // the variables in the order in which they begin
static SEEN_COUNT: Number = Number::new();

fn touch(v: usize, reads: bool) {
    let now = HERE_NOW.get();
    if FROM.at(v) == NEVER_SEEN {
        FROM.put(v, now);
        limit(SEEN_COUNT.get(), MAX_SEEN);
        SEEN.put(SEEN_COUNT.next(), v);
        if reads {
            SORT.put(v, SORT.at(v) | READ_FIRST);
        }
    }
    UNTIL.put(v, now);
    WEIGHT.put(v, WEIGHT.at(v) + FACTOR.get());
    USE_COUNT.put(v, USE_COUNT.at(v) + 1);
}

fn visit_operand(x: usize, form: usize, reads: bool) {
    let k = operand(x);
    let v = X_OF.at(x);
    if k == X_VARIABLE {
        let own = form_of(VAR_TYPE.at(v));
        if own == EMPTY || form == EMPTY {
            return;
        }
        touch(v, reads || X_LOW.at(x) != 0 || form != own);
        if X_LOW.at(x) != 0 || own >= PIECE || own == M_16 || width_of_form(own) != width_of_form(form) {
            SORT.put(v, SORT.at(v) | IN_MEMORY);
        }
    } else if k == X_MEMORY {
        touch(v, true);
        if form_of(VAR_TYPE.at(v)) != M_8 {
            SORT.put(v, SORT.at(v) | IN_MEMORY);
        }
    } else if k == X_ADDRESS {
        if operand(v) == X_VARIABLE {
            if form_of(VAR_TYPE.at(X_OF.at(v))) != EMPTY {
                touch(X_OF.at(v), true);
                SORT.put(X_OF.at(v), SORT.at(X_OF.at(v)) | IN_MEMORY | HAS_ADDRESS);
            }
        } else {
            visit_operand(v, M_8, true);
        }
    }
}

fn visit_step(r: usize, f: usize) {
    let k = R_KIND.at(r) as usize;
    let form = R_FORM.at(r) as usize;
    let to = R_TO.at(r);
    let a = R_A.at(r);
    let b = R_B.at(r);
    let mut result = form;
    if k == R_MOVE || k == R_FRESH {
        visit_operand(a, form_of(b), true);
        result = form_of(b);
    } else if k <= R_LAST_SIGNED {
        visit_operand(a, form, true);
        let shift = k & 15 == R_SHL || k & 15 == R_SHR;
        if shift && operand(b) == X_VARIABLE && X_LOW.at(b) == 0 && form_of(VAR_TYPE.at(X_OF.at(b))) != EMPTY {
            touch(X_OF.at(b), true); // the low bits count
        } else {
            visit_operand(b, form, true);
        }
        if k & 15 >= R_EQUAL {
            result = M_1;
        }
    } else if k == R_NEGATE || k == R_INVERT {
        visit_operand(a, form, true);
    } else if k == R_CONVERT {
        visit_operand(a, form_of(b), true);
        result = form_of(R_C.at(r));
    } else if k == R_COPY {
        visit_operand(a, M_8, true);
        visit_operand(b, M_8, true);
        visit_operand(to, M_8, true);
        return;
    } else if k == R_FILL {
        visit_operand(a, M_8, true);
        visit_operand(b, M_1, true);
        visit_operand(R_C.at(r), M_8, true);
        return;
    } else if k == R_IF || k == R_UNLESS {
        visit_operand(a, M_1, true);
        return;
    } else if k == R_CALL || k == R_HELP {
        if k == R_CALL {
            visit_operand(a, M_8, true);
        }
        let mut i = b;
        while i != 0 {
            visit_operand(ARG_OPERAND.at(i), form_of(ARG_TYPE.at(i)), true);
            i = ARG_NEXT.at(i);
        }
        result = form_of(R_C.at(r));
    } else if k == R_RETURN {
        if FUN_RESULT.at(f) != 0 && form_of(VAR_TYPE.at(FUN_RESULT.at(f))) != EMPTY {
            touch(FUN_RESULT.at(f), true);
        }
        return;
    } else {
        return;
    }
    if to != 0 {
        visit_operand(to, result, false);
    }
}

// ------ Loops: jumps backwards from step LOOP_UNTIL to step LOOP_FROM

const MOST_LOOPS: usize = 1000000;
static LOOP_FROM: Table<MOST_LOOPS> = Table::new();
static LOOP_UNTIL: Table<MOST_LOOPS> = Table::new();
static LOOP_COUNT: Number = Number::new();
static LABEL_AT: Table<200000000> = Table::new();
static STARTS: Bytes<200000000> = Bytes::new(); // loops that start or end with this step, as long as nobody has counted them
static ENDS: Bytes<200000000> = Bytes::new();

fn find_loops(f: usize) {
    LOOP_COUNT.set(0);
    let mut now = 1;
    let mut r = first_step(f);
    while r != 0 {
        now += 1;
        let k = R_KIND.at(r) as usize;
        let mut l = 0;
        if k == R_LABEL {
            LABEL_AT.put(R_A.at(r), now);
        } else if k == R_JUMP {
            l = R_A.at(r);
        } else if k == R_IF || k == R_UNLESS {
            l = R_B.at(r);
        }
        if l != 0 && LABEL_AT.at(l) != 0 {
            limit(LOOP_COUNT.get(), MOST_LOOPS);
            LOOP_FROM.put(LOOP_COUNT.get(), LABEL_AT.at(l));
            LOOP_UNTIL.put(LOOP_COUNT.next(), now);
            STARTS.put(LABEL_AT.at(l), 1);
            ENDS.put(now, 1);
        }
        r = R_NEXT.at(r);
    }
}

// A use inside a loop counts eight times
fn count_loops(now: usize) {
    if STARTS.at(now) != 0 && FACTOR.get() < 512 {
        FACTOR.set(FACTOR.get() * 8);
    }
    if now > 0 && ENDS.at(now - 1) != 0 && FACTOR.get() > 1 {
        FACTOR.set(FACTOR.get() / 8);
        ENDS.put(now - 1, 0);
    }
    STARTS.put(now, 0);
}

// What enters a loop with a value has to keep it until the loop ends
fn extend(v: usize) {
    let mut again = true;
    while again {
        again = false;
        for i in 0..LOOP_COUNT.get() {
            let start = LOOP_FROM.at(i);
            let end = LOOP_UNTIL.at(i);
            if FROM.at(v) <= end && UNTIL.at(v) >= start && (FROM.at(v) < start || SORT.at(v) & READ_FIRST != 0) {
                if UNTIL.at(v) < end {
                    UNTIL.put(v, end);
                    again = true;
                }
                if FROM.at(v) > start {
                    FROM.put(v, start);
                    again = true;
                }
            }
        }
    }
}

// ------ Places

static ROOM: Number = Number::new(); // bytes of the frame
const MAX_FREE: usize = 4096;
static FREE_PLACE: Table<MAX_FREE> = Table::new(); // places that were given, with the step until which they are taken
static FREE_SIZE: Table<MAX_FREE> = Table::new();
static FREE_UNTIL: Table<MAX_FREE> = Table::new();
static FREE_TOTAL: Number = Number::new();
static HOLDS_NOW: Table<8> = Table::new(); // the variable in each register

pub fn more_room(size: usize) -> usize {
    ROOM.set(ROOM.get() + round_up(size, 8));
    MIDDLE - ROOM.get()
}

pub fn room() -> usize {
    ROOM.get()
}

fn shared_room(size: usize, from: usize, until: usize) -> usize {
    let whole = round_up(size, 8);
    for i in 0..FREE_TOTAL.get() {
        if FREE_SIZE.at(i) == whole && FREE_UNTIL.at(i) < from {
            FREE_UNTIL.put(i, until);
            return FREE_PLACE.at(i);
        }
    }
    let place = more_room(whole);
    if FREE_TOTAL.get() < MAX_FREE {
        FREE_PLACE.put(FREE_TOTAL.get(), place);
        FREE_SIZE.put(FREE_TOTAL.get(), whole);
        FREE_UNTIL.put(FREE_TOTAL.next(), until);
    }
    place
}

// Gives v a register, perhaps that of a variable which needs it less
fn try_register(v: usize) {
    let mut worst = 0;
    for r in FIRST_FREE..FIRST_FREE + REGISTERS {
        let other = HOLDS_NOW.at(r);
        if other == 0 || UNTIL.at(other) < FROM.at(v) {
            REGISTER.put(v, r as u8);
            HOLDS_NOW.put(r, v);
            return;
        }
        if worst == 0 || lighter(other, HOLDS_NOW.at(worst)) {
            worst = r;
        }
    }
    if FROM.at(HOLDS_NOW.at(worst)) <= FROM.at(v) && lighter(HOLDS_NOW.at(worst), v) {
        REGISTER.put(HOLDS_NOW.at(worst), 0);
        REGISTER.put(v, worst as u8);
        HOLDS_NOW.put(worst, v);
    }
}

// Whether a is used less than b for the time in which it takes the register
fn lighter(a: usize, b: usize) -> bool {
    WEIGHT.at(a) * (UNTIL.at(b) - FROM.at(b) + 2) < WEIGHT.at(b) * (UNTIL.at(a) - FROM.at(a) + 2)
}

static IS_SAVED: Bytes<8> = Bytes::new(); // registers that this function uses
static SAVED_AT: Table<8> = Table::new();

pub fn is_saved(r: usize) -> bool {
    IS_SAVED.at(r) != 0
}

pub fn saved_at(r: usize) -> usize {
    SAVED_AT.at(r).wrapping_sub(MIDDLE)
}

// Before a function is written
pub fn place_variables(f: usize) {
    let mut v = FUN_VARIABLES.at(f);
    while v != 0 {
        FROM.put(v, NEVER_SEEN);
        WEIGHT.put(v, 0);
        USE_COUNT.put(v, 0);
        SORT.put(v, 0);
        REGISTER.put(v, 0);
        v = VAR_NEXT.at(v);
    }
    ROOM.set(0);
    SEEN_COUNT.set(0);
    FREE_TOTAL.set(0);
    HERE_NOW.set(1);
    FACTOR.set(1);
    find_loops(f);
    let mut a = FUN_INPUTS.at(f);
    while a != 0 {
        if form_of(ARG_TYPE.at(a)) != EMPTY {
            visit_operand(ARG_OPERAND.at(a), form_of(ARG_TYPE.at(a)), false);
        }
        a = ARG_NEXT.at(a);
    }
    let mut r = first_step(f);
    while r != 0 {
        HERE_NOW.next();
        count_loops(HERE_NOW.get());
        visit_step(r, f);
        r = R_NEXT.at(r);
    }
    ENDS.put(HERE_NOW.get(), 0);
    choose_places();
}

fn choose_places() {
    for r in 0..8 {
        HOLDS_NOW.put(r, 0);
        IS_SAVED.put(r, 0);
    }
    if LOOP_COUNT.get() > 0 {
        for i in 0..SEEN_COUNT.get() {
            extend(SEEN.at(i));
        }
    }
    let end = HERE_NOW.get();
    for i in 0..SEEN_COUNT.get() {
        let v = SEEN.at(i);
        if SORT.at(v) & HAS_ADDRESS != 0 {
            FROM.put(v, 1);
            UNTIL.put(v, end);
        }
        if SORT.at(v) & IN_MEMORY == 0 && USE_COUNT.at(v) > 1 {
            try_register(v);
        }
    }
    // a register that is hardly used costs more than it gives
    for r in FIRST_FREE..FIRST_FREE + REGISTERS {
        let mut sum = 0;
        for i in 0..SEEN_COUNT.get() {
            if register_of(SEEN.at(i)) == r {
                sum += WEIGHT.at(SEEN.at(i));
            }
        }
        for i in 0..SEEN_COUNT.get() {
            if register_of(SEEN.at(i)) == r && sum < 4 {
                REGISTER.put(SEEN.at(i), 0);
            }
        }
        if sum >= 4 {
            IS_SAVED.put(r, 1);
            SAVED_AT.put(r, more_room(8));
        }
    }
    for i in 0..SEEN_COUNT.get() {
        let v = SEEN.at(i);
        if register_of(v) == 0 {
            if is_apart(v) {
                FRAME_PLACE.put(v, more_room(8));
            } else {
                FRAME_PLACE.put(v, shared_room(size_of(VAR_TYPE.at(v)), FROM.at(v), UNTIL.at(v)));
            }
        }
    }
}

// An input that the caller has put behind the frame
pub fn place_input(v: usize, distance: usize) {
    FRAME_PLACE.put(v, MIDDLE + distance);
}
