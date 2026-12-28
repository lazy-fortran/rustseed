// The functions that a loaded library finds here by their names
use crate::*;

pub struct Name(pub &'static str, pub *const ());
unsafe impl Sync for Name {}

macro_rules! names {
    ($($module:ident { $($name:ident)* })*) => {
        static NAMES: &[Name] = &[$($(Name(stringify!($name), $module::$name as *const ()),)*)*];
    };
}
names! {
    angles {
        acos acosf asin asinf atan atan2 atan2f atanf cbrt cbrtf cos cosf cosh coshf expm1 expm1f fdim fdimf fma fmaf hypot hypotf
        lgamma_r lgammaf_r log1p log1pf sin sinf sinh sinhf tan tanf tanh tanhf tgamma tgammaf
    }
    computers {
        __res_init freeaddrinfo gai_strerror getaddrinfo
    }
    files {
        access chdir chmod chown close closedir dirfd dup dup2 fchmod fchmodat fchown fcntl fdatasync fdopendir flock fstat fstat64 fstatat64 fstatfs
        fsync ftruncate ftruncate64 futimens futimes getcwd ioctl isatty lchown link linkat lseek lseek64 lstat64 lutimes mkdir mkdirat mkfifo open open64 openat openat64 opendir
        pipe pipe2 poll pread pread64 puts pwrite pwrite64 read readdir64 readdir64_r readlink readv realpath rename renameat rmdir sendfile sendfile64 splice stat64
        statfs statx symlink umask unlink unlinkat utimensat utimes write writev
    }
    loading {
        __tls_get_addr dl_iterate_phdr dladdr dlclose dlerror dlopen dlsym
    }
    memory {
        calloc free madvise malloc mlock mmap mmap64 mprotect msync munlock munmap posix_memalign realloc
    }
    network {
        accept4 bind connect getpeername getsockname getsockopt listen recv
        recvfrom recvmsg send sendmsg sendto setsockopt shutdown socket socketpair
    }
    numbers {
        ceil ceilf copysign copysignf exp exp2 exp2f expf fabs fabsf floor floorf fmax fmaxf fmin fminf fmod fmodf log log10 log10f log2 log2f logf nearbyint
        nearbyintf pow powf rint rintf round roundf trunc truncf
    }
    process {
        _exit atexit chroot clock_gettime clock_nanosleep execve execvp exit fork getauxval getegid getenv geteuid getgid getpid getppid getpwuid_r getrandom
        getrlimit getrusage gethostname getpwnam gettimeofday getuid gnu_get_libc_version nanosleep posix_spawn_file_actions_adddup2 posix_spawn_file_actions_destroy
        posix_spawn_file_actions_init posix_spawnattr_destroy posix_spawnattr_init posix_spawnattr_setflags posix_spawnattr_setpgroup
        posix_spawnattr_setsigdefault posix_spawnattr_setsigmask posix_spawnp prctl sched_getaffinity sched_setaffinity setenv
        setgid setgroups setpgid setpriority setrlimit setsid setuid sleep syscall sysconf uname unsetenv usleep waitid waitpid
    }
    processor {
        sqrt sqrtf
    }
    signals {
        _Unwind_Backtrace _Unwind_DeleteException _Unwind_FindEnclosingFunction _Unwind_GetCFA _Unwind_GetDataRelBase _Unwind_GetGR
        _Unwind_GetIP _Unwind_GetIPInfo _Unwind_GetLanguageSpecificData _Unwind_GetRegionStart _Unwind_GetTextRelBase
        _Unwind_RaiseException _Unwind_Resume _Unwind_SetGR _Unwind_SetIP abort kill pause pthread_kill pthread_sigmask raise sigaction sigaddset sigaltstack sigemptyset sigfillset signal
        sigprocmask backtrace backtrace_symbols_fd __deregister_frame __register_frame
    }
    texts {
        __xpg_strerror_r bcmp memchr memcmp memcpy memmove memrchr memset strcmp strlen
    }
    threads {
        __cxa_thread_atexit_impl __errno_location pthread_atfork pthread_attr_destroy pthread_attr_getguardsize
        pthread_attr_getstack pthread_attr_init pthread_attr_setdetachstate pthread_attr_setguardsize pthread_attr_setstacksize
        pthread_cond_broadcast pthread_cond_destroy pthread_cond_init pthread_cond_signal pthread_cond_timedwait pthread_cond_wait
        pthread_condattr_destroy pthread_condattr_init pthread_condattr_setclock pthread_create pthread_detach pthread_exit
        pthread_getattr_np pthread_getspecific pthread_join pthread_key_create pthread_key_delete pthread_mutex_destroy
        pthread_mutex_init pthread_mutex_lock pthread_mutex_trylock pthread_mutex_unlock pthread_mutexattr_destroy
        pthread_mutexattr_init pthread_mutexattr_settype pthread_rwlock_destroy pthread_rwlock_init pthread_rwlock_rdlock
        pthread_rwlock_tryrdlock pthread_rwlock_trywrlock pthread_rwlock_unlock pthread_rwlock_wrlock pthread_self
        sem_init sem_post sem_wait
        pthread_setname_np pthread_setspecific sched_yield
    }
    time {
        gmtime_r localtime_r mktime timegm tzset
    }
}

pub unsafe fn find(name: *const u8) -> usize {
    let name = text(name);
    if name == b"environ" {
        return core::ptr::addr_of!(process::environ) as usize;
    }
    match NAMES.iter().chain(processor::PSM.iter()).find(|own| own.0.as_bytes() == name) {
        Some(own) => own.1 as usize,
        None => 0,
    }
}
