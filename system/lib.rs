// What programs of Rust expect from the C library of Linux, written in Rust on the calls of the kernel. The functions have the names and
// arguments that the standard library of Rust declares for them. R3 and every later compiler translate it.
// For R3 the setting r3 says that system_call and a few others come from the assembly of the processor
#![no_std]
#![allow(clippy::missing_safety_doc)]
mod angles;
mod calls;
mod computers;
mod files;
mod loading;
mod memory;
mod names;
mod network;
mod numbers;
mod process;
#[cfg_attr(r3, path = "processor_r3.rs")]
mod processor;
mod signals;
mod texts;
mod threads;
mod time;

pub type Address = *mut u8;

pub const EINTR: i32 = 4;
pub const EAGAIN: i32 = 11;
pub const ENOMEM: i32 = 12;
pub const EBUSY: i32 = 16;
pub const EINVAL: i32 = 22;
pub const ERANGE: i32 = 34;
pub const ENAMETOOLONG: i32 = 36;
pub const EDEADLK: i32 = 35;
pub const ENOSYS: i32 = 38;
pub const ETIMEDOUT: i32 = 110;

// A call of the kernel as it answers: below 0 is an error
pub unsafe fn kernel(number: usize, arguments: &[usize]) -> isize {
    let at = |i: usize| if i < arguments.len() { arguments[i] } else { 0 };
    let all = [at(0), at(1), at(2), at(3), at(4), at(5)];
    #[cfg(not(target_arch = "x86_64"))]
    let mut time = [0; 2];
    #[cfg(not(target_arch = "x86_64"))]
    let (number, all) = calls::common(number, all, &mut time);
    let [a, b, c, d, e, f] = all;
    processor::system_call(number, a, b, c, d, e, f)
}

// The same for a function of C: -1, and the error in errno
pub unsafe fn call(number: usize, arguments: &[usize]) -> isize {
    or_error(kernel(number, arguments))
}
pub unsafe fn or_error(answer: isize) -> isize {
    if answer < 0 && answer > -4096 {
        *threads::__errno_location() = -answer as i32;
        return -1;
    }
    answer
}

// A text of C as bytes, without the 0 at its end
pub unsafe fn text<'a>(at: *const u8) -> &'a [u8] {
    core::slice::from_raw_parts(at, texts::strlen(at))
}

pub unsafe fn say(message: &[u8]) {
    kernel(1, &[2, message.as_ptr() as usize, message.len()]);
}

// The first function of a program. On its stack: the number of arguments, their addresses, 0, those of the environment, 0
#[no_mangle]
pub unsafe extern "C" fn start_program(stack: *const usize) -> ! {
    extern "C" {
        fn main(count: usize, arguments: *const usize) -> i32;
    }
    let count = *stack;
    let arguments = stack.add(1);
    let environment = arguments.add(count + 1);
    process::environ = environment as *mut Address;
    threads::begin_main(stack as usize);
    loading::ARGUMENTS = (count, arguments as usize);
    processor::begin(count, arguments, environment);
    process::exit(main(count, arguments))
}
