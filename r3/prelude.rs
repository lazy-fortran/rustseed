// The C text in front of every file: types and what the steps need as functions
use crate::*;

pub fn emit_prelude() {
    out(b"#define SMALL extern inline __attribute__((gnu_inline))
typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef unsigned long u64;
typedef unsigned int u128 __attribute__((mode(TI)));
typedef signed char s8;
typedef short s16;
typedef int s32;
typedef long s64;
typedef int s128 __attribute__((mode(TI)));
typedef float f32;
typedef double f64;
typedef u16 loose_u16 __attribute__((aligned(1)));
typedef u32 loose_u32 __attribute__((aligned(1)));
typedef u64 loose_u64 __attribute__((aligned(1)));
typedef u128 loose_u128 __attribute__((aligned(1)));
typedef f32 loose_f32 __attribute__((aligned(1)));
typedef f64 loose_f64 __attribute__((aligned(1)));
#define FUNCTION static inline __attribute__((unused))

#define stop() __builtin_trap()

FUNCTION f32 f32_of(u32 bits) { union { u32 bits; f32 x; } n; n.bits = bits; return n.x; }
FUNCTION f64 f64_of(u64 bits) { union { u64 bits; f64 x; } n; n.bits = bits; return n.x; }

/* bits */
FUNCTION u32 ones_u32(u32 x) { return __builtin_popcount(x); }
FUNCTION u8 ones_u8(u8 x) { return __builtin_popcount(x); }
FUNCTION u16 ones_u16(u16 x) { return __builtin_popcount(x); }
FUNCTION u64 ones_u64(u64 x) { return __builtin_popcountl(x); }
FUNCTION u128 ones_u128(u128 x) { return ones_u64(x) + ones_u64(x >> 64); }
FUNCTION u32 leading_u32(u32 x) { return x ? __builtin_clz(x) : 32; }
FUNCTION u8 leading_u8(u8 x) { return leading_u32(x) - 24; }
FUNCTION u16 leading_u16(u16 x) { return leading_u32(x) - 16; }
FUNCTION u64 leading_u64(u64 x) { return x ? __builtin_clzl(x) : 64; }
FUNCTION u128 leading_u128(u128 x) { return x >> 64 ? leading_u64(x >> 64) : 64 + leading_u64(x); }
FUNCTION u32 trailing_u32(u32 x) { return x ? __builtin_ctz(x) : 32; }
FUNCTION u8 trailing_u8(u8 x) { return x ? __builtin_ctz(x) : 8; }
FUNCTION u16 trailing_u16(u16 x) { return x ? __builtin_ctz(x) : 16; }
FUNCTION u64 trailing_u64(u64 x) { return x ? __builtin_ctzl(x) : 64; }
FUNCTION u128 trailing_u128(u128 x) { return (u64)x ? trailing_u64(x) : 64 + trailing_u64(x >> 64); }
FUNCTION u8 swap_bytes_u8(u8 x) { return x; }
FUNCTION u16 swap_bytes_u16(u16 x) { return x << 8 | x >> 8; }
FUNCTION u32 swap_bytes_u32(u32 x) { return x << 24 | (x & 0xff00) << 8 | (x >> 8 & 0xff00) | x >> 24; }
FUNCTION u64 swap_bytes_u64(u64 x) { return (u64)swap_bytes_u32(x) << 32 | swap_bytes_u32(x >> 32); }
FUNCTION u128 swap_bytes_u128(u128 x) { return (u128)swap_bytes_u64(x) << 64 | swap_bytes_u64(x >> 64); }
FUNCTION u8 reverse_u8(u8 x) {
    x = x << 4 | x >> 4;
    x = (x & 0x33) << 2 | (x >> 2 & 0x33);
    return (x & 0x55) << 1 | (x >> 1 & 0x55);
}
FUNCTION u16 reverse_u16(u16 x) { return (u16)(reverse_u8(x) << 8) | reverse_u8(x >> 8); }
FUNCTION u32 reverse_u32(u32 x) { return (u32)reverse_u16(x) << 16 | reverse_u16(x >> 16); }
FUNCTION u64 reverse_u64(u64 x) { return (u64)reverse_u32(x) << 32 | reverse_u32(x >> 32); }
FUNCTION u128 reverse_u128(u128 x) { return (u128)reverse_u64(x) << 64 | reverse_u64(x >> 64); }

/* whether a product does not fit */
#define MANY(U, S, WIDE, SWIDE) \\
FUNCTION u8 many_##U(U a, U b) { WIDE p = (WIDE)a * b; return p != (U)p; } \\
FUNCTION u8 many_signed_##U(U a, U b) { SWIDE p = (SWIDE)(S)a * (S)b; return p != (S)p; }
MANY(u8, s8, u32, s32)
MANY(u16, s16, u64, s64)
MANY(u32, s32, u64, s64)
MANY(u64, s64, u128, s128)
FUNCTION u8 many_u128(u128 a, u128 b) { return b != 0 && a > ~(u128)0 / b; }
FUNCTION u8 many_signed_u128(u128 a, u128 b) {
    u128 x = (s128)a < 0 ? -a : a, y = (s128)b < 0 ? -b : b;
    u128 most = (~(u128)0 >> 1) + (((s128)a < 0) != ((s128)b < 0));
    return y != 0 && x > most / y;
}

/* real numbers */
FUNCTION f32 plus_f32(f32 x) { return __builtin_fabsf(x); }
FUNCTION f64 plus_f64(f64 x) { return __builtin_fabs(x); }
FUNCTION f32 sign_of_f32(f32 x, f32 y) { return __builtin_copysignf(x, y); }
FUNCTION f64 sign_of_f64(f64 x, f64 y) { return __builtin_copysign(x, y); }
#define WHOLE(U, S, BITS, F) \\
FUNCTION U u##BITS##_##F(F x) { \\
    F end = (F)((U)1 << (BITS - 1)) * 2; \\
    return !(x > 0) ? 0 : x >= end ? (U)~(U)0 : (U)x; \\
} \\
FUNCTION U s##BITS##_##F(F x) { \\
    F end = (F)((U)1 << (BITS - 1)); \\
    return x != x ? 0 : x >= end ? (U)((U)~(U)0 >> 1) : x < -end ? (U)((U)1 << (BITS - 1)) : (U)(S)x; \\
}
#define WHOLES(F) WHOLE(u8, s8, 8, F) WHOLE(u16, s16, 16, F) WHOLE(u32, s32, 32, F) WHOLE(u64, s64, 64, F) WHOLE(u128, s128, 128, F)
WHOLES(f32)
WHOLES(f64)

/* memory that several threads use */
#if __GNUC__ == 4 && __GNUC_MINOR__ == 0 && defined(__x86_64__)
#define COMPARE_SWAP(U, LETTER) \\
FUNCTION U compare_swap_##U(u64 at, U old, U value) { \\
    U before; \\
    __asm__ __volatile__(\"lock; cmpxchg\" LETTER \" %2, %1\" : \"=a\"(before), \"+m\"(*(volatile U *)at) \\
        : \"q\"(value), \"0\"(old) : \"memory\", \"cc\"); \\
    return before; \\
}
#define fence() __asm__ __volatile__(\"mfence\" : : : \"memory\")
#else
#define COMPARE_SWAP(U, LETTER) \\
FUNCTION U compare_swap_##U(u64 at, U old, U value) { return __sync_val_compare_and_swap((U *)at, old, value); }
#define fence() __sync_synchronize()
#endif
#ifdef __x86_64__
#define barrier() __asm__ __volatile__(\"\" : : : \"memory\")
#else
#define barrier() fence()
#endif
COMPARE_SWAP(u8, \"b\")
COMPARE_SWAP(u16, \"w\")
COMPARE_SWAP(u32, \"l\")
COMPARE_SWAP(u64, \"q\")
#define CHANGE(NAME, U, RESULT) \\
FUNCTION U NAME##_##U(u64 at, U x) { \\
    U old = *(volatile U *)at, before; \\
    while ((before = compare_swap_##U(at, old, RESULT)) != old) old = before; \\
    return old; \\
}
#define CHANGES(U, S) \\
CHANGE(swap, U, x) CHANGE(fetch_add, U, old + x) CHANGE(fetch_and, U, old & x) CHANGE(fetch_or, U, old | x) \\
CHANGE(fetch_xor, U, old ^ x) CHANGE(fetch_nand, U, ~(old & x)) \\
CHANGE(fetch_max, U, old > x ? old : x) CHANGE(fetch_min, U, old < x ? old : x) \\
CHANGE(fetch_max_signed, U, (S)old > (S)x ? old : x) CHANGE(fetch_min_signed, U, (S)old < (S)x ? old : x)
CHANGES(u8, s8)
CHANGES(u16, s16)
CHANGES(u32, s32)
CHANGES(u64, s64)
");
}
