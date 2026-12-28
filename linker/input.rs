// Files that go into a program: objects, archives of objects, and libraries in which it only looks up names
use crate::fail;
use std::collections::HashMap;
use std::path::Path;

pub type Bytes = &'static [u8]; // the files stay in memory until the end

pub fn number(bytes: &[u8], at: usize, size: usize) -> usize {
    bytes[at..at + size].iter().rev().fold(0, |n, &byte| n << 8 | byte as usize)
}

fn text_at(texts: Bytes, at: usize) -> Bytes {
    let rest = &texts[at..];
    &rest[..rest.iter().position(|&c| c == 0).unwrap_or(rest.len())]
}

// Kinds and marks of sections in ELF
pub const DATA: usize = 1;
const SYMBOLS: usize = 2;
const CHANGES: usize = 4;
pub const ZEROS: usize = 8;
const DYNAMIC_SYMBOLS: usize = 11;
pub const INITIALIZERS: usize = 14;
pub const WRITABLE: usize = 1;
pub const LOADED: usize = 2;
pub const CODE: usize = 4;
pub const OF_THREAD: usize = 0x400;

pub struct Section {
    pub name: Bytes,
    pub kind: usize,
    pub flags: usize,
    pub align: usize,
    pub size: usize,
    pub bytes: Bytes, // empty for zeros
    pub changes: Bytes,
    pub reached: bool,
    pub address: usize,
}

#[derive(Clone, Copy)]
pub struct Symbol {
    pub name: Bytes,
    pub is_global: bool,
    pub is_weak: bool,
    pub kind: u8,
    pub section: usize, // 0: elsewhere, ABSOLUTE: value is no address
    pub value: usize,
    pub size: usize,
}
pub const ABSOLUTE: usize = 0xfff1;

pub struct Object {
    pub path: String,
    pub sections: Vec<Section>,
    pub symbols: Vec<Symbol>,
}

// A library that is loaded together with the program
pub struct Shared {
    pub name: String,
    pub symbols: Vec<Bytes>,
}

pub struct Inputs {
    pub objects: Vec<Object>,
    pub offered: Vec<(String, Bytes)>, // members of archives
    pub offers: HashMap<Bytes, usize>, // the member that defines a name
    pub shared: Vec<Shared>,
}

impl Inputs {
    pub fn new() -> Inputs {
        Inputs { objects: Vec::new(), offered: Vec::new(), offers: HashMap::new(), shared: Vec::new() }
    }

    pub fn read(&mut self, path: &Path, whole: bool) {
        let bytes = std::fs::read(path).unwrap_or_else(|e| fail(&format!("{}: {}", path.display(), e)));
        let bytes: Bytes = Box::leak(bytes.into_boxed_slice());
        let name = path.display().to_string();
        if bytes.starts_with(b"!<arch>\n") {
            for (member, content) in members(&name, bytes) {
                if !content.starts_with(b"\x7fELF") {
                    continue;
                }
                let member = format!("{}({})", name, member);
                if whole {
                    self.objects.push(read_object(member, content));
                    continue;
                }
                let own = self.offered.len();
                let (symbols, _) = symbols_of(&member, content, SYMBOLS);
                for symbol in symbols {
                    if symbol.is_global && symbol.section != 0 {
                        self.offers.entry(symbol.name).or_insert(own);
                    }
                }
                self.offered.push((member, content));
            }
        } else if bytes.starts_with(b"\x7fELF") && number(bytes, 16, 2) == 3 {
            self.shared.push(read_shared(path, bytes));
        } else if bytes.starts_with(b"\x7fELF") {
            self.objects.push(read_object(name, bytes));
        } else {
            fail(&format!("{}: neither an object file nor an archive", name));
        }
    }
}

// An archive: for each member a line of 60 characters with name, 4 numbers and the size, then its content
fn members(path: &str, bytes: Bytes) -> Vec<(String, Bytes)> {
    let mut found = Vec::new();
    let mut long_names: Bytes = b"";
    let mut at = 8;
    while at + 60 <= bytes.len() {
        let word = |from: usize, to: usize| String::from_utf8_lossy(&bytes[at + from..at + to]).trim_end().to_string();
        let mut name = word(0, 16);
        let size: usize = word(48, 58).parse().unwrap_or_else(|_| fail(&format!("{}: damaged archive", path)));
        let mut content = &bytes[at + 60..at + 60 + size];
        at += 60 + size + size % 2;
        if name == "//" {
            long_names = content;
            continue;
        }
        if let Some(length) = name.strip_prefix("#1/").and_then(|n| n.parse::<usize>().ok()) {
            name = String::from_utf8_lossy(text_at(content, 0)).chars().take(length).collect();
            content = &content[length..];
        } else if let Some(place) = name.strip_prefix('/').and_then(|n| n.parse::<usize>().ok()) {
            let rest = &long_names[place..];
            name = String::from_utf8_lossy(&rest[..rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len())]).to_string();
        }
        found.push((name.trim_end_matches('/').to_string(), content));
    }
    found
}

struct Table {
    name: usize,
    kind: usize,
    flags: usize,
    from: usize,
    size: usize,
    link: usize,
    of: usize,
    align: usize,
}

fn tables(path: &str, bytes: Bytes) -> Vec<Table> {
    if bytes[4] != 2 || bytes[5] != 1 || number(bytes, 18, 2) != 62 {
        fail(&format!("{}: not for x86-64", path));
    }
    let start = number(bytes, 40, 8);
    let mut count = number(bytes, 60, 2);
    if count == 0 && start != 0 {
        count = number(bytes, start + 32, 8); // too many for the header
    }
    (0..count)
        .map(|i| {
            let at = |place: usize, size: usize| number(bytes, start + 64 * i + place, size);
            Table { name: at(0, 4), kind: at(4, 4), flags: at(8, 8), from: at(24, 8), size: at(32, 8), link: at(40, 4), of: at(44, 4), align: at(48, 8) }
        })
        .collect()
}

fn symbols_of(path: &str, bytes: Bytes, kind: usize) -> (Vec<Symbol>, Vec<Table>) {
    let tables = tables(path, bytes);
    let mut symbols = Vec::new();
    let long = tables.iter().find(|t| t.kind == 18).map(|t| t.from); // numbers of sections above 65535
    if let Some(table) = tables.iter().find(|t| t.kind == kind) {
        let texts = &bytes[tables[table.link].from..][..tables[table.link].size];
        for i in 0..table.size / 24 {
            let at = |place: usize, size: usize| number(bytes, table.from + 24 * i + place, size);
            let binding = at(4, 1) >> 4;
            let mut section = at(6, 2);
            if section == 0xffff {
                section = number(bytes, long.unwrap_or(0) + 4 * i, 4);
            }
            symbols.push(Symbol {
                name: text_at(texts, at(0, 4)),
                is_global: binding != 0,
                is_weak: binding == 2,
                kind: at(4, 1) as u8 & 15,
                section,
                value: at(8, 8),
                size: at(16, 8),
            });
        }
    }
    (symbols, tables)
}

pub fn read_object(path: String, bytes: Bytes) -> Object {
    let (symbols, tables) = symbols_of(&path, bytes, SYMBOLS);
    let names = &tables[number(bytes, 62, 2).min(tables.len() - 1)];
    let names = &bytes[names.from..][..names.size];
    let mut sections: Vec<Section> = tables
        .iter()
        .map(|t| Section {
            name: text_at(names, t.name),
            kind: t.kind,
            flags: t.flags,
            align: t.align.max(1),
            size: t.size,
            bytes: if t.kind == ZEROS { b"" } else { &bytes[t.from..][..t.size] },
            changes: b"",
            reached: false,
            address: 0,
        })
        .collect();
    for t in tables.iter().filter(|t| t.kind == CHANGES) {
        sections[t.of].changes = &bytes[t.from..][..t.size];
    }
    Object { path, sections, symbols }
}

fn read_shared(path: &Path, bytes: Bytes) -> Shared {
    let shown = path.display().to_string();
    let (symbols, tables) = symbols_of(&shown, bytes, DYNAMIC_SYMBOLS);
    let mut name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(shown);
    if let Some(dynamic) = tables.iter().find(|t| t.kind == 6) {
        let texts = &bytes[tables[dynamic.link].from..][..tables[dynamic.link].size];
        for i in 0..dynamic.size / 16 {
            if number(bytes, dynamic.from + 16 * i, 8) == 14 {
                name = String::from_utf8_lossy(text_at(texts, number(bytes, dynamic.from + 16 * i + 8, 8))).to_string();
            }
        }
    }
    Shared { name, symbols: symbols.iter().filter(|s| s.section != 0).map(|s| s.name).collect() }
}
