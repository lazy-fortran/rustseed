// Bytes in memory and texts that end with 0
use crate::Address;

use crate::processor;

const MANY: usize = 1024; // bytes from which on the instruction of the processor for this is faster

// Loops of single words: the functions of core for the same would call these here. The addresses are numbers, since rustc without LLVM may
// make a call from every function for pointers
#[no_mangle]
pub unsafe extern "C" fn memcpy(to: Address, from: *const u8, count: usize) -> Address {
    if count >= MANY || cfg!(r3) {
        processor::copy(to, from, count);
        return to;
    }
    let mut i = 0;
    while i + 8 <= count {
        *((to as usize + i) as *mut u64) = *((from as usize + i) as *const u64);
        i += 8;
    }
    while i < count {
        *((to as usize + i) as *mut u8) = *((from as usize + i) as *const u8);
        i += 1;
    }
    to
}

#[no_mangle]
pub unsafe extern "C" fn memmove(to: Address, from: *const u8, count: usize) -> Address {
    if (to as usize).wrapping_sub(from as usize) >= count {
        // from the beginning on, a word may overlap the one before it
        return memcpy(to, from, count);
    }
    let mut i = count;
    while i >= 8 {
        i -= 8;
        *((to as usize + i) as *mut u64) = *((from as usize + i) as *const u64);
    }
    while i > 0 {
        i -= 1;
        *((to as usize + i) as *mut u8) = *((from as usize + i) as *const u8);
    }
    to
}

#[no_mangle]
pub unsafe extern "C" fn memset(to: Address, byte: i32, count: usize) -> Address {
    let byte = byte as u8;
    if count >= MANY || cfg!(r3) {
        processor::fill(to, byte, count);
        return to;
    }
    let word = byte as u64 * (u64::MAX / 255);
    let mut i = 0;
    while i + 8 <= count {
        *((to as usize + i) as *mut u64) = word;
        i += 8;
    }
    while i < count {
        *((to as usize + i) as *mut u8) = byte;
        i += 1;
    }
    to
}

#[no_mangle]
pub unsafe extern "C" fn strlen(at: *const u8) -> usize {
    let mut n = 0;
    while *at.add(n) != 0 {
        n += 1;
    }
    n
}

#[no_mangle]
pub unsafe extern "C" fn memchr(at: *const u8, byte: i32, count: usize) -> *const u8 {
    let byte = byte as u8;
    let ones = usize::MAX / 255;
    let pattern = ones * byte as usize;
    let mut i = 0;
    while i < count {
        // 8 bytes at once as long as none of them is the one: then none is 0 after the exclusive or
        while i + 8 <= count {
            let n = (at.add(i) as *const usize).read_unaligned() ^ pattern;
            if n.wrapping_sub(ones) & !n & ones << 7 != 0 {
                break;
            }
            i += 8;
        }
        let end = if i + 8 < count { i + 8 } else { count };
        while i < end {
            if *at.add(i) == byte {
                return at.add(i);
            }
            i += 1;
        }
    }
    core::ptr::null()
}

#[no_mangle]
pub unsafe extern "C" fn memrchr(at: *const u8, byte: i32, count: usize) -> *const u8 {
    let mut i = count;
    while i > 0 {
        i -= 1;
        if *at.add(i) == byte as u8 {
            return at.add(i);
        }
    }
    core::ptr::null()
}

#[no_mangle]
pub unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, count: usize) -> i32 {
    let mut i = 0;
    while i + 8 <= count && (a.add(i) as *const usize).read_unaligned() == (b.add(i) as *const usize).read_unaligned() {
        i += 8;
    }
    while i < count {
        let (x, y) = (*a.add(i), *b.add(i));
        if x != y {
            return x as i32 - y as i32;
        }
        i += 1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn bcmp(a: *const u8, b: *const u8, count: usize) -> i32 {
    memcmp(a, b, count)
}

#[no_mangle]
pub unsafe extern "C" fn strcmp(a: *const u8, b: *const u8) -> i32 {
    let mut i = 0;
    while *a.add(i) != 0 && *a.add(i) == *b.add(i) {
        i += 1;
    }
    *a.add(i) as i32 - *b.add(i) as i32
}

const MESSAGES: [(i32, &str); 44] = [
    (0, "Success"),
    (1, "Operation not permitted"),
    (2, "No such file or directory"),
    (3, "No such process"),
    (4, "Interrupted system call"),
    (5, "Input/output error"),
    (7, "Argument list too long"),
    (8, "Exec format error"),
    (9, "Bad file descriptor"),
    (10, "No child processes"),
    (11, "Resource temporarily unavailable"),
    (12, "Cannot allocate memory"),
    (13, "Permission denied"),
    (14, "Bad address"),
    (16, "Device or resource busy"),
    (17, "File exists"),
    (18, "Invalid cross-device link"),
    (19, "No such device"),
    (20, "Not a directory"),
    (21, "Is a directory"),
    (22, "Invalid argument"),
    (24, "Too many open files"),
    (25, "Inappropriate ioctl for device"),
    (26, "Text file busy"),
    (27, "File too large"),
    (28, "No space left on device"),
    (29, "Illegal seek"),
    (30, "Read-only file system"),
    (31, "Too many links"),
    (32, "Broken pipe"),
    (34, "Numerical result out of range"),
    (36, "File name too long"),
    (38, "Function not implemented"),
    (39, "Directory not empty"),
    (40, "Too many levels of symbolic links"),
    (95, "Operation not supported"),
    (98, "Address already in use"),
    (99, "Cannot assign requested address"),
    (101, "Network is unreachable"),
    (103, "Software caused connection abort"),
    (104, "Connection reset by peer"),
    (110, "Connection timed out"),
    (111, "Connection refused"),
    (113, "No route to host"),
];

#[no_mangle]
pub unsafe extern "C" fn __xpg_strerror_r(error: i32, to: Address, size: usize) -> i32 {
    let mut message = "Unknown error";
    for one in MESSAGES.iter() {
        if one.0 == error {
            message = one.1;
        }
    }
    if size == 0 {
        return crate::ERANGE;
    }
    let mut n = 0;
    while n < message.len() && n + 1 < size {
        *to.add(n) = message.as_bytes()[n];
        n += 1;
    }
    *to.add(n) = 0;
    0
}
