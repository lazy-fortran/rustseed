// Signals, and what programs ask when they panic
use crate::*;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Action {
    function: usize,
    mask: [usize; 16], // the kernel knows only the first 64 signals
    flags: i32,
    restorer: usize,
}

static mut FUNCTIONS: [usize; 65] = [0; 65];

// Linux calls this
unsafe extern "C" fn signal_arrived(signal: usize, information: usize, context: usize) {
    let errno = *threads::__errno_location();
    let function: extern "C" fn(usize, usize, usize) = core::mem::transmute(FUNCTIONS[signal]);
    function(signal, information, context);
    *threads::__errno_location() = errno;
}

#[no_mangle]
pub unsafe extern "C" fn sigaction(signal: i32, new: *const Action, old: *mut Action) -> i32 {
    if signal < 1 || signal > 64 {
        *threads::__errno_location() = EINVAL;
        return -1;
    }
    // as the kernel wants it: function, flags, restorer, mask
    let mut own;
    let mut before = [0usize; 4];
    let function = FUNCTIONS[signal as usize];
    let mut first = 0;
    if !new.is_null() {
        let action = *new;
        own = [action.function, action.flags as usize | 0x4000000, processor::restore_signal(), action.mask[0]];
        if action.function > 1 {
            FUNCTIONS[signal as usize] = action.function;
            own[0] = signal_arrived as usize;
        }
        first = own.as_ptr() as usize;
    }
    if call(13, &[signal as usize, first, before.as_mut_ptr() as usize, 8]) < 0 {
        return -1;
    }
    if !old.is_null() {
        if before[0] > 1 {
            before[0] = function;
        }
        let mut mask = [0; 16];
        mask[0] = before[3];
        *old = Action { function: before[0], mask, flags: before[1] as i32 & !0x4000000, restorer: 0 };
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn signal(signal: i32, function: usize) -> usize {
    let new = Action { function, mask: [0; 16], flags: 0x10000000, restorer: 0 };
    let mut old = new;
    if sigaction(signal, &new, &mut old) < 0 {
        return usize::MAX;
    }
    old.function
}

#[no_mangle]
pub unsafe extern "C" fn sigemptyset(set: *mut [usize; 16]) -> i32 {
    *set = [0; 16];
    0
}
#[no_mangle]
pub unsafe extern "C" fn sigfillset(set: *mut [usize; 16]) -> i32 {
    *set = [usize::MAX; 16];
    0
}
#[no_mangle]
pub unsafe extern "C" fn sigaddset(set: *mut [usize; 16], signal: i32) -> i32 {
    (*set)[0] |= 1 << (signal - 1);
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_sigmask(way: usize, new: usize, old: usize) -> i32 {
    -kernel(14, &[way, new, old, 8]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn sigprocmask(way: usize, new: usize, old: usize) -> i32 {
    call(14, &[way, new, old, 8]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn sigaltstack(new: usize, old: usize) -> i32 {
    call(131, &[new, old]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn kill(process: i32, signal: i32) -> i32 {
    call(62, &[process as usize, signal as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn pthread_kill(thread: *mut threads::Thread, signal: i32) -> i32 {
    -kernel(234, &[kernel(39, &[]) as usize, threads::number_of(thread), signal as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn raise(signal: i32) -> i32 {
    call(234, &[kernel(39, &[]) as usize, kernel(186, &[]) as usize, signal as usize]) as i32
}

#[no_mangle]
pub unsafe extern "C" fn abort() -> ! {
    raise(6);
    // the program has a function for this signal, which came back
    kernel(13, &[6, [0usize; 4].as_ptr() as usize, 0, 8]);
    raise(6);
    process::_exit(127)
}

#[no_mangle]
pub unsafe extern "C" fn pause() -> i32 {
    call(7, &[0, 0, usize::MAX]) as i32
}

// ------ The way back through the callers. Our compilers write no tables for that, so it is always at its end

const END_OF_STACK: i32 = 5;

#[no_mangle]
pub unsafe extern "C" fn _Unwind_Backtrace(_function: usize, _argument: usize) -> i32 {
    END_OF_STACK
}
// Calls are not traced back, so there is nothing to print
#[no_mangle]
pub unsafe extern "C" fn backtrace(_to: usize, _most: i32) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn backtrace_symbols_fd(_from: usize, _count: i32, _file: i32) {}
#[no_mangle]
pub unsafe extern "C" fn _Unwind_RaiseException(_exception: usize) -> i32 {
    END_OF_STACK
}
#[no_mangle]
pub unsafe extern "C" fn _Unwind_Resume(_exception: usize) -> ! {
    abort()
}
#[no_mangle]
pub unsafe extern "C" fn _Unwind_DeleteException(_exception: usize) {}
#[no_mangle]
pub unsafe extern "C" fn __register_frame(_table: usize) {}
#[no_mangle]
pub unsafe extern "C" fn __deregister_frame(_table: usize) {}
#[no_mangle]
pub unsafe extern "C" fn _Unwind_GetIP(_context: usize) -> usize {
    0
}
#[no_mangle]
pub unsafe extern "C" fn _Unwind_GetCFA(_context: usize) -> usize {
    0
}
macro_rules! on_the_way {
    ($($name:ident)*) => {$(
        #[no_mangle]
        pub unsafe extern "C" fn $name() -> ! {
            abort()
        }
    )*};
}
// Nothing goes this way, so nobody asks where it is
on_the_way! {
    _Unwind_GetDataRelBase _Unwind_GetGR _Unwind_GetIPInfo _Unwind_GetLanguageSpecificData _Unwind_GetRegionStart _Unwind_GetTextRelBase
    _Unwind_SetGR _Unwind_SetIP
}
#[no_mangle]
pub unsafe extern "C" fn _Unwind_FindEnclosingFunction(address: usize) -> usize {
    address
}
