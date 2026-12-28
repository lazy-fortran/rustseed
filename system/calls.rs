// The numbers of the calls in this library are those of x86-64. The other processors have the same calls with common numbers, but
// without old ones that a newer call contains: this gives the call for them, with its arguments
const HERE: usize = -100isize as usize; // paths begin in the folder of the process
const LINK_ITSELF: usize = 0x100;
const REMOVE_FOLDER: usize = 0x200;

#[cfg_attr(target_arch = "x86_64", allow(dead_code))]
pub fn common(number: usize, [a, b, c, d, e, f]: [usize; 6], time: &mut [usize; 2]) -> (usize, [usize; 6]) {
    let same = match number {
        // Old calls
        2 => return (56, [HERE, a, b, c, 0, 0]),            // open, openat
        4 => return (79, [HERE, a, b, 0, 0, 0]),            // stat, newfstatat
        6 => return (79, [HERE, a, b, LINK_ITSELF, 0, 0]),  // lstat
        7 => {
            // poll, ppoll: milliseconds become seconds and billionths. Below 0 there is no end
            let endless = (c as i32) < 0;
            *time = [c / 1000, c % 1000 * 1000000];
            return (73, [a, b, if endless { 0 } else { time.as_ptr() as usize }, 0, 0, 0]);
        }
        21 => return (48, [HERE, a, b, 0, 0, 0]),           // access, faccessat
        22 => return (59, [a, 0, 0, 0, 0, 0]),              // pipe, pipe2
        33 if a == b => return (25, [a, 1, 0, 0, 0, 0]),    // dup2 of a file to itself: fcntl, which knows whether it is open
        33 => return (24, [a, b, 0, 0, 0, 0]),              // dup2, dup3
        57 => return (220, [17, 0, 0, 0, 0, 0]),            // fork, clone with a signal at its end
        82 => return (276, [HERE, a, HERE, b, 0, 0]),       // rename, renameat2
        83 => return (34, [HERE, a, b, 0, 0, 0]),           // mkdir, mkdirat
        84 => return (35, [HERE, a, REMOVE_FOLDER, 0, 0, 0]), // rmdir, unlinkat
        86 => return (37, [HERE, a, HERE, b, 0, 0]),        // link, linkat
        87 => return (35, [HERE, a, 0, 0, 0, 0]),           // unlink, unlinkat
        88 => return (36, [a, HERE, b, 0, 0, 0]),           // symlink, symlinkat
        89 => return (78, [HERE, a, b, c, 0, 0]),           // readlink, readlinkat
        90 => return (53, [HERE, a, b, 0, 0, 0]),           // chmod, fchmodat
        92 => return (54, [HERE, a, b, c, 0, 0]),           // chown, fchownat
        94 => return (54, [HERE, a, b, c, LINK_ITSELF, 0]), // lchown, fchownat
        97 => return (261, [0, a, 0, b, 0, 0]),             // getrlimit, prlimit64
        133 => return (33, [HERE, a, b, c, 0, 0]),          // mknod, mknodat
        160 => return (261, [0, a, b, 0, 0, 0]),            // setrlimit, prlimit64
        // Files
        0 => 63,    // read
        1 => 64,    // write
        3 => 57,    // close
        5 => 80,    // fstat
        8 => 62,    // lseek
        16 => 29,   // ioctl
        17 => 67,   // pread64
        18 => 68,   // pwrite64
        19 => 65,   // readv
        20 => 66,   // writev
        32 => 23,   // dup
        40 => 71,   // sendfile
        72 => 25,   // fcntl
        73 => 32,   // flock
        74 => 82,   // fsync
        75 => 83,   // fdatasync
        77 => 46,   // ftruncate
        79 => 17,   // getcwd
        80 => 49,   // chdir
        91 => 52,   // fchmod
        93 => 55,   // fchown
        95 => 166,  // umask
        137 => 43,  // statfs
        138 => 44,  // fstatfs
        161 => 51,  // chroot
        217 => 61,  // getdents64
        257 => 56,  // openat
        258 => 34,  // mkdirat
        262 => 79,  // newfstatat
        263 => 35,  // unlinkat
        264 => 276, // renameat, renameat2 without flags
        265 => 37,  // linkat
        268 => 53,  // fchmodat
        275 => 76,  // splice
        280 => 88,  // utimensat
        293 => 59,  // pipe2
        332 => 291, // statx
        // Memory
        9 => 222,   // mmap
        10 => 226,  // mprotect
        11 => 215,  // munmap
        26 => 227,  // msync
        28 => 233,  // madvise
        149 => 228, // mlock
        150 => 229, // munlock
        // Connections
        41 => 198,  // socket
        42 => 203,  // connect
        44 => 206,  // sendto
        45 => 207,  // recvfrom
        46 => 211,  // sendmsg
        47 => 212,  // recvmsg
        48 => 210,  // shutdown
        49 => 200,  // bind
        50 => 201,  // listen
        51 => 204,  // getsockname
        52 => 205,  // getpeername
        53 => 199,  // socketpair
        54 => 208,  // setsockopt
        55 => 209,  // getsockopt
        288 => 242, // accept4
        // Processes, threads and signals
        13 => 134,  // rt_sigaction
        14 => 135,  // rt_sigprocmask
        24 => 124,  // sched_yield
        39 => 172,  // getpid
        59 => 221,  // execve
        60 => 93,   // exit
        61 => 260,  // wait4
        247 => 95,  // waitid
        62 => 129,  // kill
        109 => 154, // setpgid
        110 => 173, // getppid
        112 => 157, // setsid
        131 => 132, // sigaltstack
        141 => 140, // setpriority
        157 => 167, // prctl
        186 => 178, // gettid
        202 => 98,  // futex
        203 => 122, // sched_setaffinity
        204 => 123, // sched_getaffinity
        218 => 96,  // set_tid_address
        231 => 94,  // exit_group
        234 => 131, // tgkill
        // The rest
        35 => 101,  // nanosleep
        230 => 115, // clock_nanosleep
        63 => 160,  // uname
        96 => 169,  // gettimeofday
        98 => 165,  // getrusage
        102 => 174, // getuid
        104 => 176, // getgid
        105 => 146, // setuid
        106 => 144, // setgid
        107 => 175, // geteuid
        108 => 177, // getegid
        116 => 159, // setgroups
        228 => 113, // clock_gettime
        318 => 278, // getrandom
        452 => 452, // fchmodat2
        _ => usize::MAX, // the kernel answers that it does not know this
    };
    (same, [a, b, c, d, e, f])
}
