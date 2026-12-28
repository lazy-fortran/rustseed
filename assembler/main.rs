// as -o OUTPUT < TEXT: the assembler that rustc with Cranelift starts for asm! and global_asm!, for x86-64 in the notations of
// Intel and AT&T. It knows the instructions that the packages of rustc use, and stops at any other
mod instructions;
mod object;
use object::*;
use std::collections::HashMap;
use std::io::Read;

pub type Answer<T> = Result<T, String>;

#[derive(Clone, Debug, PartialEq)]
pub enum Operand {
    // size in bytes: 1, 2, 4, 8, 16 for xmm, 32 for ymm
    Register { size: u32, number: u8, high: bool },
    Memory { size: u32, base: Option<u8>, index: Option<(u8, u8)>, place: Value },
    Value(Value),
}
// A name plus a number, or only the number
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Value {
    pub name: Option<String>,
    pub number: i64,
}

const NAMES: [[&str; 16]; 4] = [
    ["al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b", "r13b", "r14b", "r15b"],
    ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w", "r13w", "r14w", "r15w"],
    ["eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d", "r15d"],
    ["rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15"],
];

fn register(name: &str) -> Option<Operand> {
    let name = name.to_ascii_lowercase();
    for (i, names) in NAMES.iter().enumerate() {
        if let Some(n) = names.iter().position(|own| *own == name) {
            return Some(Operand::Register { size: 1 << i, number: n as u8, high: false });
        }
    }
    if let Some(n) = ["ah", "ch", "dh", "bh"].iter().position(|own| *own == name) {
        return Some(Operand::Register { size: 1, number: n as u8 + 4, high: true });
    }
    let wide = |letters: &str| name.strip_prefix(letters).and_then(|n| n.parse().ok()).filter(|n| *n < 16u8);
    let (size, number) = wide("xmm").map(|n| (16, n)).or_else(|| wide("ymm").map(|n| (32, n)))?;
    Some(Operand::Register { size, number, high: false })
}

fn number(text: &str) -> Option<i64> {
    let (minus, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest.trim()),
        None => (false, text),
    };
    let lower = rest.to_ascii_lowercase();
    let n = if let Some(digits) = lower.strip_prefix("0x") {
        u64::from_str_radix(&digits.replace('_', ""), 16).ok()?
    } else if let Some(digits) = lower.strip_prefix("0b") {
        u64::from_str_radix(digits, 2).ok()?
    } else {
        lower.parse().ok()?
    };
    Some(if minus { (n as i64).wrapping_neg() } else { n as i64 })
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || "_.$@".contains(c))
}

// The parts of a sum with their signs
fn terms(text: &str) -> Vec<(bool, &str)> {
    let mut result = Vec::new();
    let (mut from, mut minus) = (0, false);
    for (i, c) in text.char_indices() {
        if c == '+' || c == '-' {
            if !text[from..i].trim().is_empty() {
                result.push((minus, text[from..i].trim()));
                minus = false;
            }
            minus ^= c == '-';
            from = i + 1;
        }
    }
    result.push((minus, text[from..].trim()));
    result
}

fn add(value: &mut Value, minus: bool, term: &str) -> Answer<()> {
    match number(term) {
        Some(n) => value.number += if minus { -n } else { n },
        None if is_name(term) && !minus && value.name.is_none() => value.name = Some(term.trim_end_matches("@PLT").to_string()),
        None => return Err(format!("unknown value {}", term)),
    }
    Ok(())
}

pub fn value(text: &str) -> Answer<Value> {
    let mut value = Value::default();
    for (minus, term) in terms(text) {
        add(&mut value, minus, term)?;
    }
    Ok(value)
}

fn operand(text: &str) -> Answer<Operand> {
    if let Some(register) = register(text) {
        return Ok(register);
    }
    let bracket = match text.find('[') {
        Some(at) => at,
        None => return Ok(Operand::Value(value(text.trim_start_matches("offset ").trim())?)),
    };
    let before = text[..bracket].trim().to_ascii_lowercase();
    let size = match before.trim_end_matches("ptr").trim() {
        "" => 0,
        "byte" => 1,
        "word" => 2,
        "dword" => 4,
        "qword" => 8,
        "xmmword" => 16,
        "ymmword" => 32,
        _ => return Err(format!("unknown size {}", before)),
    };
    let inside = text[bracket + 1..].trim_end().strip_suffix(']').ok_or("] is missing")?;
    let (mut base, mut index, mut place) = (None, None, Value::default());
    for (minus, term) in terms(inside) {
        let mut factors = term.split('*').map(str::trim);
        let (first, second) = (factors.next().unwrap(), factors.next());
        let found = register(first).map(|r| (r, second)).or_else(|| second.and_then(register).map(|r| (r, Some(first))));
        match (found, first) {
            (None, "rip") => base = Some(255),
            (None, _) => add(&mut place, minus, term)?,
            (Some((Operand::Register { size: 8, number: n, .. }, None)), _) if base.is_none() => base = Some(n),
            (Some((Operand::Register { size: 8, number: n, .. }, scale)), _) if index.is_none() && n != 4 => {
                let scale = scale.map_or(Some(1), number).filter(|s| [1, 2, 4, 8].contains(s)).ok_or("unknown scale")?;
                index = Some((n, scale.trailing_zeros() as u8));
            }
            _ => return Err(format!("unknown address {}", text)),
        }
    }
    Ok(Operand::Memory { size, base, index, place })
}

// The notation of AT&T: %register, $number, number(base, index, scale)
fn foreign_operand(text: &str, jumps: bool) -> Answer<Operand> {
    let text = if jumps { text.trim_start_matches('*') } else { text };
    if let Some(name) = text.strip_prefix('%') {
        return register(name).ok_or(format!("unknown register {}", text));
    }
    if let Some(number) = text.strip_prefix('$') {
        return Ok(Operand::Value(value(number)?));
    }
    let (before, inside) = match text.find('(') {
        Some(at) => (text[..at].trim(), text[at + 1..].strip_suffix(')').ok_or(") is missing")?),
        None if jumps => return Ok(Operand::Value(value(text)?)),
        None => (text, ""),
    };
    let place = if before.is_empty() { Value::default() } else { value(before)? };
    let mut parts = inside.split(',').map(str::trim);
    let mut long = || match parts.next().unwrap_or("") {
        "" => Ok(None),
        "%rip" => Ok(Some(255)),
        name => match name.strip_prefix('%').and_then(register) {
            Some(Operand::Register { size: 8, number, .. }) => Ok(Some(number)),
            _ => Err(format!("unknown address {}", text)),
        },
    };
    let (base, index) = (long()?, long()?);
    let scale = parts.next().map_or(Some(1), number).filter(|s| [1, 2, 4, 8].contains(s)).ok_or("unknown scale")?;
    if index == Some(4) || index == Some(255) {
        return Err(format!("unknown address {}", text));
    }
    Ok(Operand::Memory { size: 0, base, index: index.map(|n| (n, scale.trailing_zeros() as u8)), place })
}

// There the last letter of an instruction may give the size of its operands, which stand in the opposite order
fn foreign(name: &str, operands: &mut [Operand]) -> String {
    operands.reverse();
    let wide = operands.iter().any(|o| matches!(o, Operand::Register { size: 16..=32, .. }));
    let size = match name.as_bytes().last() {
        Some(b'b') => 1,
        Some(b'w') => 2,
        Some(b'l') => 4,
        Some(b'q') => 8,
        _ => 0,
    };
    let short = &name[..name.len() - (size != 0) as usize];
    if wide || !instructions::has_sizes(short) {
        return name.to_string();
    }
    for operand in operands {
        if let Operand::Memory { size: own, .. } = operand {
            *own = size;
        }
    }
    if short == "movabs" { "mov" } else { short }.to_string()
}

// Local labels are numbers that may occur again: 2b is the last one before, 2f the next one
#[derive(Default)]
struct Labels(HashMap<String, usize>);
impl Labels {
    fn resolve(&self, name: &str) -> String {
        let digits = &name[..name.len() - 1];
        if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) || !name.ends_with(|c| c == 'b' || c == 'f') {
            return name.to_string();
        }
        let seen = self.0.get(digits).copied().unwrap_or(0);
        format!("{} {}", digits, if name.ends_with('b') { seen } else { seen + 1 })
    }
    fn define(&mut self, name: &str) -> String {
        if !name.bytes().all(|c| c.is_ascii_digit()) {
            return name.to_string();
        }
        let seen = self.0.entry(name.to_string()).or_insert(0);
        *seen += 1;
        format!("{} {}", name, seen)
    }
}

// Splits at a sign outside of quotes and brackets
fn split(text: &str, at: char) -> Vec<&str> {
    let (mut parts, mut from, mut quoted, mut depth) = (Vec::new(), 0, false, 0);
    for (i, c) in text.char_indices() {
        if c == '"' {
            quoted = !quoted;
        } else if !quoted && (c == '(' || c == ')') {
            depth += if c == '(' { 1 } else { -1 };
        } else if c == at && !quoted && depth == 0 {
            parts.push(text[from..i].trim());
            from = i + 1;
        }
    }
    parts.push(text[from..].trim());
    parts
}

fn without_comments(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("/*") {
        result.push_str(&rest[..at]);
        rest = rest[at..].find("*/").map_or("", |end| &rest[at + end + 2..]);
    }
    result + rest
}

fn directive(object: &mut Object, name: &str, rest: &str) -> Answer<()> {
    let parts = split(rest, ',');
    let list = |size: usize, object: &mut Object| -> Answer<()> {
        for part in &parts {
            let v = value(part)?;
            if let Some(name) = v.name {
                let kind = if size == 8 { ABSOLUTE_8 } else { ABSOLUTE_4 };
                object.refer(&name, kind, v.number);
                object.bytes(&[0u8; 8][..size]);
            } else {
                object.bytes(&v.number.to_le_bytes()[..size]);
            }
        }
        Ok(())
    };
    match name {
        ".intel_syntax" | ".att_syntax" | ".ident" | ".file" | ".loc" | ".size" => {}
        _ if name.starts_with(".cfi_") => {}
        ".globl" | ".global" => object.symbol(rest).binding = GLOBAL,
        ".weak" => object.symbol(rest).binding = WEAK,
        ".hidden" => object.symbol(rest).hidden = true,
        ".type" => object.symbol(parts[0]).function = parts.get(1).map_or(false, |kind| kind.ends_with("function")),
        ".text" | ".data" | ".bss" => object.section(name, None),
        ".section" => object.section(parts[0].trim_matches('"'), parts.get(1).copied()),
        ".pushsection" => object.push_section(parts[0].trim_matches('"'), parts.get(1).copied()),
        ".popsection" => object.pop_section()?,
        ".byte" => list(1, object)?,
        ".short" | ".word" | ".2byte" => list(2, object)?,
        ".long" | ".int" | ".4byte" => list(4, object)?,
        ".quad" | ".8byte" => list(8, object)?,
        ".zero" | ".skip" => object.bytes(&vec![0; value(rest)?.number as usize]),
        ".p2align" => object.align(1 << value(parts[0])?.number),
        ".align" | ".balign" => object.align(value(parts[0])?.number as usize),
        ".ascii" | ".asciz" | ".string" => {
            for part in &parts {
                let text = part.trim_matches('"');
                if text.contains('\\') {
                    return Err("a text with \\".to_string());
                }
                object.bytes(text.as_bytes());
                if name != ".ascii" {
                    object.bytes(&[0]);
                }
            }
        }
        _ => return Err(format!("unknown directive {}", name)),
    }
    Ok(())
}

fn assemble(text: &str) -> Answer<Object> {
    let mut object = Object::new();
    let mut labels = Labels::default();
    let mut intel = false;
    for (n, line) in without_comments(text).lines().enumerate() {
        let line = split(split(line, '#')[0], '\n')[0];
        for statement in split(line, ';') {
            let mut statement = statement;
            let at = |e| format!("line {}: {}: {}", n + 1, line, e);
            // labels
            while let Some(colon) = statement.find(':').filter(|colon| is_name(&statement[..*colon])) {
                let name = labels.define(&statement[..colon]);
                object.define(&name).map_err(at)?;
                statement = statement[colon + 1..].trim();
            }
            if statement.is_empty() {
                continue;
            }
            let end = statement.find(char::is_whitespace).unwrap_or(statement.len());
            let (name, rest) = (&statement[..end], statement[end..].trim());
            if name.starts_with('.') {
                intel = name == ".intel_syntax" || name != ".att_syntax" && intel;
                directive(&mut object, name, rest).map_err(at)?;
                continue;
            }
            let (name, rest) = match name {
                "rep" | "repe" | "repne" | "lock" => {
                    object.bytes(&[match name { "lock" => 0xf0, "repne" => 0xf2, _ => 0xf3 }]);
                    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                    (&rest[..end], rest[end..].trim())
                }
                _ => (name, rest),
            };
            let mut name = name.to_ascii_lowercase();
            let mut operands = Vec::new();
            for part in split(rest, ',') {
                if part.is_empty() {
                    continue;
                }
                let jumps = name.starts_with('j') || name.starts_with("call");
                let mut operand = if intel { operand(part) } else { foreign_operand(part, jumps) }.map_err(at)?;
                if let Operand::Value(Value { name: Some(name), .. }) | Operand::Memory { place: Value { name: Some(name), .. }, .. } = &mut operand {
                    *name = labels.resolve(name);
                }
                operands.push(operand);
            }
            if !intel {
                name = foreign(&name, &mut operands);
            }
            instructions::write(&mut object, &name, &operands).map_err(at)?;
        }
    }
    Ok(object)
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let (mut output, mut input) = ("a.out".to_string(), None);
    while let Some(argument) = arguments.next() {
        if argument == "-o" {
            output = arguments.next().unwrap_or_default();
        } else if argument != "-" && !argument.starts_with("--") {
            input = Some(argument);
        }
    }
    let mut text = String::new();
    let read = match input {
        Some(input) => std::fs::read_to_string(input).map(|own| text = own),
        None => std::io::stdin().read_to_string(&mut text).map(|_| ()),
    };
    let done = read.map_err(|e| e.to_string()).and_then(|_| assemble(&text)).and_then(|object| object.file()).and_then(|file| std::fs::write(output, file).map_err(|e| e.to_string()));
    if let Err(message) = done {
        eprintln!("as: {}", message);
        std::process::exit(1);
    }
}
