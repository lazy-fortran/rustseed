// Libraries that are loaded while a program runs, in the format ELF. A library finds the functions of the C library in the program, see
// names.rs, and the others in the libraries that it names
use crate::memory::pages;
use crate::texts::strcmp;
use crate::threads::{own_thread, Lock};
use crate::*;
use core::ptr::null_mut;

#[repr(C)]
struct Header {
    mark: [u8; 16],
    kind: u16,
    machine: u16,
    version: u32,
    entry: usize,
    segments: usize,
    sections: usize,
    flags: u32,
    size: u16,
    segment_size: u16,
    segment_count: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Segment {
    kind: u32,
    access: u32,
    from: usize, // in the file
    at: usize,
    physical: usize,
    file_size: usize,
    size: usize,
    align: usize,
}
const LOAD: u32 = 1;
const DYNAMIC: u32 = 2;
const OWN_VALUES: u32 = 7;

#[repr(C)]
struct Symbol {
    name: u32,
    kind: u8, // the upper half: 1 for all, 2 weak
    other: u8,
    section: u16, // 0: it is elsewhere
    value: usize,
    size: usize,
}

#[repr(C)]
struct Change {
    at: usize,
    kind: usize, // the upper half is the number of a symbol
    add: usize,
}

#[repr(C)]
pub struct Library {
    base: usize,
    device: usize,
    file: usize, // its number there
    symbols: *const Symbol,
    texts: *const u8,
    names: *const u32, // the table to find a symbol
    own_name: *const u8,
    changes: [(usize, usize); 2], // address and bytes
    initializers: (usize, usize),
    folder: usize, // where to look for others, a text
    needs: [*mut Library; 16],
    values: Values,
    next: *mut Library,
}

// Variables that each thread has for itself, as they are at first
struct Values {
    from: usize,
    file_size: usize,
    size: usize,
    align: usize,
    number: usize, // counted from 1, 0 without
}

static LOCK: Lock = Lock::new();
static mut LIBRARIES: *mut Library = null_mut();
static mut MESSAGE: [u8; 512] = [0; 512];
static mut FAILED: bool = false;

// The first message tells the reason, others may follow from it
unsafe fn fail(what: &str, name: *const u8) -> bool {
    if FAILED {
        return false;
    }
    let mut n = 0;
    for part in [what.as_bytes(), text(name)].iter() {
        for &byte in part.iter() {
            if n < 511 {
                MESSAGE[n] = byte;
                n += 1;
            }
        }
    }
    MESSAGE[n] = 0;
    FAILED = true;
    false
}

// ------ Symbols

unsafe fn find_in(library: *const Library, name: *const u8) -> usize {
    if (*library).names.is_null() {
        return 0;
    }
    // the table: number of lists, number of symbols, first of each list, next of each symbol
    let mut hash: u32 = 0;
    for &byte in text(name) {
        hash = (hash << 4).wrapping_add(byte as u32);
        let high = hash & 0xf0000000;
        hash = (hash ^ high >> 24) & !high;
    }
    let count = *(*library).names;
    if count == 0 {
        return 0;
    }
    let mut i = *(*library).names.add(2 + (hash % count) as usize);
    while i != 0 {
        let symbol = (*library).symbols.add(i as usize);
        if (*symbol).section != 0 && strcmp((*library).texts.add((*symbol).name as usize), name) == 0 {
            return (*library).base + (*symbol).value;
        }
        i = *(*library).names.add(2 + count as usize + i as usize);
    }
    0
}

// In a library and those that it needs: its address, and which one has it
unsafe fn find(library: *const Library, name: *const u8) -> (usize, *const Library) {
    let mut found = (find_in(library, name), library);
    for &other in (*library).needs.iter() {
        if found.0 == 0 && !other.is_null() {
            found = find(other, name);
        }
    }
    found
}

// ------ Loading

unsafe fn read_dynamic(library: *mut Library, dynamic: *const usize) {
    let base = (*library).base;
    let mut i = 0;
    while *dynamic.add(i) != 0 {
        let value = *dynamic.add(i + 1);
        match *dynamic.add(i) {
            4 => (*library).names = (base + value) as *const u32,
            5 => (*library).texts = (base + value) as *const u8,
            6 => (*library).symbols = (base + value) as *const Symbol,
            7 => (*library).changes[0].0 = base + value,
            8 => (*library).changes[0].1 = value,
            23 => (*library).changes[1].0 = base + value,
            2 => (*library).changes[1].1 = value,
            25 => (*library).initializers.0 = base + value,
            27 => (*library).initializers.1 = value,
            _ => {}
        }
        i += 2;
    }
    // these are places in the texts, which are known now
    let mut count = 0;
    i = 0;
    while *dynamic.add(i) != 0 {
        let name = (*library).texts.wrapping_add(*dynamic.add(i + 1));
        match *dynamic.add(i) {
            14 => (*library).own_name = name,
            15 | 29 => (*library).folder = name as usize,
            _ => {}
        }
        i += 2;
    }
    i = 0;
    while *dynamic.add(i) != 0 {
        if *dynamic.add(i) == 1 {
            let name = (*library).texts.wrapping_add(*dynamic.add(i + 1));
            if !is_ours(name) && count < 16 {
                (*library).needs[count] = load_needed(library, name);
                count += 1;
            }
        }
        i += 2;
    }
}

// The C library under one of its names
unsafe fn is_ours(name: *const u8) -> bool {
    let name = text(name);
    ["libc.so", "libm.so", "libdl.so", "librt.so", "libutil.so", "libpthread.so", "libgcc_s.so", "ld-linux"].iter().any(|own| name.starts_with(own.as_bytes()))
}

// A library that another one needs: known already, or in one of the folders "a:b", where $ORIGIN is the folder of the program
unsafe fn load_needed(library: *mut Library, name: *const u8) -> *mut Library {
    let mut other = LIBRARIES;
    while !other.is_null() {
        if !(*other).own_name.is_null() && strcmp((*other).own_name, name) == 0 {
            return other;
        }
        other = (*other).next;
    }
    for &folders in [process::getenv(b"LD_LIBRARY_PATH\0".as_ptr()) as usize, (*library).folder].iter() {
        if folders == 0 {
            continue;
        }
        for folder in text(folders as *const u8).split(|&c| c == b':') {
            let mut path = [0u8; 4096];
            let mut n = 0;
            let mut rest = folder;
            if folder.starts_with(b"$ORIGIN") {
                let length = files::readlink(b"/proc/self/exe\0".as_ptr() as usize, path.as_mut_ptr() as usize, 2048);
                n = path[..length.max(0) as usize].iter().rposition(|&c| c == b'/').unwrap_or(0);
                rest = &folder[7..];
            }
            for part in [rest, b"/", text(name)].iter() {
                for &byte in part.iter() {
                    if n < 4095 {
                        path[n] = byte;
                        n += 1;
                    }
                }
            }
            path[n] = 0;
            if files::access(path.as_ptr() as usize, 0) == 0 {
                return load(path.as_ptr());
            }
        }
    }
    fail("cannot find the library ", name);
    null_mut()
}

unsafe fn load(path: *const u8) -> *mut Library {
    let file = files::open(path, 0o2000000, 0);
    if file < 0 {
        fail("cannot open the library ", path);
        return null_mut();
    }
    let library = map(file, path);
    files::close(file);
    if library.is_null() {
        return library;
    }
    if !change(library) {
        return null_mut();
    }
    initialize(library);
    library
}

unsafe fn map(file: i32, path: *const u8) -> *mut Library {
    let mut about = [0usize; 18];
    files::fstat64(file, about.as_mut_ptr() as Address);
    let mut library = LIBRARIES;
    while !library.is_null() {
        if (*library).file == about[1] && (*library).device == about[0] {
            return library;
        }
        library = (*library).next;
    }
    let mut first = [0usize; 512];
    let size = files::read(file, first.as_mut_ptr() as Address, 4096);
    let header = &*(first.as_ptr() as *const Header);
    let end_of_segments = header.segments.wrapping_add(56 * header.segment_count as usize);
    if size < 64 || !header.mark.starts_with(b"\x7fELF\x02\x01") || header.kind != 3 || header.machine != 62 || end_of_segments > size as usize {
        fail("not a library for this processor: ", path);
        return null_mut();
    }
    let segments = core::slice::from_raw_parts((first.as_ptr() as usize + header.segments) as *const Segment, header.segment_count as usize);
    let mut end = 0;
    for segment in segments {
        if segment.kind == LOAD {
            end = end.max(segment.at + segment.size);
        }
    }
    // a place for all of it, then each part in it
    let base = kernel(9, &[0, end, 0, 0x4022, usize::MAX, 0]);
    if base < 0 {
        fail("no memory for the library ", path);
        return null_mut();
    }
    let base = base as usize;
    for segment in segments {
        if segment.kind != LOAD {
            continue;
        }
        let start = segment.at & !4095;
        let access = (segment.access >> 2 & 1 | segment.access & 2 | (segment.access & 1) << 2) as usize;
        let file_end = segment.at + segment.file_size;
        let whole_end = (segment.at + segment.size + 4095) & !4095;
        let next_page = (file_end + 4095) & !4095;
        let mut answer = 0;
        if segment.file_size != 0 {
            answer = kernel(9, &[base + start, file_end - start, access, 0x12, file as usize, segment.from & !4095]);
        }
        if answer >= 0 && whole_end > next_page {
            answer = kernel(9, &[base + next_page, whole_end - next_page, access, 0x32, usize::MAX, 0]);
        }
        if answer < 0 {
            fail("cannot map the library ", path);
            return null_mut();
        }
        if segment.size > segment.file_size && segment.access & 2 != 0 {
            core::ptr::write_bytes((base + file_end) as Address, 0, next_page.min(segment.at + segment.size) - file_end);
        }
    }
    library = pages((core::mem::size_of::<Library>() + 4095) & !4095) as *mut Library; // full of zeros
    (*library).base = base;
    (*library).device = about[0];
    (*library).file = about[1];
    (*library).next = LIBRARIES;
    LIBRARIES = library;
    take_segments(library, segments);
    library
}

unsafe fn take_segments(library: *mut Library, segments: &[Segment]) {
    let base = (*library).base;
    for segment in segments {
        if segment.kind == OWN_VALUES {
            OWN_COUNT += 1;
            OWN[OWN_COUNT] = library;
            (*library).values = Values { from: base + segment.at, file_size: segment.file_size, size: segment.size, align: segment.align, number: OWN_COUNT };
        }
    }
    for segment in segments {
        if segment.kind == DYNAMIC {
            read_dynamic(library, (base + segment.at) as *const usize);
        }
    }
}

// Writes the addresses that are known only now
unsafe fn change(library: *mut Library) -> bool {
    let base = (*library).base;
    let mut good = !FAILED;
    for &(from, size) in [(*library).changes[0], (*library).changes[1]].iter() {
        for i in 0..size / 24 {
            let change = &*(from as *const Change).add(i);
            let at = (base + change.at) as *mut usize;
            let symbol = (*library).symbols.add(change.kind >> 32);
            let mut value = 0;
            let kind = change.kind as u32;
            if kind == 1 || kind == 6 || kind == 7 {
                let name = (*library).texts.add((*symbol).name as usize);
                if (*symbol).section != 0 {
                    value = base + (*symbol).value;
                } else {
                    value = find(library, name).0;
                    if value == 0 {
                        value = names::find(name);
                    }
                    if value == 0 && (*symbol).kind >> 4 != 2 {
                        good = fail("a library needs what is nowhere: ", name);
                    }
                }
            }
            match kind {
                0 => {}
                1 => *at = value + change.add,
                6 | 7 => *at = value,
                8 => *at = base + change.add,
                16 | 17 => {
                    // a variable of the threads: number of its library, and its place there
                    let mut owner = library as *const Library;
                    if change.kind >> 32 != 0 {
                        value = (*symbol).value;
                        if (*symbol).section == 0 {
                            let found = find(library, (*library).texts.add((*symbol).name as usize));
                            owner = found.1;
                            value = found.0.wrapping_sub((*owner).base);
                        }
                    }
                    *at = if kind == 16 { (*owner).values.number } else { value + change.add };
                }
                _ => good = fail("a library has an unknown kind of address", b"\0".as_ptr()),
            }
        }
    }
    (*library).changes = [(0, 0); 2];
    good
}

unsafe fn initialize(library: *mut Library) {
    let (from, size) = (*library).initializers;
    (*library).initializers = (0, 0);
    for i in 0..size / 8 {
        let function = *(from as *const usize).add(i);
        if function != 0 && function != usize::MAX {
            let function: extern "C" fn(usize, *const Address, *const Address) = core::mem::transmute(function);
            function(ARGUMENTS.0, ARGUMENTS.1 as *const Address, process::environ);
        }
    }
}
pub static mut ARGUMENTS: (usize, usize) = (0, 0); // of the program: count and place

// ------ A program that a linker made: the kernel says where its segments are

#[cfg(not(r3))]
pub unsafe fn begin(environment: *const usize) {
    let mut at = environment;
    while *at != 0 {
        at = at.add(1);
    }
    at = at.add(1);
    let mut segments = 0;
    let mut count = 0;
    while *at != 0 {
        match *at {
            3 => segments = *at.add(1),
            5 => count = *at.add(1),
            _ => {}
        }
        at = at.add(2);
    }
    let program = pages((core::mem::size_of::<Library>() + 4095) & !4095) as *mut Library;
    LIBRARIES = program;
    take_segments(program, core::slice::from_raw_parts(segments as *const Segment, count));
    if FAILED || !change(program) {
        say(text(MESSAGE.as_ptr()));
        say(b"\n");
        process::_exit(127);
    }
    initialize(program);
}

// ------ Values of the threads

const MOST: usize = 511;
static mut OWN: [*mut Library; MOST + 1] = [null_mut(); MOST + 1]; // with their numbers
static mut OWN_COUNT: usize = 0;

#[repr(C)]
pub struct Place {
    number: usize,
    distance: usize,
}

#[no_mangle]
pub unsafe extern "C" fn __tls_get_addr(place: *const Place) -> Address {
    let thread = own_thread();
    if !(*thread).variables.is_null() {
        let block = *(*thread).variables.add((*place).number);
        if !block.is_null() {
            return block.add((*place).distance);
        }
    }
    first_use(place)
}

unsafe fn first_use(place: *const Place) -> Address {
    let thread = own_thread();
    if (*thread).variables.is_null() {
        (*thread).variables = pages((MOST + 1) * 8) as *mut Address;
    }
    let values = &(*OWN[(*place).number]).values;
    let mut block = null_mut();
    memory::posix_memalign(&mut block, values.align.max(16), values.size);
    core::ptr::copy_nonoverlapping(values.from as *const u8, block, values.file_size);
    core::ptr::write_bytes(block.add(values.file_size), 0, values.size - values.file_size);
    *(*thread).variables.add((*place).number) = block;
    block.add((*place).distance)
}

pub unsafe fn end_variables(variables: *mut Address) {
    if !variables.is_null() {
        for i in 1..=OWN_COUNT {
            memory::free(*variables.add(i));
        }
        memory::munmap(variables as usize, (MOST + 1) * 8);
    }
}

// ------ What programs call

#[no_mangle]
pub unsafe extern "C" fn dlopen(path: *const u8, _way: i32) -> Address {
    LOCK.lock();
    FAILED = false;
    let library = if path.is_null() { LIBRARIES } else { load(path) };
    LOCK.unlock();
    if FAILED { null_mut() } else { library as Address }
}

#[no_mangle]
pub unsafe extern "C" fn dlsym(library: Address, name: *const u8) -> Address {
    let mut at = 0;
    if (library as usize).wrapping_add(1) > 1 {
        at = find(library as *const Library, name).0;
    }
    if at == 0 {
        at = names::find(name);
    }
    if at == 0 {
        fail("there is no ", name);
    }
    at as Address
}

#[no_mangle]
pub unsafe extern "C" fn dlerror() -> *const u8 {
    if !FAILED {
        return core::ptr::null();
    }
    FAILED = false;
    MESSAGE.as_ptr()
}
// A library stays, somebody may still hold an address in it
#[no_mangle]
pub unsafe extern "C" fn dlclose(_library: Address) -> i32 {
    0
}
// Only for tracing back calls, which does not happen here
#[no_mangle]
pub unsafe extern "C" fn dl_iterate_phdr(_each: usize, _argument: usize) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn dladdr(address: usize, to: *mut [usize; 4]) -> i32 {
    // Only for the program itself, whose parts are all this near: its path, no name of the function
    static mut PATH: [u8; 4097] = [0; 4097];
    let here = dl_iterate_phdr as usize;
    if address.max(here) - address.min(here) >> 31 != 0 {
        return 0;
    }
    if kernel(89, &[b"/proc/self/exe\0".as_ptr() as usize, PATH.as_mut_ptr() as usize, 4096]) <= 0 {
        return 0;
    }
    *to = [PATH.as_ptr() as usize, 0, 0, 0];
    1
}
