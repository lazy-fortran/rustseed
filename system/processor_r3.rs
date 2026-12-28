// What stands in assembly in the file of R3 for the processor, or is written by R3
use crate::names::Name;
use crate::threads::Thread;
use core::sync::atomic::AtomicU32;

extern "C" {
    pub fn system_call(number: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> isize;
    pub fn thread_pointer() -> *mut Thread;
    pub fn set_thread_pointer(thread: *mut Thread);
    pub fn thread_data() -> usize;
    pub fn start_thread(flags: usize, stack: usize, number: *const AtomicU32, end: *const AtomicU32, thread: *mut Thread, first: unsafe extern "C" fn(*mut Thread) -> !, argument: *mut Thread) -> isize;
    pub fn leave_thread(memory: usize, size: usize) -> !;
    fn run_initializers(count: usize, arguments: *const usize, environment: *const usize);
}
mod raw {
    extern "C" {
        pub fn restore_signal();
        pub fn sqrt(x: f64) -> f64;
        pub fn sqrtf(x: f32) -> f32;
    }
}
pub fn restore_signal() -> usize {
    raw::restore_signal as usize
}
pub use run_initializers as begin;

// Libraries get these with the convention of C
pub unsafe extern "C" fn sqrt(x: f64) -> f64 {
    raw::sqrt(x)
}
pub unsafe extern "C" fn sqrtf(x: f32) -> f32 {
    raw::sqrtf(x)
}
pub unsafe fn copy(to: *mut u8, from: *const u8, count: usize) {
    core::ptr::copy_nonoverlapping(from, to, count)
}
pub unsafe fn fill(to: *mut u8, byte: u8, count: usize) {
    core::ptr::write_bytes(to, byte, count)
}

extern "C" {
    fn rust_psm_on_stack();
    fn rust_psm_replace_stack();
    fn rust_psm_stack_direction();
    fn rust_psm_stack_pointer();
}
// Of the package psm
pub static PSM: [Name; 4] = [
    Name("rust_psm_on_stack", rust_psm_on_stack as *const ()),
    Name("rust_psm_replace_stack", rust_psm_replace_stack as *const ()),
    Name("rust_psm_stack_direction", rust_psm_stack_direction as *const ()),
    Name("rust_psm_stack_pointer", rust_psm_stack_pointer as *const ()),
];
