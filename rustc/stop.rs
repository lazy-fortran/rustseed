// The end of rustc and cargo after a panic, in place of the crate panic_abort of the library. Nothing here can go back to an earlier function.
// rustc throws a value without contents once it has reported the errors in a program, and its status is then 1.
// Any other value comes with a message about a mistake in rustc itself, and the status is 101
#![no_std]
#![panic_runtime]
#![feature(panic_runtime, rustc_attrs, std_internals)]
#![allow(internal_features)]
extern crate alloc;
use alloc::boxed::Box;
use alloc::panicking::PanicPayload;
use core::any::Any;

unsafe extern "C" {
    safe fn exit(status: i32) -> !;
}

#[rustc_std_internal_symbol]
pub unsafe fn __rust_panic_cleanup(_: *mut u8) -> Box<dyn Any + Send + 'static> {
    unreachable!()
}

#[rustc_std_internal_symbol]
pub fn __rust_start_panic(value: &mut dyn PanicPayload) -> u32 {
    exit(if core::mem::size_of_val(value.get()) == 0 { 1 } else { 101 })
}
