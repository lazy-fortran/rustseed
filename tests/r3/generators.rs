#![feature(gen_blocks, impl_trait_in_assoc_type)]
struct M(Vec<(u32, String)>);
impl IntoIterator for M {
    type Item = String;
    type IntoIter = impl Iterator<Item = String>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter().map(|(n, s)| format!("{n}{s}"))
    }
}
fn up(n: u32) -> impl Iterator<Item = u32> {
    gen move {
        for i in 0..n {
            if i == 3 {
                continue;
            }
            yield i * i;
        }
    }
}
fn words<'a>(s: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    gen {
        for w in s.split(' ') {
            if w == "end" {
                return;
            }
            yield w;
        }
    }
}
fn main() {
    for s in M(vec![(1, "a".into()), (2, "b".into())]) {
        println!("{s}");
    }
    println!("{:?}", up(6).collect::<Vec<_>>());
    println!("{:?}", words("a b c end d").map(|w| w.len()).sum::<usize>());
    let [a, b] = vec![1, 2].try_into().unwrap();
    println!("{}", a + b);
    #[cfg(target_arch = "x86_64")]
    if a == 7 {
        unsafe {
            use std::arch::x86_64::*;
            let x = _mm_set_epi32(1, 2, 3, 4);
            let y = _mm_alignr_epi8(x, x, 4);
            let z = _mm_shuffle_epi32(y, 0b00_01_10_11);
            println!("{}", _mm_cvtsi128_si32(z));
        }
    }
}
