// What the A2 runtime gives to R3, for a build with rustc or R3 itself: input, output and tables.
// A table is a global array. Its memory is taken at the first use, every index is checked.
use std::io::{Read, Write};
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicU8, AtomicUsize, Ordering::Relaxed};

macro_rules! table {
    ($name:ident, $cell:ty, $value:ty, $raw:ty) => {
        pub struct $name<const N: usize>(AtomicPtr<$cell>);

        impl<const N: usize> $name<N> {
            pub const fn new() -> Self {
                $name(AtomicPtr::new(std::ptr::null_mut()))
            }

            #[inline(always)]
            fn cell(&self, i: usize) -> &$cell {
                let mut start = self.0.load(Relaxed);
                if start.is_null() {
                    let layout = std::alloc::Layout::array::<$cell>(N).unwrap();
                    start = unsafe { std::alloc::alloc_zeroed(layout) } as *mut $cell;
                    assert!(!start.is_null());
                    self.0.store(start, Relaxed);
                }
                assert!(i < N);
                unsafe { &*start.add(i) }
            }

            #[inline(always)]
            pub fn at(&self, i: usize) -> $value {
                self.cell(i).load(Relaxed) as $value
            }

            #[inline(always)]
            pub fn put(&self, i: usize, value: $value) {
                self.cell(i).store(value as $raw, Relaxed);
            }
        }
    };
}

table!(Bytes, AtomicU8, u8, u8);
table!(Table, AtomicU32, usize, u32);
table!(Wide, AtomicUsize, usize, usize);

pub struct Number(AtomicUsize);

impl Number {
    pub const fn new() -> Self {
        Number(AtomicUsize::new(0))
    }
    #[inline(always)]
    pub fn get(&self) -> usize {
        self.0.load(Relaxed)
    }
    #[inline(always)]
    pub fn set(&self, value: usize) {
        self.0.store(value, Relaxed);
    }
    // The present value, one more afterwards
    #[inline(always)]
    pub fn next(&self) -> usize {
        let value = self.get();
        self.set(value + 1);
        value
    }
}

const BLOCK: usize = 65536;
static INPUT: Bytes<BLOCK> = Bytes::new();
static INPUT_AT: Number = Number::new();
static INPUT_END: Number = Number::new();
static OUTPUT: Bytes<BLOCK> = Bytes::new();
static OUTPUT_AT: Number = Number::new();

pub fn get_byte() -> i64 {
    if INPUT_AT.get() == INPUT_END.get() {
        let mut block = [0u8; BLOCK];
        let n = std::io::stdin().read(&mut block).unwrap();
        for i in 0..n {
            INPUT.put(i, block[i]);
        }
        INPUT_AT.set(0);
        INPUT_END.set(n);
        if n == 0 {
            return -1;
        }
    }
    INPUT.at(INPUT_AT.next()) as i64
}

fn flush() {
    let mut block = [0u8; BLOCK];
    let n = OUTPUT_AT.get();
    for i in 0..n {
        block[i] = OUTPUT.at(i);
    }
    std::io::stdout().write_all(&block[..n]).unwrap();
    OUTPUT_AT.set(0);
}

pub fn put_byte(byte: usize) {
    if OUTPUT_AT.get() == BLOCK {
        flush();
    }
    OUTPUT.put(OUTPUT_AT.next(), byte as u8);
}

pub fn put_error_byte(byte: usize) {
    std::io::stderr().write_all(&[byte as u8]).unwrap();
}

pub fn stop(status: usize) -> ! {
    flush();
    std::process::exit(status as i32)
}
