// The bytes of the instructions: perhaps a prefix, the bits for long registers (REX), the operation, the operands (ModRM), a number
use crate::object::*;
use crate::{Answer, Operand, Operand::*};

const CONDITIONS: [&[&str]; 16] = [
    &["o"], &["no"], &["b", "c", "nae"], &["ae", "nb", "nc"], &["e", "z"], &["ne", "nz"], &["be", "na"], &["a", "nbe"],
    &["s"], &["ns"], &["p", "pe"], &["np", "po"], &["l", "nge"], &["ge", "nl"], &["le", "ng"], &["g", "nle"],
];
fn condition(name: &str) -> Option<u8> {
    CONDITIONS.iter().position(|names| names.contains(&name)).map(|n| n as u8)
}

// Without operands
const PLAIN: &[(&str, &[u8])] = &[
    ("ret", &[0xc3]), ("leave", &[0xc9]), ("nop", &[0x90]), ("ud2", &[0x0f, 0x0b]), ("int3", &[0xcc]), ("hlt", &[0xf4]),
    ("std", &[0xfd]), ("cld", &[0xfc]), ("cpuid", &[0x0f, 0xa2]), ("rdtsc", &[0x0f, 0x31]), ("rdpmc", &[0x0f, 0x33]), ("rdtscp", &[0x0f, 0x01, 0xf9]),
    ("xgetbv", &[0x0f, 0x01, 0xd0]), ("syscall", &[0x0f, 0x05]), ("pause", &[0xf3, 0x90]), ("pushfq", &[0x9c]), ("popfq", &[0x9d]),
    ("lfence", &[0x0f, 0xae, 0xe8]), ("mfence", &[0x0f, 0xae, 0xf0]), ("sfence", &[0x0f, 0xae, 0xf8]), ("cdq", &[0x99]), ("cqo", &[0x48, 0x99]),
    ("movsb", &[0xa4]), ("movsw", &[0x66, 0xa5]), ("movsq", &[0x48, 0xa5]), ("stosb", &[0xaa]), ("stosd", &[0xab]), ("stosq", &[0x48, 0xab]),
    ("lodsb", &[0xac]), ("scasb", &[0xae]), ("cmpsb", &[0xa6]), ("endbr64", &[0xf3, 0x0f, 0x1e, 0xfa]), ("emms", &[0x0f, 0x77]),
];
const CALCULATE: [&str; 8] = ["add", "or", "adc", "sbb", "and", "sub", "xor", "cmp"];
const SHIFT: [&str; 8] = ["rol", "ror", "rcl", "rcr", "shl", "shr", "", "sar"];
// With one operand: its name, the operation, the number in the place of the second register
const ONE: &[(&str, u8, u8)] = &[("not", 0xf7, 2), ("neg", 0xf7, 3), ("mul", 0xf7, 4), ("imul", 0xf7, 5), ("div", 0xf7, 6), ("idiv", 0xf7, 7), ("inc", 0xff, 0), ("dec", 0xff, 1)];
// About a single bit. The number stands in the place of the second register
const BIT: [&str; 4] = ["bt", "bts", "btr", "btc"];
// With an address of a fixed meaning
const STATE: &[(&str, &[u8], u8)] = &[
    ("fxsave", &[0x0f, 0xae], 0), ("fxrstor", &[0x0f, 0xae], 1), ("ldmxcsr", &[0x0f, 0xae], 2), ("stmxcsr", &[0x0f, 0xae], 3),
    ("fldcw", &[0xd9], 5), ("fnstcw", &[0xd9], 7), ("fnstenv", &[0xd9], 6), ("fldenv", &[0xd9], 4),
];
// For wide registers: a prefix, the operation from a register or the memory, that back to the memory
const WIDE: &[(&str, u8, &[u8], &[u8])] = &[
    ("movaps", 0, &[0x28], &[0x29]), ("movups", 0, &[0x10], &[0x11]), ("movapd", 0x66, &[0x28], &[0x29]), ("movupd", 0x66, &[0x10], &[0x11]),
    ("movdqa", 0x66, &[0x6f], &[0x7f]), ("movdqu", 0xf3, &[0x6f], &[0x7f]), ("movss", 0xf3, &[0x10], &[0x11]), ("movsd", 0xf2, &[0x10], &[0x11]),
    ("sqrtss", 0xf3, &[0x51], &[]), ("sqrtsd", 0xf2, &[0x51], &[]), ("cvtps2dq", 0x66, &[0x5b], &[]), ("xorps", 0, &[0x57], &[]), ("pxor", 0x66, &[0xef], &[]),
    ("roundss", 0x66, &[0x3a, 0x0a], &[]), ("roundsd", 0x66, &[0x3a, 0x0b], &[]),
    ("aesimc", 0x66, &[0x38, 0xdb], &[]), ("aesenc", 0x66, &[0x38, 0xdc], &[]), ("aesenclast", 0x66, &[0x38, 0xdd], &[]),
    ("aesdec", 0x66, &[0x38, 0xde], &[]), ("aesdeclast", 0x66, &[0x38, 0xdf], &[]), ("aeskeygenassist", 0x66, &[0x3a, 0xdf], &[]),
    ("pclmulqdq", 0x66, &[0x3a, 0x44], &[]), ("sha1nexte", 0, &[0x38, 0xc8], &[]), ("sha1msg1", 0, &[0x38, 0xc9], &[]),
    ("sha1msg2", 0, &[0x38, 0xca], &[]), ("sha256rnds2", 0, &[0x38, 0xcb], &[]), ("sha256msg1", 0, &[0x38, 0xcc], &[]),
    ("sha256msg2", 0, &[0x38, 0xcd], &[]), ("sha1rnds4", 0, &[0x3a, 0xcc], &[]),
];

// Whether the notation of AT&T can add a letter for the size
pub fn has_sizes(name: &str) -> bool {
    const OTHERS: [&str; 16] = ["mov", "movabs", "test", "push", "pop", "call", "jmp", "ret", "leave", "lea", "xchg", "xadd", "cmpxchg", "bsf", "bsr", "bswap"];
    !name.is_empty() && (CALCULATE.contains(&name) || SHIFT.contains(&name) || BIT.contains(&name) || OTHERS.contains(&name) || ONE.iter().any(|own| own.0 == name))
}
// Moves of registers of 16 or 32 bytes: the kind of their VEX, the operation from a register or the memory, that back to the memory
const WIDER: &[(&str, u8, u8, u8)] = &[
    ("vmovups", 0, 0x10, 0x11), ("vmovupd", 1, 0x10, 0x11), ("vmovaps", 0, 0x28, 0x29), ("vmovapd", 1, 0x28, 0x29), ("vmovdqa", 1, 0x6f, 0x7f),
    ("vmovdqu", 2, 0x6f, 0x7f),
];
// With only a register as target: a prefix, the operations and their names
const PACKED: &[(u8, &[(&str, u8)])] = &[
    (0, &[("andps", 0x54), ("andnps", 0x55), ("orps", 0x56), ("addps", 0x58), ("mulps", 0x59), ("subps", 0x5c), ("minps", 0x5d), ("divps", 0x5e), ("maxps", 0x5f)]),
    (0x66, &[
        ("andpd", 0x54), ("andnpd", 0x55), ("orpd", 0x56), ("xorpd", 0x57), ("addpd", 0x58), ("mulpd", 0x59), ("subpd", 0x5c), ("divpd", 0x5e),
        ("punpcklbw", 0x60), ("punpcklwd", 0x61), ("punpckldq", 0x62), ("pcmpgtb", 0x64), ("pcmpgtw", 0x65), ("pcmpgtd", 0x66),
        ("punpckhbw", 0x68), ("punpckhwd", 0x69), ("punpckhdq", 0x6a), ("punpcklqdq", 0x6c), ("punpckhqdq", 0x6d),
        ("pcmpeqb", 0x74), ("pcmpeqw", 0x75), ("pcmpeqd", 0x76), ("paddq", 0xd4), ("pmovmskb", 0xd7), ("pminub", 0xda), ("pand", 0xdb),
        ("pmaxub", 0xde), ("pandn", 0xdf), ("por", 0xeb), ("pmuludq", 0xf4), ("psadbw", 0xf6), ("psubb", 0xf8), ("psubw", 0xf9), ("psubd", 0xfa),
        ("psubq", 0xfb), ("paddb", 0xfc), ("paddw", 0xfd), ("paddd", 0xfe),
    ]),
];

fn size_of(operand: &Operand) -> u32 {
    match operand {
        Register { size, .. } | Memory { size, .. } => *size,
        Value(_) => 0,
    }
}

// Prefix, REX, operation and operands. The number of the register in the middle may also be a part of the operation. after is the count
// of bytes that follow, which an address relative to the next instruction needs
fn encode(object: &mut Object, prefix: u8, long: bool, operation: &[u8], middle: &Operand, other: &Operand, after: i64) -> Answer<()> {
    let (number, mut rex) = match middle {
        Register { size, number, high } => (*number, *size == 1 && *number >= 4 && !high),
        Value(value) => (value.number as u8, false),
        _ => return Err("a register is missing".to_string()),
    };
    let (b, x) = match other {
        Register { size, number, high } => {
            rex |= *size == 1 && *number >= 4 && !high;
            (*number, 0)
        }
        Memory { base, index, .. } => (base.filter(|b| *b != 255).unwrap_or(0), index.map_or(0, |i| i.0)),
        Value(_) => return Err("a register or an address is missing".to_string()),
    };
    if prefix != 0 {
        object.bytes(&[prefix]);
    }
    let bits = (long as u8) << 3 | (number >> 3 & 1) << 2 | (x >> 3) << 1 | b >> 3;
    if rex || bits != 0 {
        object.bytes(&[0x40 | bits]);
    }
    object.bytes(operation);
    place(object, number & 7, other, after)
}

// The operands themselves
fn place(object: &mut Object, number: u8, other: &Operand, after: i64) -> Answer<()> {
    let middle = number << 3;
    let (base, index, place) = match other {
        Register { number: own, .. } => {
            object.bytes(&[0xc0 | middle | own & 7]);
            return Ok(());
        }
        Memory { base, index, place, .. } => (base, index, place),
        Value(_) => return Err("a register or an address is missing".to_string()),
    };
    if *base == Some(255) {
        object.bytes(&[middle | 5]);
        match &place.name {
            Some(name) => object.refer(name, RELATIVE, place.number - 4 - after),
            None => return Err("an address without a name".to_string()),
        }
        object.bytes(&[0; 4]);
        return Ok(());
    }
    let long = place.name.is_some() || place.number != place.number as i8 as i64;
    let how = match base {
        None => 0,
        Some(_) if long => 0x80,
        Some(b) if place.number != 0 || b & 7 == 5 => 0x40,
        _ => 0,
    };
    match (base, index) {
        (Some(b), None) if b & 7 != 4 => object.bytes(&[how | middle | b & 7]),
        _ => {
            let (i, scale) = index.unwrap_or((4, 0));
            object.bytes(&[how | middle | 4, scale << 6 | (i & 7) << 3 | base.map_or(5, |b| b & 7)]);
        }
    }
    if let Some(name) = &place.name {
        object.refer(name, ABSOLUTE_4, place.number);
        object.bytes(&[0; 4]);
    } else if how == 0x40 {
        object.bytes(&[place.number as u8]);
    } else if how == 0x80 || base.is_none() {
        let number = place.number as i32;
        if number as i64 != place.number {
            return Err("an address with too large a number".to_string());
        }
        object.bytes(&number.to_le_bytes());
    }
    Ok(())
}

// VEX, the shorter beginning of instructions with three registers. map: 1, 2 for 0f 38, 3 for 0f 3a. kind: 1 for the prefix 66, 2 for f3
fn wide(object: &mut Object, (map, kind, w, l): (u8, u8, u8, u8), operation: u8, middle: &Operand, second: u8, other: &Operand) -> Answer<()> {
    let number = match middle {
        Register { number, .. } => *number,
        _ => return Err("a register is missing".to_string()),
    };
    let (b, x) = match other {
        Register { number, .. } => (*number, 0),
        Memory { base, index, .. } => (base.filter(|b| *b != 255).unwrap_or(0), index.map_or(0, |i| i.0)),
        Value(_) => return Err("a register or an address is missing".to_string()),
    };
    let not = |bit: u8| (bit >> 3 & 1) ^ 1;
    let last = (second ^ 15) << 3 | l << 2 | kind;
    if not(b) == 1 && not(x) == 1 && map == 1 && w == 0 {
        object.bytes(&[0xc5, not(number) << 7 | last]);
    } else {
        object.bytes(&[0xc4, not(number) << 7 | not(x) << 6 | not(b) << 5 | map, w << 7 | last]);
    }
    object.bytes(&[operation]);
    place(object, number & 7, other, 0)
}

fn small(number: i64) -> bool {
    number == number as i8 as i64
}

fn jump(object: &mut Object, operation: &[u8], to: &Operand) -> Answer<()> {
    if let Value(crate::Value { name: Some(name), number }) = to {
        object.bytes(operation);
        object.refer(name, CALL, number - 4);
        object.bytes(&[0; 4]);
        return Ok(());
    }
    Err("a name is missing".to_string())
}

pub fn write(object: &mut Object, name: &str, operands: &[Operand]) -> Answer<()> {
    // the instructions for texts say their registers sometimes, which are always the same
    let texts = name.starts_with("movs") || name.starts_with("stos");
    if operands.is_empty() || texts && matches!(operands[0], Memory { base: Some(7), .. }) && !matches!(operands[1], Register { size: 16, .. }) {
        let bytes = PLAIN.iter().find(|own| own.0 == name).ok_or("unknown instruction")?.1;
        object.bytes(bytes);
        return Ok(());
    }
    let size = operands.iter().map(size_of).find(|size| *size != 0).unwrap_or(8);
    let long = size == 8;
    let prefix = if size == 2 { 0x66 } else { 0 };
    // operations for bytes are one lower
    let byte = (size == 1) as u8;
    let n = |number: u8| Value(crate::Value { name: None, number: number as i64 });

    match operands {
        [to] => {
            let one = ONE.iter().find(|own| own.0 == name);
            if let Some((_, operation, number)) = one {
                return encode(object, prefix, long, &[operation - byte], &n(*number), to, 0);
            }
            if SHIFT.contains(&name) {
                return with_number(object, name, to, 1, (size, long, prefix, byte));
            }
            if let Some((_, operation, number)) = STATE.iter().find(|own| own.0 == name) {
                return encode(object, 0, false, operation, &n(*number), to, 0);
            }
            match (name, to) {
                ("push", Register { size: 8, number, .. }) | ("pop", Register { size: 8, number, .. }) => {
                    if *number >= 8 {
                        object.bytes(&[0x41]);
                    }
                    object.bytes(&[if name == "push" { 0x50 } else { 0x58 } + (number & 7)]);
                    Ok(())
                }
                ("push", Value(value)) if value.name.is_none() && small(value.number) => Ok(object.bytes(&[0x6a, value.number as u8])),
                ("push", Memory { .. }) => encode(object, 0, false, &[0xff], &n(6), to, 0),
                ("cmpxchg8b", Memory { .. }) => encode(object, 0, false, &[0x0f, 0xc7], &n(1), to, 0),
                ("cmpxchg16b", Memory { .. }) => encode(object, 0, true, &[0x0f, 0xc7], &n(1), to, 0),
                ("pop", Memory { .. }) => encode(object, 0, false, &[0x8f], &n(0), to, 0),
                ("call", Value(_)) => jump(object, &[0xe8], to),
                ("jmp", Value(_)) => jump(object, &[0xe9], to),
                ("call", _) => encode(object, 0, false, &[0xff], &n(2), to, 0),
                ("jmp", _) => encode(object, 0, false, &[0xff], &n(4), to, 0),
                ("bswap", Register { number, .. }) => {
                    let bits = (long as u8) << 3 | number >> 3;
                    if bits != 0 {
                        object.bytes(&[0x40 | bits]);
                    }
                    Ok(object.bytes(&[0x0f, 0xc8 + (number & 7)]))
                }
                _ => {
                    if let Some(c) = name.strip_prefix("set").and_then(condition) {
                        return encode(object, 0, false, &[0x0f, 0x90 + c], &n(0), to, 0);
                    }
                    let c = name.strip_prefix('j').and_then(condition).ok_or("unknown instruction")?;
                    jump(object, &[0x0f, 0x80 + c], to)
                }
            }
        }
        [to, from] => two(object, name, to, from, (size, long, prefix, byte)),
        [to, from, Value(third)] if third.name.is_none() => {
            if name == "imul" {
                encode(object, prefix, long, &[if small(third.number) { 0x6b } else { 0x69 }], to, from, if small(third.number) { 1 } else { 4 })?;
                object.bytes(&third.number.to_le_bytes()[..if small(third.number) { 1 } else if size == 2 { 2 } else { 4 }]);
                return Ok(());
            }
            let (_, prefix, operation, _) = WIDE.iter().find(|own| own.0 == name && own.2[0] == 0x3a).ok_or("unknown instruction")?;
            encode(object, *prefix, false, &[&[0x0f], *operation].concat(), to, from, 1)?;
            Ok(object.bytes(&[third.number as u8]))
        }
        [to, Register { number, .. }, from] => match name {
            "vfmadd213sd" => wide(object, (2, 1, 1, 0), 0xa9, to, *number, from),
            "vfmadd213ss" => wide(object, (2, 1, 0, 0), 0xa9, to, *number, from),
            _ => Err("unknown instruction".to_string()),
        },
        // the last register is the first half of a byte at the end
        [to, Register { number, .. }, from, Register { number: last, .. }] => {
            let operation = match name {
                "vfmaddsd" => 0x6b,
                "vfmaddss" => 0x6a,
                _ => return Err("unknown instruction".to_string()),
            };
            wide(object, (3, 1, 0, 0), operation, to, *number, from)?;
            Ok(object.bytes(&[last << 4]))
        }
        _ => Err("unknown instruction".to_string()),
    }
}

fn two(object: &mut Object, name: &str, to: &Operand, from: &Operand, (size, long, prefix, byte): (u32, bool, u8, u8)) -> Answer<()> {
    let n = |number: u8| Value(crate::Value { name: None, number: number as i64 });
    if !matches!(from, Value(_)) && (size_of(to) >= 16 || size_of(from) >= 16) {
        // moves between the kinds of registers
        if name == "movd" || name == "movq" {
            let into = size_of(to) == 16;
            let (own, other) = if into { (to, from) } else { (from, to) };
            return encode(object, 0x66, name == "movq", &[0x0f, if into { 0x6e } else { 0x7e }], own, other, 0);
        }
        for (prefix, names) in PACKED {
            if let Some((_, operation)) = names.iter().find(|own| own.0 == name) {
                return encode(object, *prefix, false, &[0x0f, *operation], to, from, 0);
            }
        }
        let (own, back) = if matches!(to, Memory { .. }) { (from, true) } else { (to, false) };
        if let Some((_, kind, forth, store)) = WIDER.iter().find(|own| own.0 == name) {
            return wide(object, (1, *kind, 0, (size_of(own) == 32) as u8), if back { *store } else { *forth }, own, 0, if back { to } else { from });
        }
        let (_, prefix, forth, store) = WIDE.iter().find(|own| own.0 == name && (own.2[0] != 0x3a)).ok_or("unknown instruction")?;
        let operation = if back { *store } else { *forth };
        if operation.is_empty() {
            return Err("this instruction does not write to the memory".to_string());
        }
        return encode(object, *prefix, false, &[&[0x0f], operation].concat(), own, if back { to } else { from }, 0);
    }
    let (operation, middle, other) = match (to, from) {
        // the first operation writes to the memory or a register, that plus 2 reads from the memory
        (_, Register { .. }) => (0, from, to),
        (Register { .. }, Memory { .. }) => (2, to, from),
        (_, Value(value)) => {
            if let Some(symbol) = value.name.as_ref() {
                if name != "mov" || !long {
                    return Err("an address as a number".to_string());
                }
                encode(object, 0, true, &[0xc7], &n(0), to, 4)?;
                object.refer(symbol, ABSOLUTE_4, value.number);
                return Ok(object.bytes(&[0; 4]));
            }
            return with_number(object, name, to, value.number, (size, long, prefix, byte));
        }
        _ => return Err("two addresses".to_string()),
    };
    if let Some(at) = CALCULATE.iter().position(|own| *own == name) {
        return encode(object, prefix, long, &[at as u8 * 8 + 1 + operation - byte], middle, other, 0);
    }
    if SHIFT.contains(&name) && matches!(from, Register { size: 1, number: 1, .. }) {
        let size = size_of(to);
        let at = SHIFT.iter().position(|own| *own == name).unwrap();
        return encode(object, if size == 2 { 0x66 } else { 0 }, size == 8, &[0xd3 - (size == 1) as u8], &n(at as u8), to, 0);
    }
    if let (Some(at), Register { .. }) = (BIT.iter().position(|own| *own == name), from) {
        return encode(object, prefix, long, &[0x0f, 0xa3 + 8 * at as u8], from, to, 0);
    }
    if let Some(c) = name.strip_prefix("cmov").and_then(condition) {
        return encode(object, prefix, long, &[0x0f, 0x40 + c], to, from, 0);
    }
    match name {
        "mov" => encode(object, prefix, long, &[0x89 + operation - byte], middle, other, 0),
        "test" => encode(object, prefix, long, &[0x85 - byte], middle, other, 0),
        "xchg" => encode(object, prefix, long, &[0x87 - byte], middle, other, 0),
        "xadd" => encode(object, prefix, long, &[0x0f, 0xc1 - byte], from, to, 0),
        "cmpxchg" => encode(object, prefix, long, &[0x0f, 0xb1 - byte], from, to, 0),
        "lea" => encode(object, prefix, long, &[0x8d], to, from, 0),
        "imul" => encode(object, prefix, long, &[0x0f, 0xaf], to, from, 0),
        "bsf" => encode(object, prefix, long, &[0x0f, 0xbc], to, from, 0),
        "bsr" => encode(object, prefix, long, &[0x0f, 0xbd], to, from, 0),
        "popcnt" | "tzcnt" | "lzcnt" => {
            object.bytes(if size == 2 { &[0x66, 0xf3] } else { &[0xf3] });
            encode(object, 0, long, &[0x0f, match name { "popcnt" => 0xb8, "tzcnt" => 0xbc, _ => 0xbd }], to, from, 0)
        }
        "movzx" | "movsx" => {
            let short = match size_of(from) {
                1 => 0,
                2 => 1,
                _ => return Err("the size is missing".to_string()),
            };
            encode(object, prefix, long, &[0x0f, if name == "movzx" { 0xb6 } else { 0xbe } + short], to, from, 0)
        }
        "movsxd" => encode(object, 0, long, &[0x63], to, from, 0),
        "crc32" => {
            let short = size_of(from);
            if short == 2 {
                object.bytes(&[0x66]);
            }
            encode(object, 0xf2, long, &[0x0f, 0x38, 0xf1 - (short == 1) as u8], to, from, 0)
        }
        _ => Err("unknown instruction".to_string()),
    }
}

fn with_number(object: &mut Object, name: &str, to: &Operand, number: i64, (size, long, prefix, byte): (u32, bool, u8, u8)) -> Answer<()> {
    let n = |number: u8| Value(crate::Value { name: None, number: number as i64 });
    if matches!(to, Memory { size: 0, .. }) {
        return Err("the size is missing".to_string());
    }
    // most instructions have no number longer than 4 bytes
    let length = size.min(4) as usize;
    let limit = 1i64 << (8 * length - 1);
    let fits = number >= -limit && number < if long { limit } else { 2 * limit };
    let bytes = number.to_le_bytes();
    if let (true, Register { number: own, high, .. }) = (name == "mov" && (!long || !fits), to) {
        if !fits && !long {
            return Err("too large a number".to_string());
        }
        if prefix != 0 {
            object.bytes(&[prefix]);
        }
        let bits = (long as u8) << 3 | own >> 3;
        if bits != 0 || size == 1 && *own >= 4 && !high {
            object.bytes(&[0x40 | bits]);
        }
        object.bytes(&[if size == 1 { 0xb0 } else { 0xb8 } + (own & 7)]);
        return Ok(object.bytes(&bytes[..size as usize]));
    }
    if !fits {
        return Err("too large a number".to_string());
    }
    if let Some(at) = SHIFT.iter().position(|own| *own == name) {
        if number == 1 {
            return encode(object, prefix, long, &[0xd1 - byte], &n(at as u8), to, 0);
        }
        encode(object, prefix, long, &[0xc1 - byte], &n(at as u8), to, 1)?;
        return Ok(object.bytes(&bytes[..1]));
    }
    if let Some(at) = CALCULATE.iter().position(|own| *own == name) {
        let short = size > 1 && small(number);
        let length = if short { 1 } else { length };
        encode(object, prefix, long, &[if short { 0x83 } else { 0x81 - byte }], &n(at as u8), to, length as i64)?;
        return Ok(object.bytes(&bytes[..length]));
    }
    if let Some(at) = BIT.iter().position(|own| *own == name) {
        encode(object, prefix, long, &[0x0f, 0xba], &n(4 + at as u8), to, 1)?;
        return Ok(object.bytes(&bytes[..1]));
    }
    let operation = match name {
        "mov" => 0xc7,
        "test" => 0xf7,
        _ => return Err("unknown instruction".to_string()),
    };
    encode(object, prefix, long, &[operation - byte], &n(0), to, length as i64)?;
    Ok(object.bytes(&bytes[..length]))
}
