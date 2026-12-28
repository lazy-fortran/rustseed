use std::cell::Cell;
#[derive(Clone, Copy, Debug)]
struct Ix(u32);
#[derive(Clone, Copy, Debug)]
struct Pair(u32, Option<u64>);
#[derive(Clone, Debug)]
struct Has(u32, String);
#[derive(Clone, Debug)]
struct Inner(u32, Cell<u8>);
#[derive(Clone, Copy, Debug)]
struct Big(u32, [u64; 9]);
fn numbers(n: usize, k: u32, s: &mut u64) -> Vec<u32> {
    (0..n)
        .map(|i| {
            *s ^= *s << 13;
            *s ^= *s >> 7;
            *s ^= *s << 17;
            ((*s >> 20) as u32 % k) << 16 | i as u32
        })
        .collect()
}
fn sum(v: impl Iterator<Item = u32>) -> u64 {
    v.fold(7u64, |a, x| a.wrapping_mul(1000003) ^ x as u64)
}
fn main() {
    let mut s = 88172645463325252u64;
    for n in [5, 12, 18, 20, 21, 30, 33, 40, 50, 64, 100, 300, 3000] {
        for k in [2, 5, 100] {
            let v = numbers(n, k, &mut s);
            let mut a: Vec<u32> = v.clone();
            a.sort_unstable_by_key(|x| x >> 16);
            let mut b: Vec<Ix> = v.iter().map(|x| Ix(*x)).collect();
            b.sort_unstable_by_key(|x| x.0 >> 16);
            let mut c: Vec<Pair> = v.iter().map(|x| Pair(*x, Some(3))).collect();
            c.sort_unstable_by_key(|x| x.0 >> 16);
            let mut d: Vec<Has> = v.iter().map(|x| Has(*x, String::new())).collect();
            d.sort_unstable_by_key(|x| x.0 >> 16);
            let mut e: Vec<Inner> = v.iter().map(|x| Inner(*x, Cell::new(1))).collect();
            e.sort_unstable_by_key(|x| x.0 >> 16);
            let mut f: Vec<Big> = v.iter().map(|x| Big(*x, [1; 9])).collect();
            f.sort_unstable_by_key(|x| x.0 >> 16);
            let mut g: Vec<Ix> = b.iter().rev().copied().collect();
            g.sort_by_key(|x| x.0 >> 16);
            let mut h: Vec<(u64, u64, usize)> = v.iter().map(|x| (*x as u64 >> 16, 5, *x as usize)).collect();
            h.sort_unstable_by_key(|x| (x.0, x.1));
            let mut i = d.clone();
            i.sort_by_cached_key(|x| (x.0 >> 16).to_string());
            println!(
                "{n} {k} {:x} {:x} {:x} {:x} {:x} {:x} {:x} {:x} {:x}",
                sum(a.into_iter()),
                sum(b.iter().map(|x| x.0)),
                sum(c.iter().map(|x| x.0)),
                sum(d.iter().map(|x| x.0)),
                sum(e.iter().map(|x| x.0)),
                sum(f.iter().map(|x| x.0)),
                sum(g.iter().map(|x| x.0)),
                sum(h.iter().map(|x| x.2 as u32)),
                sum(i.iter().map(|x| x.0))
            );
        }
    }
}
