// The process: environment, begin and end, others that it starts, time
use crate::*;
use core::ptr::{addr_of_mut, null_mut};

#[no_mangle]
pub static mut environ: *mut Address = null_mut();

// What the kernel says about the computer: pairs of kind and value behind the environment of the start
#[no_mangle]
pub unsafe extern "C" fn getauxval(kind: usize) -> usize {
    let (count, arguments) = loading::ARGUMENTS;
    let mut at = (arguments as *const usize).add(count + 1);
    while *at != 0 {
        at = at.add(1);
    }
    at = at.add(1);
    while *at != 0 {
        if *at == kind {
            return *at.add(1);
        }
        at = at.add(2);
    }
    *threads::__errno_location() = 2;
    0
}

// ------ Environment: a list of texts NAME=VALUE

unsafe fn place_of(name: &[u8]) -> *mut Address {
    let mut at = environ;
    if at.is_null() {
        return null_mut();
    }
    while !(*at).is_null() {
        let mut i = 0;
        while i < name.len() && *(*at).add(i) == name[i] {
            i += 1;
        }
        if i == name.len() && *(*at).add(i) == b'=' {
            return at;
        }
        at = at.add(1);
    }
    null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn getenv(name: *const u8) -> Address {
    let name = text(name);
    let at = place_of(name);
    if at.is_null() { null_mut() } else { (*at).add(name.len() + 1) }
}

unsafe fn count(list: *const Address) -> usize {
    let mut n = 0;
    while !list.is_null() && !(*list.add(n)).is_null() {
        n += 1;
    }
    n
}

#[no_mangle]
pub unsafe extern "C" fn setenv(name: *const u8, value: *const u8, over: i32) -> i32 {
    let (name, value) = (text(name), text(value));
    let at = place_of(name);
    if !at.is_null() && over == 0 {
        return 0;
    }
    // old texts and lists may still be in use, so they stay
    let new = memory::malloc(name.len() + value.len() + 2);
    if new.is_null() {
        return -1;
    }
    core::ptr::copy_nonoverlapping(name.as_ptr(), new, name.len());
    *new.add(name.len()) = b'=';
    core::ptr::copy_nonoverlapping(value.as_ptr(), new.add(name.len() + 1), value.len());
    *new.add(name.len() + value.len() + 1) = 0;
    if !at.is_null() {
        *at = new;
        return 0;
    }
    let n = count(environ);
    let list = memory::malloc(8 * (n + 2)) as *mut Address;
    if list.is_null() {
        return -1;
    }
    core::ptr::copy_nonoverlapping(environ, list, n);
    *list.add(n) = new;
    *list.add(n + 1) = null_mut();
    environ = list;
    0
}

#[no_mangle]
pub unsafe extern "C" fn unsetenv(name: *const u8) -> i32 {
    let mut at = place_of(text(name));
    while !at.is_null() && !(*at).is_null() {
        *at = *at.add(1);
        at = at.add(1);
    }
    0
}

// ------ End

#[no_mangle]
pub unsafe extern "C" fn _exit(status: i32) -> ! {
    loop {
        kernel(231, &[status as usize]);
    }
}

type AtExit = unsafe extern "C" fn();
static mut AT_EXIT: [Option<AtExit>; 64] = [None; 64];
static mut AT_EXITS: usize = 0;

#[no_mangle]
pub unsafe extern "C" fn atexit(function: AtExit) -> i32 {
    if AT_EXITS == 64 {
        return -1;
    }
    AT_EXIT[AT_EXITS] = Some(function);
    AT_EXITS += 1;
    0
}

#[no_mangle]
pub unsafe extern "C" fn exit(status: i32) -> ! {
    threads::end_objects();
    while AT_EXITS > 0 {
        AT_EXITS -= 1;
        if let Some(function) = AT_EXIT[AT_EXITS] {
            function();
        }
    }
    _exit(status)
}

// ------ Other programs

#[no_mangle]
pub unsafe extern "C" fn fork() -> i32 {
    let child = call(57, &[]) as i32;
    if child == 0 {
        threads::after_fork();
    }
    child
}

#[no_mangle]
pub unsafe extern "C" fn execve(path: *const u8, arguments: *const Address, environment: *const Address) -> i32 {
    call(59, &[path as usize, arguments as usize, environment as usize]) as i32
}

// Looks for the program in the folders of PATH unless its name has a /
unsafe fn search_and_run(name: *const u8, arguments: *const Address, environment: *const Address) -> i32 {
    let own = text(name);
    if own.contains(&b'/') {
        return execve(name, arguments, environment);
    }
    let path = getenv(b"PATH\0".as_ptr());
    let folders = if path.is_null() { b"/usr/local/bin:/bin:/usr/bin" } else { text(path) };
    let mut denied = false;
    for folder in folders.split(|c| *c == b':') {
        let mut whole = [0u8; 4096];
        if folder.len() + own.len() + 2 > whole.len() {
            continue;
        }
        whole[..folder.len()].copy_from_slice(folder);
        let mut end = folder.len();
        if end > 0 {
            whole[end] = b'/';
            end += 1;
        }
        whole[end..end + own.len()].copy_from_slice(own);
        execve(whole.as_ptr(), arguments, environment);
        match *threads::__errno_location() {
            13 => denied = true,
            2 | 20 => {}
            _ => return -1,
        }
    }
    *threads::__errno_location() = if denied { 13 } else { 2 };
    -1
}

#[no_mangle]
pub unsafe extern "C" fn execvp(name: *const u8, arguments: *const Address) -> i32 {
    search_and_run(name, arguments, environ)
}

#[no_mangle]
pub unsafe extern "C" fn waitpid(process: i32, status: *mut i32, way: i32) -> i32 {
    call(61, &[process as usize, status as usize, way as usize]) as i32
}

#[no_mangle]
pub unsafe extern "C" fn waitid(kind: u32, process: u32, information: usize, way: i32) -> i32 {
    call(247, &[kind as usize, process as usize, information, way as usize, 0]) as i32
}

const SET_GROUP: i16 = 2;
const SET_DEFAULT: i16 = 4;
const SET_MASK: i16 = 8;

#[repr(C)]
pub struct SpawnAttributes {
    flags: i16,
    default: [usize; 16],
    mask: [usize; 16],
    group: i32,
}
#[repr(C)]
pub struct SpawnActions {
    count: usize,
    copies: [(i32, i32); 9],
}

#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_init(attributes: *mut SpawnAttributes) -> i32 {
    attributes.write(SpawnAttributes { flags: 0, default: [0; 16], mask: [0; 16], group: 0 });
    0
}
#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_destroy(_attributes: *mut SpawnAttributes) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_setflags(attributes: *mut SpawnAttributes, flags: i16) -> i32 {
    (*attributes).flags = flags;
    0
}
#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_setpgroup(attributes: *mut SpawnAttributes, group: i32) -> i32 {
    (*attributes).group = group;
    0
}
#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_setsigdefault(attributes: *mut SpawnAttributes, set: *const [usize; 16]) -> i32 {
    (*attributes).default = *set;
    0
}
#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_setsigmask(attributes: *mut SpawnAttributes, set: *const [usize; 16]) -> i32 {
    (*attributes).mask = *set;
    0
}
#[no_mangle]
pub unsafe extern "C" fn posix_spawn_file_actions_init(actions: *mut SpawnActions) -> i32 {
    (*actions).count = 0;
    0
}
#[no_mangle]
pub unsafe extern "C" fn posix_spawn_file_actions_destroy(_actions: *mut SpawnActions) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn posix_spawn_file_actions_adddup2(actions: *mut SpawnActions, from: i32, to: i32) -> i32 {
    if (*actions).count == 9 {
        return ENOMEM;
    }
    (*actions).copies[(*actions).count] = (from, to);
    (*actions).count += 1;
    0
}

// The child says through a pipe why it could not start the program
#[no_mangle]
pub unsafe extern "C" fn posix_spawnp(
    process: *mut i32,
    name: *const u8,
    actions: *const SpawnActions,
    attributes: *const SpawnAttributes,
    arguments: *const Address,
    environment: *const Address,
) -> i32 {
    let mut pipe = [0i32; 2];
    if files::pipe2(pipe.as_mut_ptr(), 0o2000000) < 0 {
        return *threads::__errno_location();
    }
    let child = fork();
    if child < 0 {
        let error = *threads::__errno_location();
        files::close(pipe[0]);
        files::close(pipe[1]);
        return error;
    }
    if child == 0 {
        start_child(name, actions, attributes, arguments, environment, pipe[1]);
    }
    files::close(pipe[1]);
    let mut error = 0i32;
    loop {
        let n = kernel(0, &[pipe[0] as usize, &mut error as *mut i32 as usize, 4]);
        if n != -(EINTR as isize) {
            break;
        }
    }
    files::close(pipe[0]);
    if error != 0 {
        waitpid(child, null_mut(), 0);
        return error;
    }
    *process = child;
    0
}

unsafe fn start_child(name: *const u8, actions: *const SpawnActions, attributes: *const SpawnAttributes, arguments: *const Address, environment: *const Address, pipe: i32) -> ! {
    if !attributes.is_null() {
        if (*attributes).flags & SET_DEFAULT != 0 {
            for signal in 1..65 {
                if (*attributes).default[0] >> (signal - 1) & 1 == 1 {
                    signals::signal(signal, 0);
                }
            }
        }
        if (*attributes).flags & SET_GROUP != 0 {
            setpgid(0, (*attributes).group as usize);
        }
        if (*attributes).flags & SET_MASK != 0 {
            signals::sigprocmask(2, &(*attributes).mask as *const _ as usize, 0);
        }
    }
    let mut good = true;
    if !actions.is_null() {
        for i in 0..(*actions).count {
            let (from, to) = (*actions).copies[i];
            if from == to {
                files::fcntl(from, 2, 0);
            } else {
                good = good && files::dup2(from, to) >= 0;
            }
        }
    }
    if good {
        search_and_run(name, arguments, environment);
    }
    kernel(1, &[pipe as usize, threads::__errno_location() as usize, 4]);
    _exit(127)
}

// ------ Who and what

#[no_mangle]
pub unsafe extern "C" fn syscall(number: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> isize {
    or_error(processor::system_call(number, a, b, c, d, e, f)) // the caller knows the numbers of its processor
}

// Programs ask the C library of Linux what it is able to do
#[no_mangle]
pub extern "C" fn gnu_get_libc_version() -> *const u8 {
    b"2.30\0".as_ptr()
}

macro_rules! plain {
    ($($number:literal $name:ident($($argument:ident),*);)*) => {$(
        #[no_mangle]
        pub unsafe extern "C" fn $name($($argument: usize),*) -> i32 {
            call($number, &[$($argument),*]) as i32
        }
    )*};
}
plain! {
    39 getpid();
    110 getppid();
    102 getuid();
    104 getgid();
    107 geteuid();
    108 getegid();
    105 setuid(user);
    106 setgid(group);
    116 setgroups(count, groups);
    109 setpgid(process, group);
    112 setsid();
    203 sched_setaffinity(process, size, set);
    204 sched_getaffinity(process, size, set);
    97 getrlimit(kind, limits);
    160 setrlimit(kind, limits);
    98 getrusage(whose, usage);
    63 uname(to);
    228 clock_gettime(clock, to);
    96 gettimeofday(to, zone);
    35 nanosleep(time, rest);
    157 prctl(what, a, b, c, d);
    161 chroot(path);
    141 setpriority(kind, whose, to);
}

#[no_mangle]
pub unsafe extern "C" fn sysconf(what: i32) -> isize {
    match what {
        2 => 100,                // ticks in a second
        4 => 1024,               // open files
        0 => 2097152,            // bytes of arguments
        30 => 4096,              // bytes of a page
        69 | 70 => 1024,         // for getpwuid_r
        75 => 16384,             // least stack of a thread
        83 | 84 => {
            let mut set = [0usize; 128];
            sched_getaffinity(0, 1024, set.as_mut_ptr() as usize);
            set.iter().map(|n| n.count_ones() as isize).sum()
        }
        _ => {
            *threads::__errno_location() = EINVAL;
            -1
        }
    }
}

// Gives the error as its result
#[no_mangle]
pub unsafe extern "C" fn clock_nanosleep(clock: i32, way: i32, time: usize, rest: usize) -> i32 {
    -kernel(230, &[clock as usize, way as usize, time, rest]) as i32
}
#[no_mangle]
pub unsafe extern "C" fn sleep(seconds: u32) -> u32 {
    let time = [seconds as usize, 0];
    nanosleep(time.as_ptr() as usize, 0);
    0
}
#[no_mangle]
pub unsafe extern "C" fn usleep(time: u32) -> i32 {
    let time = [time as usize / 1000000, time as usize % 1000000 * 1000];
    nanosleep(time.as_ptr() as usize, 0)
}

#[no_mangle]
pub unsafe extern "C" fn getrandom(to: usize, size: usize, flags: usize) -> isize {
    call(318, &[to, size, flags])
}

// ------ Users, from the file /etc/passwd: name:password:number:group:text:folder:shell

#[repr(C)]
pub struct User {
    name: Address,
    password: Address,
    number: u32,
    group: u32,
    text: Address,
    folder: Address,
    shell: Address,
}

// The first room of the answer of uname is for the system, the second for the name of this computer
#[no_mangle]
pub unsafe extern "C" fn gethostname(to: Address, size: usize) -> i32 {
    let mut about = [0u8; 6 * 65];
    if uname(about.as_mut_ptr() as usize) != 0 {
        return -1;
    }
    let name = &about[65..];
    for i in 0..size.min(65) {
        *to.add(i) = name[i];
        if name[i] == 0 {
            return 0;
        }
    }
    *threads::__errno_location() = ENAMETOOLONG;
    -1
}

fn number_in(text: &[u8]) -> u32 {
    text.iter().fold(0, |n, c| n * 10 + (*c as u32).wrapping_sub(48) % 10)
}

#[no_mangle]
pub unsafe extern "C" fn getpwuid_r(number: u32, user: *mut User, room: Address, size: usize, result: *mut *mut User) -> i32 {
    find_user(None, number, user, room, size, result)
}

// The answer stays until the next call
#[no_mangle]
pub unsafe extern "C" fn getpwnam(name: *const u8) -> *mut User {
    static mut ROOM: [u8; 1024] = [0; 1024];
    static mut USER: core::mem::MaybeUninit<User> = core::mem::MaybeUninit::uninit();
    let mut result = null_mut();
    let name = core::slice::from_raw_parts(name, texts::strlen(name));
    let error = find_user(Some(name), 0, addr_of_mut!(USER) as *mut User, addr_of_mut!(ROOM) as Address, 1024, &mut result);
    if error != 0 {
        *threads::__errno_location() = error;
    }
    result
}

// By the name or, without one, by the number
unsafe fn find_user(name: Option<&[u8]>, number: u32, user: *mut User, room: Address, size: usize, result: *mut *mut User) -> i32 {
    *result = null_mut();
    let file = files::open(b"/etc/passwd\0".as_ptr(), 0o2000000, 0);
    if file < 0 {
        return *threads::__errno_location();
    }
    let mut length = 0; // of the line so far
    loop {
        if length == size {
            files::close(file);
            return ERANGE;
        }
        let end = files::read(file, room.add(length), 1) != 1;
        if !end && *room.add(length) != b'\n' {
            length += 1;
            continue;
        }
        let line = core::slice::from_raw_parts_mut(room, length);
        let mut starts = [0usize; 7];
        let mut parts = 1;
        for i in 0..length {
            if line[i] == b':' && parts < 7 {
                starts[parts] = i + 1;
                parts += 1;
            }
        }
        let fits = parts == 7
            && match name {
                Some(name) => &line[..starts[1] - 1] == name,
                None => number_in(&line[starts[2]..starts[3] - 1]) == number,
            };
        if fits {
            let group = number_in(&line[starts[3]..starts[4] - 1]);
            *room.add(length) = 0;
            for start in &starts[1..] {
                *room.add(start - 1) = 0;
            }
            let at = |i: usize| room.add(starts[i]);
            user.write(User { name: room, password: at(1), number, group, text: at(4), folder: at(5), shell: at(6) });
            *result = user;
            files::close(file);
            return 0;
        }
        if end {
            files::close(file);
            return 0;
        }
        length = 0;
    }
}
