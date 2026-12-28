// Threads, their own values, and locks. A lock is a number on which the kernel lets a thread wait
use crate::loading::end_variables;
use crate::memory::{leave_store, pages, Store};
use crate::processor::{leave_thread, set_thread_pointer, start_thread, thread_data, thread_pointer};
use crate::*;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};

const KEYS: usize = 1024;

// Everything about a thread. The thread pointer of the processor is its address
#[repr(C)]
pub struct Thread {
    own: *mut Thread, // the kernel and the processor do not need it, thread_pointer reads it
    data: usize, // where a program by R3 has its data: a function that is called by C code or by Linux takes it from here
    errno: i32,
    number: AtomicU32, // of the kernel, 0 when it has ended
    pub store: *mut Store,
    run: Option<extern "C" fn(Address) -> Address>,
    argument: Address,
    result: Address,
    stack: usize, // its lowest address, and the memory from there on
    stack_size: usize,
    guard_size: usize,
    state: AtomicU32, // see below
    values: [Address; KEYS],
    pub variables: *mut Address, // see loading.rs
    objects: *mut Object,
}
const JOINABLE: u32 = 0;
const DETACHED: u32 = 1; // it gives back its own stack
const ENDED: u32 = 2;

static mut MAIN: Thread = Thread {
    own: null_mut(),
    data: 0,
    errno: 0,
    number: AtomicU32::new(0),
    store: null_mut(),
    run: None,
    argument: null_mut(),
    result: null_mut(),
    stack: 0,
    stack_size: 0,
    guard_size: 0,
    state: AtomicU32::new(JOINABLE),
    values: [null_mut(); KEYS],
    variables: null_mut(),
    objects: null_mut(),
};

pub unsafe fn own_thread() -> *mut Thread {
    thread_pointer()
}

#[no_mangle]
pub unsafe extern "C" fn __errno_location() -> *mut i32 {
    &mut (*own_thread()).errno
}

const PAGE: usize = 4096;

pub unsafe fn begin_main(stack: usize) {
    let main = core::ptr::addr_of_mut!(MAIN);
    (*main).own = main;
    (*main).data = thread_data();
    set_thread_pointer(main);
    (*main).number.store(kernel(186, &[]) as u32, Relaxed);
    let mut limits = [0usize; 2];
    kernel(97, &[3, limits.as_mut_ptr() as usize]);
    if limits[0] > 1 << 30 {
        limits[0] = 1 << 30;
    }
    let end = (stack + PAGE - 1) & !(PAGE - 1);
    (*main).stack = end - (limits[0] & !(PAGE - 1));
    (*main).stack_size = end - (*main).stack;
}

// ------ Waiting

unsafe fn wait(on: &AtomicU32, value: u32, until: *const [i64; 2], clock: usize) -> isize {
    // FUTEX_WAIT_BITSET, private, with an absolute time
    kernel(202, &[on as *const _ as usize, 9 | 128 | clock, value as usize, until as usize, 0, 0xffffffff])
}

unsafe fn wake(on: &AtomicU32, most: usize) {
    kernel(202, &[on as *const _ as usize, 1 | 128, most]);
}

// 0: free, 1: taken, 2: taken and others wait
pub struct Lock(AtomicU32);

impl Lock {
    pub const fn new() -> Lock {
        Lock(AtomicU32::new(0))
    }
    pub unsafe fn lock(&self) {
        lock(&self.0)
    }
    pub unsafe fn unlock(&self) {
        unlock(&self.0)
    }
}

unsafe fn lock(on: &AtomicU32) {
    if on.compare_exchange(0, 1, Acquire, Relaxed).is_ok() {
        return;
    }
    while on.swap(2, Acquire) != 0 {
        wait(on, 2, core::ptr::null(), 0);
    }
}

unsafe fn unlock(on: &AtomicU32) {
    if on.swap(0, Release) == 2 {
        wake(on, 1);
    }
}

// ------ Mutexes, as programs hold them. All zeros is a free one

#[repr(C)]
pub struct Mutex {
    lock: AtomicU32,
    owner: AtomicU32,
    count: u32,
    kind: i32,
}
const RECURSIVE: i32 = 1;
const CHECKED: i32 = 2;

#[no_mangle]
pub unsafe extern "C" fn pthread_mutex_init(mutex: *mut Mutex, kind: *const i32) -> i32 {
    let kind = if kind.is_null() { 0 } else { *kind };
    mutex.write(Mutex { lock: AtomicU32::new(0), owner: AtomicU32::new(0), count: 0, kind });
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_mutex_destroy(_mutex: *mut Mutex) -> i32 {
    0
}

// A mutex with a kind knows its owner. The answer, or -1 if the lock has to be taken
unsafe fn try_own(mutex: *mut Mutex, own: u32) -> i32 {
    if (*mutex).kind == 0 || (*mutex).owner.load(Relaxed) != own {
        return -1;
    }
    if (*mutex).kind == CHECKED {
        return EDEADLK;
    }
    (*mutex).count += 1;
    0
}

pub unsafe fn number_of(thread: *mut Thread) -> usize {
    (*thread).number.load(Relaxed) as usize
}

unsafe fn number() -> u32 {
    (*own_thread()).number.load(Relaxed)
}

#[no_mangle]
pub unsafe extern "C" fn pthread_mutex_lock(mutex: *mut Mutex) -> i32 {
    let own = number();
    let answer = try_own(mutex, own);
    if answer >= 0 {
        return answer;
    }
    lock(&(*mutex).lock);
    (*mutex).owner.store(own, Relaxed);
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_mutex_trylock(mutex: *mut Mutex) -> i32 {
    let own = number();
    if (*mutex).kind == RECURSIVE && try_own(mutex, own) == 0 {
        return 0;
    }
    if (*mutex).lock.compare_exchange(0, 1, Acquire, Relaxed).is_err() {
        return EBUSY;
    }
    (*mutex).owner.store(own, Relaxed);
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_mutex_unlock(mutex: *mut Mutex) -> i32 {
    if (*mutex).count > 0 {
        (*mutex).count -= 1;
        return 0;
    }
    (*mutex).owner.store(0, Relaxed);
    unlock(&(*mutex).lock);
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_mutexattr_init(kind: *mut i32) -> i32 {
    *kind = 0;
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_mutexattr_destroy(_kind: *mut i32) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_mutexattr_settype(kind: *mut i32, value: i32) -> i32 {
    *kind = value;
    0
}

// ------ Conditions: a number that grows with every signal

#[repr(C)]
pub struct Condition {
    signals: AtomicU32,
    clock: i32,
}

#[no_mangle]
pub unsafe extern "C" fn pthread_cond_init(condition: *mut Condition, clock: *const i32) -> i32 {
    let clock = if clock.is_null() { 0 } else { *clock };
    condition.write(Condition { signals: AtomicU32::new(0), clock });
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_cond_destroy(_condition: *mut Condition) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_condattr_init(clock: *mut i32) -> i32 {
    *clock = 0;
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_condattr_destroy(_clock: *mut i32) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_condattr_setclock(clock: *mut i32, value: i32) -> i32 {
    *clock = value;
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_cond_timedwait(condition: *mut Condition, mutex: *mut Mutex, until: *const [i64; 2]) -> i32 {
    let before = (*condition).signals.load(Acquire);
    pthread_mutex_unlock(mutex);
    // the kernel takes the clock of the day only on demand
    let clock = if (*condition).clock == 0 { 256 } else { 0 };
    let answer = wait(&(*condition).signals, before, until, clock);
    pthread_mutex_lock(mutex);
    if answer == -(ETIMEDOUT as isize) { ETIMEDOUT } else { 0 }
}

#[no_mangle]
pub unsafe extern "C" fn pthread_cond_wait(condition: *mut Condition, mutex: *mut Mutex) -> i32 {
    pthread_cond_timedwait(condition, mutex, core::ptr::null())
}

#[no_mangle]
pub unsafe extern "C" fn pthread_cond_signal(condition: *mut Condition) -> i32 {
    (*condition).signals.fetch_add(1, Release);
    wake(&(*condition).signals, 1);
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_cond_broadcast(condition: *mut Condition) -> i32 {
    (*condition).signals.fetch_add(1, Release);
    wake(&(*condition).signals, i32::MAX as usize);
    0
}

// ------ Locks for one writer or many readers: the number of readers, or WRITER

#[repr(C)]
pub struct ReadWrite {
    state: AtomicU32,
    waiting: AtomicU32,
}
const WRITER: u32 = u32::MAX;

#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_init(lock: *mut ReadWrite, _attributes: usize) -> i32 {
    lock.write(ReadWrite { state: AtomicU32::new(0), waiting: AtomicU32::new(0) });
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_destroy(_lock: *mut ReadWrite) -> i32 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_tryrdlock(lock: *mut ReadWrite) -> i32 {
    let mut now = (*lock).state.load(Relaxed);
    loop {
        if now >= WRITER - 1 {
            return EBUSY;
        }
        match (*lock).state.compare_exchange(now, now + 1, Acquire, Relaxed) {
            Ok(_) => return 0,
            Err(other) => now = other,
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_trywrlock(lock: *mut ReadWrite) -> i32 {
    if (*lock).state.compare_exchange(0, WRITER, Acquire, Relaxed).is_ok() { 0 } else { EBUSY }
}

unsafe fn until_free(lock: *mut ReadWrite, attempt: unsafe extern "C" fn(*mut ReadWrite) -> i32) -> i32 {
    while attempt(lock) != 0 {
        (*lock).waiting.fetch_add(1, SeqCst);
        let now = (*lock).state.load(SeqCst);
        if now != 0 {
            wait(&(*lock).state, now, core::ptr::null(), 0);
        }
        (*lock).waiting.fetch_sub(1, SeqCst);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_rdlock(lock: *mut ReadWrite) -> i32 {
    until_free(lock, pthread_rwlock_tryrdlock)
}
#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_wrlock(lock: *mut ReadWrite) -> i32 {
    until_free(lock, pthread_rwlock_trywrlock)
}

#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_unlock(lock: *mut ReadWrite) -> i32 {
    let free = if (*lock).state.load(Relaxed) == WRITER {
        (*lock).state.store(0, SeqCst);
        true
    } else {
        (*lock).state.fetch_sub(1, SeqCst) == 1
    };
    if free && (*lock).waiting.load(SeqCst) != 0 {
        wake(&(*lock).state, i32::MAX as usize);
    }
    0
}

// ------ Values that each thread has for itself

type AtEnd = Option<unsafe extern "C" fn(Address)>;
static KEYS_USED: AtomicUsize = AtomicUsize::new(1); // some programs take 0 for none
static mut AT_END: [AtEnd; KEYS] = [None; KEYS];

#[no_mangle]
pub unsafe extern "C" fn pthread_key_create(key: *mut u32, at_end: AtEnd) -> i32 {
    let own = KEYS_USED.fetch_add(1, SeqCst);
    if own >= KEYS {
        return EAGAIN;
    }
    AT_END[own] = at_end;
    *key = own as u32;
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_key_delete(key: u32) -> i32 {
    AT_END[key as usize] = None;
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_getspecific(key: u32) -> Address {
    (*own_thread()).values[key as usize]
}
#[no_mangle]
pub unsafe extern "C" fn pthread_setspecific(key: u32, value: Address) -> i32 {
    (*own_thread()).values[key as usize] = value;
    0
}

unsafe fn end_values(thread: *mut Thread) {
    // the end of one value may make others
    for _round in 0..5 {
        let mut any = false;
        for key in 1..KEYS_USED.load(SeqCst).min(KEYS) {
            let value = (*thread).values[key];
            if !value.is_null() {
                (*thread).values[key] = null_mut();
                if let Some(at_end) = AT_END[key] {
                    at_end(value);
                    any = true;
                }
            }
        }
        if !any {
            return;
        }
    }
}

// Variables of a thread whose end needs work, the last one first
struct Object {
    at_end: unsafe extern "C" fn(Address),
    value: Address,
    next: *mut Object,
}

#[no_mangle]
pub unsafe extern "C" fn __cxa_thread_atexit_impl(at_end: unsafe extern "C" fn(Address), value: Address, _library: usize) -> i32 {
    let object = memory::malloc(core::mem::size_of::<Object>()) as *mut Object;
    let thread = own_thread();
    object.write(Object { at_end, value, next: (*thread).objects });
    (*thread).objects = object;
    0
}

pub unsafe fn end_objects() {
    let thread = own_thread();
    while !(*thread).objects.is_null() {
        let object = (*thread).objects;
        (*thread).objects = (*object).next;
        ((*object).at_end)((*object).value);
        memory::free(object as Address);
    }
}

// ------ Begin and end

#[repr(C)]
pub struct Attributes {
    stack: usize,
    stack_size: usize,
    guard_size: usize,
    detached: i32,
}

#[no_mangle]
pub unsafe extern "C" fn pthread_attr_init(attributes: *mut Attributes) -> i32 {
    attributes.write(Attributes { stack: 0, stack_size: 1 << 23, guard_size: PAGE, detached: 0 });
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_destroy(_attributes: *mut Attributes) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_setstacksize(attributes: *mut Attributes, size: usize) -> i32 {
    if size < 16384 {
        return EINVAL;
    }
    (*attributes).stack_size = size;
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_setdetachstate(attributes: *mut Attributes, detached: i32) -> i32 {
    (*attributes).detached = detached;
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_setguardsize(attributes: *mut Attributes, size: usize) -> i32 {
    (*attributes).guard_size = size;
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_getguardsize(attributes: *const Attributes, size: *mut usize) -> i32 {
    *size = (*attributes).guard_size;
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_getstack(attributes: *const Attributes, stack: *mut usize, size: *mut usize) -> i32 {
    *stack = (*attributes).stack;
    *size = (*attributes).stack_size;
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_getattr_np(thread: *mut Thread, attributes: *mut Attributes) -> i32 {
    attributes.write(Attributes {
        stack: (*thread).stack + (*thread).guard_size,
        stack_size: (*thread).stack_size - (*thread).guard_size,
        guard_size: (*thread).guard_size,
        detached: 0,
    });
    0
}

const HERE: usize = (core::mem::size_of::<Thread>() + PAGE - 1) & !(PAGE - 1);

#[no_mangle]
pub unsafe extern "C" fn pthread_create(to: *mut *mut Thread, attributes: *const Attributes, run: extern "C" fn(Address) -> Address, argument: Address) -> i32 {
    let mut own = Attributes { stack: 0, stack_size: 1 << 23, guard_size: PAGE, detached: 0 };
    if !attributes.is_null() {
        own = attributes.read();
    }
    // from below: guard, stack, what we know about the thread
    let guard = (own.guard_size + PAGE - 1) & !(PAGE - 1);
    let size = guard + ((own.stack_size + PAGE - 1) & !(PAGE - 1));
    let memory = pages(size + HERE);
    if memory == 0 {
        return EAGAIN;
    }
    kernel(10, &[memory, guard, 0]);
    let thread = (memory + size) as *mut Thread; // full of zeros
    (*thread).own = thread;
    (*thread).data = thread_data();
    (*thread).run = Some(run);
    (*thread).argument = argument;
    (*thread).stack = memory;
    (*thread).stack_size = size;
    (*thread).guard_size = guard;
    if own.detached != 0 {
        (*thread).state.store(DETACHED, Relaxed);
    }
    *to = thread;
    // the memory, files and signals are shared. The kernel writes the number of the thread, and 0 at its end
    let answer = start_thread(0x3d0f00, memory + size, &(*thread).number, &(*thread).number, thread, first_function, thread);
    if answer < 0 {
        kernel(11, &[memory, size + HERE]);
        return -answer as i32;
    }
    0
}

unsafe extern "C" fn first_function(thread: *mut Thread) -> ! {
    if let Some(run) = (*thread).run {
        (*thread).result = run((*thread).argument);
    }
    pthread_exit((*thread).result)
}

#[no_mangle]
pub unsafe extern "C" fn pthread_exit(result: Address) -> ! {
    let thread = own_thread();
    (*thread).result = result;
    end_objects();
    end_values(thread);
    end_variables((*thread).variables);
    (*thread).variables = null_mut();
    leave_store((*thread).store);
    (*thread).store = null_mut();
    if (*thread).state.compare_exchange(JOINABLE, ENDED, SeqCst, SeqCst).is_err() {
        // nobody waits, and the memory is gone before the kernel would write the 0
        kernel(218, &[0]);
        leave_thread((*thread).stack, (*thread).stack_size + HERE);
    }
    loop {
        kernel(60, &[0]);
    }
}

unsafe fn finish(thread: *mut Thread) {
    loop {
        let number = (*thread).number.load(SeqCst);
        if number == 0 {
            break;
        }
        // the kernel wakes without the mark for private
        kernel(202, &[&(*thread).number as *const _ as usize, 0, number as usize, 0]);
    }
}

#[no_mangle]
pub unsafe extern "C" fn pthread_join(thread: *mut Thread, result: *mut Address) -> i32 {
    finish(thread);
    if !result.is_null() {
        *result = (*thread).result;
    }
    kernel(11, &[(*thread).stack, (*thread).stack_size + HERE]);
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_detach(thread: *mut Thread) -> i32 {
    if (*thread).state.compare_exchange(JOINABLE, DETACHED, SeqCst, SeqCst).is_err() {
        return pthread_join(thread, null_mut());
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_self() -> *mut Thread {
    own_thread()
}

#[no_mangle]
pub unsafe extern "C" fn pthread_setname_np(thread: *mut Thread, name: *const u8) -> i32 {
    if thread == own_thread() {
        kernel(157, &[15, name as usize]);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn sched_yield() -> i32 {
    call(24, &[]) as i32
}

// Functions for fork are not needed: the child has only the thread that called it, whose locks are free
#[no_mangle]
pub unsafe extern "C" fn pthread_atfork(_before: usize, _in_parent: usize, _in_child: usize) -> i32 {
    0
}

pub unsafe fn after_fork() {
    (*own_thread()).number.store(kernel(186, &[]) as u32, Relaxed);
}

// A semaphore: how many may still pass, and how many wait
#[repr(C)]
pub struct Semaphore {
    count: AtomicU32,
    waiting: AtomicU32,
}

#[no_mangle]
pub unsafe extern "C" fn sem_init(semaphore: *mut Semaphore, _shared: i32, count: u32) -> i32 {
    *semaphore = Semaphore { count: AtomicU32::new(count), waiting: AtomicU32::new(0) };
    0
}

// Signal handlers may call this
#[no_mangle]
pub unsafe extern "C" fn sem_post(semaphore: *mut Semaphore) -> i32 {
    (*semaphore).count.fetch_add(1, SeqCst);
    if (*semaphore).waiting.load(SeqCst) != 0 {
        wake(&(*semaphore).count, 1);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn sem_wait(semaphore: *mut Semaphore) -> i32 {
    loop {
        let count = (*semaphore).count.load(SeqCst);
        if count != 0 {
            if (*semaphore).count.compare_exchange(count, count - 1, SeqCst, SeqCst).is_ok() {
                return 0;
            }
            continue;
        }
        (*semaphore).waiting.fetch_add(1, SeqCst);
        let answer = wait(&(*semaphore).count, 0, core::ptr::null(), 0);
        (*semaphore).waiting.fetch_sub(1, SeqCst);
        if answer == -(EINTR as isize) {
            *__errno_location() = EINTR;
            return -1;
        }
    }
}
