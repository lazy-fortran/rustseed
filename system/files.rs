// Files and folders
use crate::*;
use core::ptr::null_mut;

macro_rules! plain {
    ($($number:literal $name:ident($($argument:ident),*);)*) => {$(
        #[no_mangle]
        pub unsafe extern "C" fn $name($($argument: usize),*) -> isize {
            call($number, &[$($argument),*])
        }
    )*};
}
plain! {
    1 write(file, from, size);
    19 readv(file, list, count);
    20 writev(file, list, count);
    17 pread64(file, to, size, at);
    18 pwrite64(file, from, size, at);
    8 lseek64(file, distance, from);
    80 chdir(path);
    90 chmod(path, mode);
    91 fchmod(file, mode);
    92 chown(path, user, group);
    93 fchown(file, user, group);
    94 lchown(path, user, group);
    95 umask(mode);
    73 flock(file, what);
    74 fsync(file);
    75 fdatasync(file);
    77 ftruncate64(file, size);
    82 rename(from, to);
    264 renameat(folder, from, other, to);
    83 mkdir(path, mode);
    258 mkdirat(folder, path, mode);
    84 rmdir(path);
    86 link(from, to);
    87 unlink(path);
    88 symlink(from, to);
    89 readlink(path, to, size);
    265 linkat(folder, from, other, to, flags);
    263 unlinkat(folder, path, flags);
    280 utimensat(folder, path, times, flags);
    16 ioctl(file, what, with);
    7 poll(list, count, time);
    21 access(path, way);
    8 lseek(file, distance, from);
    17 pread(file, to, size, at);
    18 pwrite(file, from, size, at);
    77 ftruncate(file, size);
    40 sendfile(to, from, at, size);
    40 sendfile64(to, from, at, size);
    32 dup(file);
    22 pipe(to);
    137 statfs(path, to);
    138 fstatfs(file, to);
    275 splice(from, start, to, at, size, flags);
    332 statx(folder, path, flags, mask, to);
}

// These numbers have fewer bits, and those that are missing count
#[no_mangle]
pub unsafe extern "C" fn fchmodat(folder: i32, path: *const u8, mode: u32, flags: i32) -> i32 {
    // The old call knows no flags
    call(if flags == 0 { 268 } else { 452 }, &[folder as usize, path as usize, mode as usize, flags as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn futimens(file: usize, times: usize) -> isize {
    utimensat(file, 0, times, 0)
}
#[no_mangle]
pub unsafe extern "C" fn mkfifo(path: *const u8, mode: u32) -> i32 {
    call(133, &[path as usize, (mode | 0o10000) as usize, 0]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn close(file: i32) -> i32 {
    call(3, &[file as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn dup2(from: i32, to: i32) -> i32 {
    call(33, &[from as usize, to as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn pipe2(to: *mut i32, flags: i32) -> i32 {
    call(293, &[to as usize, flags as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn read(file: i32, to: Address, size: usize) -> isize {
    call(0, &[file as usize, to as usize, size])
}
#[no_mangle]
pub unsafe extern "C" fn open(path: *const u8, flags: i32, mode: u32) -> i32 {
    call(2, &[path as usize, flags as usize, mode as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn open64(path: *const u8, flags: i32, mode: u32) -> i32 {
    open(path, flags, mode)
}
#[no_mangle]
pub unsafe extern "C" fn openat(folder: i32, path: *const u8, flags: i32, mode: u32) -> i32 {
    call(257, &[folder as usize, path as usize, flags as usize, mode as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn openat64(folder: i32, path: *const u8, flags: i32, mode: u32) -> i32 {
    openat(folder, path, flags, mode)
}
#[no_mangle]
pub unsafe extern "C" fn fcntl(file: i32, what: i32, with: usize) -> i32 {
    call(72, &[file as usize, what as usize, with]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn isatty(file: i32) -> i32 {
    let mut settings = [0u8; 64];
    (call(16, &[file as usize, 0x5401, settings.as_mut_ptr() as usize]) == 0) as i32
}
#[no_mangle]
pub unsafe extern "C" fn stat64(path: *const u8, to: Address) -> i32 {
    call(4, &[path as usize, to as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn fstat64(file: i32, to: Address) -> i32 {
    call(5, &[file as usize, to as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn fstat(file: i32, to: Address) -> i32 {
    fstat64(file, to)
}
#[no_mangle]
pub unsafe extern "C" fn lstat64(path: *const u8, to: Address) -> i32 {
    call(6, &[path as usize, to as usize]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn fstatat64(folder: i32, path: *const u8, to: Address, flags: i32) -> i32 {
    call(262, &[folder as usize, path as usize, to as usize, flags as usize]) as i32
}

#[no_mangle]
pub unsafe extern "C" fn getcwd(to: Address, size: usize) -> Address {
    if call(79, &[to as usize, size]) < 0 { null_mut() } else { to }
}

// The kernel shows the whole path of an open file
#[no_mangle]
pub unsafe extern "C" fn realpath(path: *const u8, to: Address) -> Address {
    let file = open(path, 0o12000000, 0); // only to name it, closed in other programs
    if file < 0 {
        return null_mut();
    }
    let mut link = [0u8; 32];
    link[..14].copy_from_slice(b"/proc/self/fd/");
    let mut digits = 1;
    while file / 10i32.pow(digits) != 0 {
        digits += 1;
    }
    for i in 0..digits {
        link[14 + i as usize] = b'0' + (file / 10i32.pow(digits - 1 - i) % 10) as u8;
    }
    let own = to.is_null();
    let to = if own { memory::malloc(4097) } else { to };
    let length = call(89, &[link.as_ptr() as usize, to as usize, 4095]);
    let error = *threads::__errno_location();
    close(file);
    if length < 0 {
        if own {
            memory::free(to);
        }
        *threads::__errno_location() = error;
        return null_mut();
    }
    *to.add(length as usize) = 0;
    to
}

// ------ Folders

#[repr(C)]
pub struct Folder {
    file: i32,
    at: usize,
    end: usize,
    entries: [usize; 4096], // number, distance, length, kind, name
}

#[no_mangle]
pub unsafe extern "C" fn fdopendir(file: i32) -> *mut Folder {
    let folder = memory::malloc(core::mem::size_of::<Folder>()) as *mut Folder;
    if !folder.is_null() {
        (*folder).file = file;
        (*folder).at = 0;
        (*folder).end = 0;
    }
    folder
}

#[no_mangle]
pub unsafe extern "C" fn opendir(path: *const u8) -> *mut Folder {
    let folder = if cfg!(target_arch = "aarch64") { 0o40000 } else { 0o200000 };
    let file = open(path, folder | 0o2000000, 0); // closed in other programs
    if file < 0 { null_mut() } else { fdopendir(file) }
}

#[no_mangle]
pub unsafe extern "C" fn closedir(folder: *mut Folder) -> i32 {
    let answer = close((*folder).file);
    memory::free(folder as Address);
    answer
}

#[no_mangle]
pub unsafe extern "C" fn dirfd(folder: *mut Folder) -> i32 {
    (*folder).file
}

#[no_mangle]
pub unsafe extern "C" fn readdir64(folder: *mut Folder) -> Address {
    let entries = core::ptr::addr_of_mut!((*folder).entries) as Address;
    if (*folder).at == (*folder).end {
        let n = call(217, &[(*folder).file as usize, entries as usize, 32768]);
        if n <= 0 {
            return null_mut();
        }
        (*folder).at = 0;
        (*folder).end = n as usize;
    }
    let entry = entries.add((*folder).at);
    (*folder).at += *(entry.add(16) as *const u16) as usize;
    entry
}

#[no_mangle]
pub unsafe extern "C" fn readdir64_r(folder: *mut Folder, to: Address, result: *mut Address) -> i32 {
    *threads::__errno_location() = 0;
    let entry = readdir64(folder);
    *result = null_mut();
    if entry.is_null() {
        return *threads::__errno_location();
    }
    core::ptr::copy_nonoverlapping(entry, to, *(entry.add(16) as *const u16) as usize);
    *result = to;
    0
}

// Times as seconds and millionths, the kernel wants billionths
unsafe fn set_times(folder: i32, path: *const u8, times: *const [usize; 4], flags: usize) -> i32 {
    if times.is_null() {
        return call(280, &[folder as usize, path as usize, 0, flags]) as i32;
    }
    let [a, b, c, d] = *times;
    let own = [a, b * 1000, c, d * 1000];
    call(280, &[folder as usize, path as usize, own.as_ptr() as usize, flags]) as i32
}
const HERE: i32 = -100;
#[no_mangle]
pub unsafe extern "C" fn utimes(path: *const u8, times: *const [usize; 4]) -> i32 {
    set_times(HERE, path, times, 0)
}
#[no_mangle]
pub unsafe extern "C" fn lutimes(path: *const u8, times: *const [usize; 4]) -> i32 {
    set_times(HERE, path, times, 0x100)
}
#[no_mangle]
pub unsafe extern "C" fn futimes(file: i32, times: *const [usize; 4]) -> i32 {
    set_times(file, core::ptr::null(), times, 0)
}

// Writes a line
#[no_mangle]
pub unsafe extern "C" fn puts(line: *const u8) -> i32 {
    write(1, line as usize, texts::strlen(line));
    write(1, b"\n".as_ptr() as usize, 1) as i32
}
