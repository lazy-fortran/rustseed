// The functions that a loaded library finds here by their names
use crate::*;

struct Name(&'static str, *const ());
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
        access chdir chmod chown close closedir dirfd dup dup2 fchmod fcntl fdatasync fdopendir flock fstat64 fstatat64 fstatfs
        fsync ftruncate ftruncate64 futimes getcwd ioctl isatty link linkat lseek lseek64 lstat64 lutimes mkdir open open64 openat openat64 opendir
        pipe pipe2 poll pread pread64 puts pwrite pwrite64 read readdir64 readdir64_r readlink readv realpath rename rmdir sendfile sendfile64 stat64
        statfs statx symlink unlink unlinkat utimensat utimes write writev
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
        _exit atexit chroot clock_gettime execve execvp exit fork getegid getenv geteuid getgid getpid getppid getpwuid_r getrandom
        getrlimit getrusage gettimeofday getuid nanosleep posix_spawn_file_actions_adddup2 posix_spawn_file_actions_destroy
        posix_spawn_file_actions_init posix_spawnattr_destroy posix_spawnattr_init posix_spawnattr_setflags
        posix_spawnattr_setsigdefault posix_spawnattr_setsigmask posix_spawnp prctl sched_getaffinity sched_setaffinity setenv
        setgid setgroups setpgid setpriority setrlimit setsid setuid sleep syscall sysconf uname unsetenv usleep waitpid
    }
    processor {
        sqrt sqrtf
    }
    signals {
        _Unwind_Backtrace _Unwind_DeleteException _Unwind_FindEnclosingFunction _Unwind_GetCFA _Unwind_GetIP _Unwind_RaiseException
        _Unwind_Resume abort kill pthread_kill pthread_sigmask raise sigaction sigaddset sigaltstack sigemptyset sigfillset signal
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
        pthread_setname_np pthread_setspecific sched_yield
    }
    time {
        gmtime_r localtime_r mktime timegm tzset
    }
}

// Of the package psm, in the language of the processor
extern "C" {
    fn rust_psm_on_stack();
    fn rust_psm_replace_stack();
    fn rust_psm_stack_direction();
    fn rust_psm_stack_pointer();
}
static OTHERS: [Name; 4] = [
    Name("rust_psm_on_stack", rust_psm_on_stack as *const ()),
    Name("rust_psm_replace_stack", rust_psm_replace_stack as *const ()),
    Name("rust_psm_stack_direction", rust_psm_stack_direction as *const ()),
    Name("rust_psm_stack_pointer", rust_psm_stack_pointer as *const ()),
];

pub unsafe fn find(name: *const u8) -> usize {
    let name = text(name);
    if name == b"environ" {
        return core::ptr::addr_of!(process::environ) as usize;
    }
    match NAMES.iter().chain(OTHERS.iter()).find(|own| own.0.as_bytes() == name) {
        Some(own) => own.1 as usize,
        None => 0,
    }
}
