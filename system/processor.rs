// The few functions that no language but that of the processor can express, for compilers without assembly: bytes for x86-64 with the
// arguments in rdi, rsi, rdx, rcx, r8, r9 and the result in rax. For R3 they are in its file for the processor
use crate::names::Name;
use crate::threads::Thread;
use core::mem::transmute;
use core::sync::atomic::AtomicU32;

macro_rules! code {
    ($($name:ident $size:literal [$($byte:literal)*])*) => {$(
        #[link_section = ".text.processor"]
        static $name: [u8; $size] = [$($byte),*];
    )*};
}
code! {
    // number and five arguments move by one register, the sixth comes from the stack. syscall
    SYSTEM_CALL 26 [0x48 0x89 0xf8 0x48 0x89 0xf7 0x48 0x89 0xd6 0x48 0x89 0xca 0x4d 0x89 0xc2 0x4d 0x89 0xc8 0x4c 0x8b 0x4c 0x24 0x08 0x0f 0x05 0xc3]
    // mov rax, fs:[0]
    THREAD_POINTER 10 [0x64 0x48 0x8b 0x04 0x25 0 0 0 0 0xc3]
    // clone with a new stack, on which function and argument wait: the new thread takes and calls them
    START_THREAD 42 [0x48 0x83 0xe6 0xf0 0x49 0x89 0xca 0x48 0x8b 0x44 0x24 0x08 0x48 0x83 0xee 0x10 0x4c 0x89 0x0e 0x48 0x89 0x46 0x08
        0xb8 56 0 0 0 0x0f 0x05 0x48 0x85 0xc0 0x74 0x01 0xc3 0x31 0xed 0x58 0x5f 0xff 0xd0]
    // munmap, then exit without any stack
    LEAVE_THREAD 16 [0xb8 11 0 0 0 0x0f 0x05 0x31 0xff 0xb8 60 0 0 0 0x0f 0x05]
    // sqrtsd xmm0, xmm0, and with ss
    SQRT 5 [0xf2 0x0f 0x51 0xc0 0xc3]
    SQRTF 5 [0xf3 0x0f 0x51 0xc0 0xc3]
    // rt_sigreturn
    RESTORE_SIGNAL 7 [0xb8 15 0 0 0 0x0f 0x05]
    // mov rcx, rdx. rep movsb
    COPY 6 [0x48 0x89 0xd1 0xf3 0xa4 0xc3]
    // mov rcx, rdx. mov eax, esi. rep stosb
    FILL 8 [0x48 0x89 0xd1 0x89 0xf0 0xf3 0xaa 0xc3]
}

pub unsafe fn system_call(number: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> isize {
    transmute::<_, extern "C" fn(usize, usize, usize, usize, usize, usize, usize) -> isize>(SYSTEM_CALL.as_ptr())(number, a, b, c, d, e, f)
}
pub unsafe fn thread_pointer() -> *mut Thread {
    transmute::<_, extern "C" fn() -> *mut Thread>(THREAD_POINTER.as_ptr())()
}
pub unsafe fn set_thread_pointer(thread: *mut Thread) {
    crate::kernel(158, &[0x1002, thread as usize]); // arch_prctl
}
pub unsafe fn begin(_count: usize, _arguments: *const usize, environment: *const usize) {
    crate::loading::begin(environment)
}
pub unsafe fn thread_data() -> usize {
    0
}
#[allow(clippy::too_many_arguments)]
pub unsafe fn start_thread(flags: usize, stack: usize, number: *const AtomicU32, end: *const AtomicU32, thread: *mut Thread, first: unsafe extern "C" fn(*mut Thread) -> !, argument: *mut Thread) -> isize {
    type Start = extern "C" fn(usize, usize, *const AtomicU32, *const AtomicU32, *mut Thread, unsafe extern "C" fn(*mut Thread) -> !, *mut Thread) -> isize;
    transmute::<_, Start>(START_THREAD.as_ptr())(flags, stack, number, end, thread, first, argument)
}
pub unsafe fn leave_thread(memory: usize, size: usize) -> ! {
    transmute::<_, extern "C" fn(usize, usize) -> !>(LEAVE_THREAD.as_ptr())(memory, size)
}
pub fn restore_signal() -> usize {
    RESTORE_SIGNAL.as_ptr() as usize
}
pub unsafe fn copy(to: *mut u8, from: *const u8, count: usize) {
    transmute::<_, extern "C" fn(*mut u8, *const u8, usize)>(COPY.as_ptr())(to, from, count)
}
pub unsafe fn fill(to: *mut u8, byte: u8, count: usize) {
    transmute::<_, extern "C" fn(*mut u8, u8, usize)>(FILL.as_ptr())(to, byte, count)
}

#[no_mangle]
pub unsafe extern "C" fn sqrt(x: f64) -> f64 {
    transmute::<_, extern "C" fn(f64) -> f64>(SQRT.as_ptr())(x)
}
#[no_mangle]
pub unsafe extern "C" fn sqrtf(x: f32) -> f32 {
    transmute::<_, extern "C" fn(f32) -> f32>(SQRTF.as_ptr())(x)
}

// Linux begins here, with the arguments on the stack: xor ebp, ebp. mov rdi, rsp. and rsp, -16. call the address behind it
#[repr(C)]
pub struct Start {
    code: [u8; 16],
    next: unsafe extern "C" fn(*const usize) -> !,
}
#[no_mangle]
#[link_section = ".text.processor"]
pub static _start: Start = Start {
    code: [0x31, 0xed, 0x48, 0x89, 0xe7, 0x48, 0x83, 0xe4, 0xf0, 0xff, 0x15, 1, 0, 0, 0, 0xf4],
    next: crate::start_program,
};

macro_rules! named {
    ($($name:ident $size:literal [$($byte:literal)*])*) => {$(
        #[no_mangle]
        #[link_section = ".text.processor"]
        pub static $name: [u8; $size] = [$($byte),*];
    )*};
}
named! {
    // The package psm: a function with two arguments on another stack, then the same without return
    rust_psm_stack_direction 6 [0xb8 2 0 0 0 0xc3]
    rust_psm_stack_pointer 6 [0x48 0x8d 0x44 0x24 0x08 0xc3]
    rust_psm_on_stack 14 [0x55 0x48 0x89 0xe5 0x48 0x89 0xcc 0xff 0xd2 0x48 0x89 0xec 0x5d 0xc3]
    rust_psm_replace_stack 6 [0x48 0x8d 0x62 0xf8 0xff 0xe6]
}
// Of the package psm
pub static PSM: [Name; 4] = [
    Name("rust_psm_on_stack", rust_psm_on_stack.as_ptr() as *const ()),
    Name("rust_psm_replace_stack", rust_psm_replace_stack.as_ptr() as *const ()),
    Name("rust_psm_stack_direction", rust_psm_stack_direction.as_ptr() as *const ()),
    Name("rust_psm_stack_pointer", rust_psm_stack_pointer.as_ptr() as *const ()),
];
