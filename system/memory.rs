// Memory: pieces of 65536 bytes, each one for blocks of a single size, which stands at its beginning. A block that is given back goes to
// a list of the thread. Larger blocks come from the kernel one by one
use crate::threads::{own_thread, Lock};
use crate::*;
use core::ptr::null_mut;

const PIECE: usize = 65536;
const HEAD: usize = 64; // in front of the first block
const LARGEST: usize = 32768 - HEAD;
const SMALL: usize = 64; // sizes up to 1024 in steps of 16
const SIZES: usize = SMALL + 20 + 10; // then four between a power of two and the next one, and powers of two for alignment
const REGION: usize = 1 << 26; // so much is asked of the kernel at once

#[repr(C)]
struct Head {
    size: usize, // of its blocks
    list: usize, // the number of this size, or WHOLE for one block that has its own pages
    pages: usize, // bytes to give back for that
}
const WHOLE: usize = usize::MAX;

// What a thread has at hand
#[repr(C)]
pub struct Store {
    free: [Address; SIZES],
    fresh: [usize; SIZES], // blocks that were never used
    fresh_end: [usize; SIZES],
    next: *mut Store,
}

static LOCK: Lock = Lock::new(); // for the following
static mut REGION_AT: usize = 0;
static mut REGION_END: usize = 0;
static mut STORES: *mut Store = null_mut(); // of threads that ended

pub unsafe fn pages(size: usize) -> usize {
    let at = kernel(9, &[0, size, 3, 0x4022, usize::MAX, 0]);
    if at < 0 {
        return 0;
    }
    at as usize
}

// At least size bytes. The place plus first is a multiple of align, which is at least 65536
unsafe fn aligned_pages(size: usize, align: usize, first: usize) -> usize {
    let whole = size + align;
    let start = pages(whole);
    if start == 0 {
        return 0;
    }
    let at = ((start + first + align - 1) & !(align - 1)) - first;
    if at > start {
        kernel(11, &[start, at - start]);
    }
    if start + whole > at + size {
        kernel(11, &[at + size, start + whole - at - size]);
    }
    at
}

unsafe fn new_piece() -> usize {
    LOCK.lock();
    if REGION_AT == REGION_END {
        REGION_AT = aligned_pages(REGION, PIECE, 0);
        REGION_END = REGION_AT;
        if REGION_AT != 0 {
            REGION_END += REGION;
        }
    }
    let at = REGION_AT;
    if at != 0 {
        REGION_AT += PIECE;
    }
    LOCK.unlock();
    at
}

unsafe fn new_store() -> *mut Store {
    LOCK.lock();
    let mut store = STORES;
    if !store.is_null() {
        STORES = (*store).next;
    }
    LOCK.unlock();
    if store.is_null() {
        store = pages((core::mem::size_of::<Store>() + 4095) & !4095) as *mut Store;
    }
    store
}

// A thread ends: another one may use what it has
pub unsafe fn leave_store(store: *mut Store) {
    if !store.is_null() {
        LOCK.lock();
        (*store).next = STORES;
        STORES = store;
        LOCK.unlock();
    }
}

// The number of the smallest size that is large enough
fn list_for(size: usize) -> usize {
    if size <= 1024 {
        return if size == 0 { 0 } else { (size - 1) / 16 };
    }
    let power = 63 - (size - 1).leading_zeros() as usize; // 10 to 14
    SMALL + 4 * (power - 10) + ((size - 1) >> (power - 2)) % 4
}

fn size_of_list(list: usize) -> usize {
    if list < SMALL {
        return 16 * (list + 1);
    }
    let i = list - SMALL;
    let size = (1024 + 256 * (i % 4 + 1)) << (i / 4);
    if size > LARGEST { LARGEST & !15 } else { size }
}

unsafe fn take(list: usize, size: usize, first: usize) -> Address {
    let thread = own_thread();
    if (*thread).store.is_null() {
        (*thread).store = new_store();
        if (*thread).store.is_null() {
            return null_mut();
        }
    }
    let store = (*thread).store;
    let block = (*store).free[list];
    if !block.is_null() {
        (*store).free[list] = *(block as *mut Address);
        return block;
    }
    let mut at = (*store).fresh[list];
    if at + size > (*store).fresh_end[list] {
        let piece = new_piece();
        if piece == 0 {
            return null_mut();
        }
        *(piece as *mut Head) = Head { size, list, pages: 0 };
        at = piece + first;
        (*store).fresh_end[list] = piece + PIECE;
    }
    (*store).fresh[list] = at + size;
    at as Address
}

unsafe fn no_memory() -> Address {
    *threads::__errno_location() = ENOMEM;
    null_mut()
}

// The block begins at first: at a multiple of it, or for an even larger align at one of that
unsafe fn take_whole(size: usize, first: usize, align: usize) -> Address {
    if size > 1 << 46 {
        return no_memory();
    }
    let pages = (size + first + 4095) & !4095;
    let at = if align <= PIECE { aligned_pages(pages, PIECE, 0) } else { aligned_pages(pages, align, first) };
    if at == 0 {
        return no_memory();
    }
    *(at as *mut Head) = Head { size: pages - first, list: WHOLE, pages };
    (at + first) as Address
}

#[no_mangle]
pub unsafe extern "C" fn malloc(size: usize) -> Address {
    if size > LARGEST {
        return take_whole(size, HEAD, HEAD);
    }
    let list = list_for(size);
    take(list, size_of_list(list), HEAD)
}

unsafe fn head_of(block: Address) -> *mut Head {
    ((block as usize - 1) & !(PIECE - 1)) as *mut Head
}

#[no_mangle]
pub unsafe extern "C" fn free(block: Address) {
    if block.is_null() {
        return;
    }
    let head = head_of(block);
    if (*head).list == WHOLE {
        kernel(11, &[head as usize, (*head).pages]);
        return;
    }
    let thread = own_thread();
    if (*thread).store.is_null() {
        (*thread).store = new_store();
    }
    let store = (*thread).store;
    *(block as *mut Address) = (*store).free[(*head).list];
    (*store).free[(*head).list] = block;
}

#[no_mangle]
pub unsafe extern "C" fn calloc(count: usize, size: usize) -> Address {
    let whole = match count.checked_mul(size) {
        Some(whole) => whole,
        None => return no_memory(),
    };
    let block = malloc(whole);
    // pages from the kernel are empty
    if !block.is_null() && (*head_of(block)).list != WHOLE {
        core::ptr::write_bytes(block, 0, whole);
    }
    block
}

#[no_mangle]
pub unsafe extern "C" fn realloc(block: Address, size: usize) -> Address {
    if block.is_null() {
        return malloc(size);
    }
    let old = (*head_of(block)).size;
    if size <= old && (old <= 1024 || size > old / 2) {
        return block;
    }
    let new = malloc(size);
    if !new.is_null() {
        core::ptr::copy_nonoverlapping(block, new, if size < old { size } else { old });
        free(block);
    }
    new
}

#[no_mangle]
pub unsafe extern "C" fn posix_memalign(to: *mut Address, align: usize, size: usize) -> i32 {
    let block = if align <= 16 {
        malloc(size)
    } else if align >= PIECE {
        take_whole(size, PIECE, align)
    } else {
        // a block of a power of two begins at a multiple of its size
        let least = if size > align { size } else { align };
        if least > 16384 {
            take_whole(size, if align < HEAD { HEAD } else { align }, align)
        } else {
            let whole = if least < HEAD { HEAD } else { least.next_power_of_two() };
            take(SMALL + 20 + whole.trailing_zeros() as usize - 6, whole, whole)
        }
    };
    if block.is_null() {
        return ENOMEM;
    }
    *to = block;
    0
}

#[no_mangle]
pub unsafe extern "C" fn mmap(at: usize, size: usize, access: usize, flags: usize, file: i32, from: usize) -> isize {
    call(9, &[at, size, access, flags, file as usize, from])
}
#[no_mangle]
pub unsafe extern "C" fn mmap64(at: usize, size: usize, access: usize, flags: usize, file: i32, from: usize) -> isize {
    mmap(at, size, access, flags, file, from)
}
#[no_mangle]
pub unsafe extern "C" fn munmap(at: usize, size: usize) -> i32 {
    call(11, &[at, size]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn mprotect(at: usize, size: usize, access: usize) -> i32 {
    call(10, &[at, size, access]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn madvise(at: usize, size: usize, advice: usize) -> i32 {
    call(28, &[at, size, advice]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn msync(at: usize, size: usize, flags: usize) -> i32 {
    call(26, &[at, size, flags]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn mlock(at: usize, size: usize) -> i32 {
    call(149, &[at, size]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn munlock(at: usize, size: usize) -> i32 {
    call(150, &[at, size]) as i32
}
