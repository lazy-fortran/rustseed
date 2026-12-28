// The library in system/: threads, files, other programs, real and long numbers
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU8, AtomicUsize, Ordering::*};
use std::sync::{mpsc, Arc, Condvar, Mutex, RwLock};
use std::time::Duration;
use std::{env, fs, process, thread};

struct AtEnd(&'static str, mpsc::Sender<String>);
impl Drop for AtEnd {
    fn drop(&mut self) {
        self.1.send(format!("end of {}", self.0)).unwrap();
    }
}
thread_local!(static OWN: std::cell::RefCell<Option<AtEnd>> = std::cell::RefCell::new(None));

fn threads() {
    let sum = Arc::new(Mutex::new(0u64));
    let count = Arc::new(AtomicUsize::new(0));
    let all: Vec<_> = (0..8u64)
        .map(|i| {
            let (sum, count) = (sum.clone(), count.clone());
            thread::spawn(move || {
                for n in 0..5000 {
                    *sum.lock().unwrap() += n * i;
                    count.fetch_add(1, Relaxed);
                }
                vec![i; 3]
            })
        })
        .collect();
    let back: Vec<Vec<u64>> = all.into_iter().map(|t| t.join().unwrap()).collect();
    println!("{} {} {:?}", sum.lock().unwrap(), count.load(SeqCst), back[7]);

    let (to, from) = mpsc::channel();
    let own = to.clone();
    thread::Builder::new()
        .name("named".to_string())
        .stack_size(300000)
        .spawn(move || {
            OWN.with(|o| *o.borrow_mut() = Some(AtEnd("thread", own.clone())));
            own.send(format!("in {:?}", thread::current().name())).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
    drop(to);
    println!("{:?}", from.iter().collect::<Vec<_>>());

    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let other = pair.clone();
    let t = thread::spawn(move || {
        thread::sleep(Duration::from_millis(20));
        *other.0.lock().unwrap() = true;
        other.1.notify_all();
    });
    let mut ready = pair.0.lock().unwrap();
    while !*ready {
        ready = pair.1.wait(ready).unwrap();
    }
    println!("ready {}", pair.1.wait_timeout(ready, Duration::from_millis(5)).unwrap().1.timed_out());
    t.join().unwrap();

    let map = Arc::new(RwLock::new(HashMap::new()));
    let writers: Vec<_> = (0..4)
        .map(|i| {
            let map = map.clone();
            thread::spawn(move || {
                for n in 0..200 {
                    map.write().unwrap().insert((i, n), i * n);
                    assert!(map.read().unwrap().contains_key(&(i, n)));
                }
            })
        })
        .collect();
    writers.into_iter().for_each(|t| t.join().unwrap());
    println!("{} {}", map.read().unwrap().len(), map.read().unwrap()[&(3, 199)]);
}

fn files() -> std::io::Result<()> {
    let folder = env::temp_dir().join(format!("r3-test-{}", process::id()));
    fs::create_dir_all(folder.join("a/b"))?;
    let path = folder.join("a/text");
    let mut file = fs::OpenOptions::new().read(true).write(true).create(true).open(&path)?;
    write!(file, "one\ntwo\n{}", "x".repeat(10000))?;
    file.seek(SeekFrom::Start(4))?;
    let mut three = [0; 3];
    file.read_exact(&mut three)?;
    println!("{:?} {}", std::str::from_utf8(&three), file.metadata()?.len());
    fs::rename(&path, folder.join("a/other"))?;
    std::os::unix::fs::symlink("other", folder.join("a/link"))?;
    let mut names: Vec<_> = fs::read_dir(folder.join("a"))?.map(|e| e.map(|e| (e.file_name(), e.file_type().unwrap().is_dir()))).collect::<Result<_, _>>()?;
    names.sort();
    println!("{:?}", names);
    println!("{}", fs::canonicalize(folder.join("a/b/../link"))? == fs::canonicalize(&folder)?.join("a/other"));
    println!("{:?}", fs::read(&path).map_err(|e| (e.kind(), e.to_string())));
    fs::remove_file(folder.join("a/other"))?;
    fs::remove_dir_all(&folder)?;
    println!("{}", folder.exists());
    Ok(())
}

fn programs() -> std::io::Result<()> {
    env::set_var("R3_TEST", "set");
    let out = process::Command::new("sh").arg("-c").arg("echo $R3_TEST $OTHER; cat; exit 3").env("OTHER", "too").stdin(process::Stdio::piped()).stdout(process::Stdio::piped()).spawn().and_then(|mut child| {
        child.stdin.take().unwrap().write_all(b"from the parent")?;
        child.wait_with_output()
    })?;
    println!("{:?} {:?}", String::from_utf8_lossy(&out.stdout), out.status.code());
    println!("{:?}", process::Command::new("no-such-program").spawn().map(|_| ()).map_err(|e| e.kind()));
    println!("{:?} {:?}", process::Command::new("pwd").current_dir("/").output()?.stdout, env::var("NOT_SET").is_err());
    Ok(())
}

fn long_numbers() {
    let mut a: u128 = 0x0123456789abcdef_fedcba9876543210;
    let mut b: i128 = -12345678901234567890123456789;
    for i in [1u32, 7, 63, 64, 65, 100, 127].iter() {
        println!("{:x} {:x} {} {}", a << i, a >> i, b >> i, b << (i % 30));
        println!("{} {} {}", a.rotate_left(*i), a / (*i as u128 + (1 << 70)), b % (*i as i128 * 1000000007));
        a = a.wrapping_mul(0x1000000000000000000013b).wrapping_add(*i as u128);
        b = b.wrapping_mul(-97) - *i as i128;
    }
    println!("{:?} {:?}", a.checked_mul(3), 5u128.checked_mul(1 << 125));
    println!("{:?} {:?} {:?}", i128::MIN.checked_mul(-1), i128::MIN.checked_mul(1), (1i128 << 126).checked_mul(-2));
    println!("{} {} {} {}", a.count_ones(), a.leading_zeros(), (a << 77).trailing_zeros(), (a >> 90).leading_zeros());
    println!("{:x} {:x} {}", a.swap_bytes(), a.reverse_bits(), !a);
    println!("{} {} {}", a > 1 << 127, b < 0, a == a + 1 - 1);
    println!("{} {} {} {}", a as f64, b as f64, a as f32, 1e30f64 as i128);
    println!("{} {} {}", -5.5f64 as u128, f64::NAN as i128, a as u64 as i8);
}

// The method max of 1.54 gives another result for NaN with Cranelift, a mistake that later versions do not have
extern "C" {
    fn fmax(a: f64, b: f64) -> f64;
    fn fmin(a: f64, b: f64) -> f64;
}

fn real_numbers() {
    let numbers = [0.0f64, -0.0, 0.5, 1.5, 2.5, -2.5, 3.7, -3.7, 1e10, 1e300, 255.9, 256.0, 65536.5, 4294967296.5, 9.3e18, 1.9e19, -1e40, f64::NAN, f64::INFINITY];
    for x in numbers.iter() {
        println!("{:e} {:e} {:e} {:e} {:e}", x.floor(), x.ceil(), x.round(), x.trunc(), x % 1.7);
        println!("{} {} {} {} {} {} {} {}", *x as u8, *x as i8, *x as u16, *x as i16, *x as u32, *x as i32, *x as u64, *x as i64);
        println!("{} {:e} {:e} {:e}", *x as f32, x.abs().sqrt(), unsafe { fmax(*x, 1.0) }, unsafe { fmin(*x, 1.0) });
        println!("{} {} {} {} {}", *x < 1.5, *x <= 1.5, *x > 1.5, *x == 2.5, *x != *x);
    }
    println!("{} {} {}", 2f64.max(3.0), 2f64.min(3.0), 7f32.max(-7.0));
    println!("{:.12} {:.12} {:.12} {:.12}", 2f64.powf(0.5), 1000f64.log10(), 10f64.ln(), 8f64.log2());
    println!("{:.12} {:.12} {} {}", 1f64.exp(), 1.1f64.powi(20), (-2f64).powi(3), 2f32.powi(-3));
    println!("{} {} {}", u64::MAX as f64, u64::MAX as f32, i64::MIN as f64);
    println!("{} {}", 16777217u32 as f32, (1u64 << 63 | 1 << 39 | 1) as f32);
}

fn angles() {
    for x in [0.3f64, -1.0, 0.99, 2.5, 100.0, 1e22, -4.4e300].iter() {
        println!("{} {} {} {} {} {}", x.sin(), x.cos(), x.tan(), x.atan(), x.atan2(-2.0), x.hypot(3.0));
        println!("{} {} {} {} {} {} {} {}", x.asin(), x.acos(), x.sinh(), x.cosh(), x.tanh(), x.exp_m1(), x.ln_1p(), x.cbrt());
        println!("{:e} {} {}", x.mul_add(1.0 / 3.0, -x / 3.0), (*x as f32).mul_add(0.1, 1e-9), (*x as f32).sin());
    }
}

// Names that need no other computer, and a connection to this one
fn computers() -> std::io::Result<()> {
    use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
    for name in ["127.0.0.1", "::1", "2001:db8::7:8", "::ffff:1.2.3.4", "1:2:3:4:5:6:7:8"].iter() {
        println!("{:?}", (*name, 80).to_socket_addrs()?.next());
    }
    println!("{}", ("localhost", 443).to_socket_addrs()?.any(|a| a.to_string() == "127.0.0.1:443"));
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let address = listener.local_addr()?;
    let other = thread::spawn(move || -> std::io::Result<String> {
        let mut stream = TcpStream::connect(address)?;
        stream.write_all(b"question")?;
        stream.shutdown(Shutdown::Write)?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    });
    let (mut stream, _) = listener.accept()?;
    let mut question = Vec::new();
    stream.read_to_end(&mut question)?;
    question.reverse();
    stream.write_all(&question)?;
    drop(stream);
    println!("{}", other.join().unwrap()?);
    Ok(())
}

// Blocks at multiples of large powers of two
fn blocks() {
    use std::alloc::{alloc, dealloc, realloc, Layout};
    for power in 0..22 {
        for size in [1usize, 100, 5000, 40000, 300000].iter() {
            let layout = Layout::from_size_align(*size, 1 << power).unwrap();
            unsafe {
                let mut blocks = [alloc(layout), alloc(layout)];
                assert!(blocks.iter().all(|b| *b as usize % layout.align() == 0));
                blocks[0].write_bytes(7, *size);
                blocks[1].write_bytes(8, *size);
                blocks[0] = realloc(blocks[0], layout, 2 * size);
                assert!(blocks[0] as usize % layout.align() == 0);
                assert!((0..*size).all(|i| *blocks[0].add(i) == 7 && *blocks[1].add(i) == 8));
                dealloc(blocks[0], Layout::from_size_align(2 * size, 1 << power).unwrap());
                dealloc(blocks[1], layout);
            }
        }
    }
}

// Parts of a date in the order of C, from the second to the day of the year
fn dates() {
    extern "C" {
        fn gmtime_r(time: *const i64, to: *mut [i32; 14]) -> *mut [i32; 14];
        fn timegm(date: *mut [i32; 14]) -> i64;
    }
    for time in [0i64, 951782399, 951782400, 4107542400, -1, -2208988801].iter() {
        let mut date = [0i32; 14];
        unsafe {
            gmtime_r(time, &mut date);
            let mut copy = date;
            println!("{:?} {}", &date[..8], timegm(&mut copy) - time);
        }
    }
}

fn whole_numbers() {
    let shorts = [0i16, 1, -1, 255, 256, i16::MIN, i16::MAX];
    for a in shorts.iter() {
        for b in shorts.iter() {
            print!("{:?} {:?} {:?} {:?} {} ", a.checked_add(*b), a.checked_mul(*b), a.checked_div(*b), a.checked_rem(*b), a < b);
            print!("{} {} {} ", (*a as u16) < (*b as u16), a.wrapping_mul(*b) as u8, a.saturating_sub(*b));
        }
        println!("{} {} {} {} {}", a.count_ones(), a.leading_zeros(), a.trailing_zeros(), a.swap_bytes(), a.reverse_bits());
    }
    let ints = [0u32, 1, 7, 0x7fffffff, 0x80000000, u32::MAX];
    for a in ints.iter() {
        for b in ints.iter() {
            print!("{:?} {:?} {:?} {} {} ", a.checked_add(*b), a.checked_mul(*b), a.checked_div(*b), a < b, (*a as i32) < (*b as i32));
            print!("{} {} {} ", *a as u64 * *b as u64, *a as i32 as i64, (*a as u64) << 4 | *b as u64);
        }
        println!("{} {} {} {}", a >> 3, *a as i32 >> 3, a.rotate_right(9), a.leading_zeros());
    }
    let longs = [0u64, 3, u64::MAX, 1 << 63, u64::MAX / 3];
    for a in longs.iter() {
        for b in longs.iter() {
            print!("{:?} {:?} {:?} {} {} ", a.checked_mul(*b), (*a as i64).checked_mul(*b as i64), a.checked_rem(*b), a < b, a <= b);
        }
        println!("{} {}", a.swap_bytes(), a.reverse_bits());
    }
}

fn shared_numbers() {
    let (a, b, c) = (AtomicU8::new(200), AtomicU16::new(7), AtomicU32::new(1 << 31));
    println!("{} {} {}", a.fetch_add(100, SeqCst), a.fetch_nand(12, SeqCst), a.load(SeqCst));
    println!("{} {} {}", b.swap(65535, SeqCst), b.fetch_sub(1, SeqCst), b.fetch_and(255, SeqCst));
    println!("{} {} {}", c.fetch_max(5, SeqCst), c.fetch_min(5, SeqCst), c.fetch_xor(1, SeqCst));
    println!("{:?} {:?}", c.compare_exchange(4, 9, SeqCst, SeqCst), c.compare_exchange(4, 9, SeqCst, SeqCst));
}

fn main() {
    threads();
    files().unwrap();
    programs().unwrap();
    long_numbers();
    real_numbers();
    angles();
    dates();
    blocks();
    computers().unwrap();
    whole_numbers();
    shared_numbers();
}
