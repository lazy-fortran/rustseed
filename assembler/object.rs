// The file with the result, in the format ELF: sections, names, and the places where the linker puts addresses
use crate::Answer;
use std::collections::HashMap;

pub const LOCAL: u8 = 0;
pub const GLOBAL: u8 = 1;
pub const WEAK: u8 = 2;
pub const ABSOLUTE_8: u32 = 1; // R_X86_64_64
pub const RELATIVE: u32 = 2; // R_X86_64_PC32
pub const CALL: u32 = 4; // R_X86_64_PLT32
pub const ABSOLUTE_4: u32 = 11; // R_X86_64_32S

struct Section {
    name: String,
    flags: u64,
    empty: bool, // without contents in the file
    align: usize,
    bytes: Vec<u8>,
    references: Vec<Reference>,
}
struct Reference {
    at: usize,
    name: usize,
    kind: u32,
    plus: i64,
}
#[derive(Default)]
pub struct Symbol {
    name: String,
    place: Option<(usize, usize)>,
    pub binding: u8,
    pub hidden: bool,
    pub function: bool,
}

pub struct Object {
    sections: Vec<Section>,
    now: usize,
    before: Vec<usize>,
    symbols: Vec<Symbol>,
    names: HashMap<String, usize>,
}

impl Object {
    pub fn new() -> Object {
        let mut object = Object { sections: Vec::new(), now: 0, before: Vec::new(), symbols: Vec::new(), names: HashMap::new() };
        object.section(".text", None);
        object
    }
    pub fn section(&mut self, name: &str, flags: Option<&str>) {
        if let Some(at) = self.sections.iter().position(|s| s.name == name) {
            self.now = at;
            return;
        }
        let usual = if name.starts_with(".text") {
            "ax"
        } else if name.starts_with(".data") || name.starts_with(".bss") {
            "aw"
        } else {
            "a"
        };
        let has = |flag: char| flags.unwrap_or(usual).contains(flag) as u64;
        self.now = self.sections.len();
        self.sections.push(Section {
            name: name.to_string(),
            flags: has('w') | has('a') << 1 | has('x') << 2,
            empty: name.starts_with(".bss"),
            align: 1,
            bytes: Vec::new(),
            references: Vec::new(),
        });
    }
    pub fn push_section(&mut self, name: &str, flags: Option<&str>) {
        self.before.push(self.now);
        self.section(name, flags);
    }
    pub fn pop_section(&mut self) -> Answer<()> {
        self.now = self.before.pop().ok_or("no section before")?;
        Ok(())
    }
    pub fn bytes(&mut self, bytes: &[u8]) {
        self.sections[self.now].bytes.extend_from_slice(bytes);
    }
    pub fn align(&mut self, to: usize) {
        let section = &mut self.sections[self.now];
        section.align = section.align.max(to);
        let fill = if section.flags & 4 != 0 { 0x90 } else { 0 };
        while section.bytes.len() % to != 0 {
            section.bytes.push(fill);
        }
    }
    fn index(&mut self, name: &str) -> usize {
        if let Some(at) = self.names.get(name) {
            return *at;
        }
        self.symbols.push(Symbol { name: name.to_string(), ..Symbol::default() });
        self.names.insert(name.to_string(), self.symbols.len() - 1);
        self.symbols.len() - 1
    }
    pub fn symbol(&mut self, name: &str) -> &mut Symbol {
        let at = self.index(name);
        &mut self.symbols[at]
    }
    pub fn define(&mut self, name: &str) -> Answer<()> {
        let place = (self.now, self.sections[self.now].bytes.len());
        match self.symbol(name).place.replace(place) {
            Some(_) => Err(format!("{} for the second time", name)),
            None => Ok(()),
        }
    }
    // The next bytes get the address of the name
    pub fn refer(&mut self, name: &str, kind: u32, plus: i64) {
        let name = self.index(name);
        let section = &mut self.sections[self.now];
        section.references.push(Reference { at: section.bytes.len(), name, kind, plus });
    }

    pub fn file(mut self) -> Answer<Vec<u8>> {
        // distances to local names in the same section are known already
        for (n, section) in self.sections.iter_mut().enumerate() {
            let mut open = Vec::new();
            for reference in section.references.drain(..) {
                let symbol = &self.symbols[reference.name];
                match symbol.place {
                    Some((place, at)) if place == n && symbol.binding == LOCAL && (reference.kind == RELATIVE || reference.kind == CALL) => {
                        let distance = at as i64 + reference.plus - reference.at as i64;
                        section.bytes[reference.at..reference.at + 4].copy_from_slice(&(distance as i32).to_le_bytes());
                    }
                    None if symbol.name.contains(' ') => return Err(format!("the label {} does not exist", symbol.name)),
                    _ => open.push(reference),
                }
            }
            section.references = open;
        }
        // names that are not defined here are global. Local ones stand first
        for symbol in self.symbols.iter_mut().filter(|s| s.place.is_none() && s.binding == LOCAL) {
            symbol.binding = GLOBAL;
        }
        let mut order: Vec<usize> = (0..self.symbols.len()).collect();
        order.sort_by_key(|i| self.symbols[*i].binding != LOCAL);
        let mut number = vec![0; order.len()];
        order.iter().enumerate().for_each(|(at, i)| number[*i] = at + 1);
        let locals = 1 + order.iter().filter(|i| self.symbols[**i].binding == LOCAL).count();

        let (mut names, mut symbols) = (vec![0u8], vec![0u8; 24]);
        for symbol in order.iter().map(|i| &self.symbols[*i]) {
            let (section, at) = symbol.place.map_or((0, 0), |(section, at)| (section + 1, at));
            put(&mut symbols, 4, names.len());
            symbols.push(symbol.binding << 4 | symbol.function as u8 * 2);
            symbols.push(symbol.hidden as u8 * 2);
            put(&mut symbols, 2, section);
            put(&mut symbols, 8, at);
            put(&mut symbols, 8, 0);
            names.extend(symbol.name.bytes());
            names.push(0);
        }

        // the header, the contents of the sections, and their table: the sections, their references, the symbols, the names
        let count = self.sections.len();
        let mut file = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x01\0\x3e\0\x01\0\0\0".to_vec();
        file.resize(64, 0);
        let (mut table, mut titles) = (vec![0u8; 64], vec![0u8]);
        let mut entry = |file: &mut Vec<u8>, name: &str, kind: usize, flags: u64, align: usize, contents: &[u8], links: (usize, usize), each: usize| {
            while file.len() % align != 0 {
                file.push(0);
            }
            put(&mut table, 4, titles.len());
            put(&mut table, 4, kind);
            for number in [flags as usize, 0, file.len(), contents.len()].iter() {
                put(&mut table, 8, *number);
            }
            put(&mut table, 4, links.0);
            put(&mut table, 4, links.1);
            put(&mut table, 8, align);
            put(&mut table, 8, each);
            titles.extend(name.bytes());
            titles.push(0);
            if kind == 3 && name == ".shstrtab" {
                let size = titles.len();
                let at = table.len() - 32;
                table[at..at + 8].copy_from_slice(&size.to_le_bytes());
                file.extend(&titles);
            } else if kind != 8 {
                file.extend(contents);
            }
        };
        for s in &self.sections {
            entry(&mut file, &s.name, if s.empty { 8 } else { 1 }, s.flags, s.align, &s.bytes, (0, 0), 0);
        }
        for (n, s) in self.sections.iter().enumerate() {
            let mut list = Vec::new();
            for reference in &s.references {
                put(&mut list, 8, reference.at);
                put(&mut list, 4, reference.kind as usize);
                put(&mut list, 4, number[reference.name]);
                put(&mut list, 8, reference.plus as usize);
            }
            entry(&mut file, &format!(".rela{}", s.name), 4, 64, 8, &list, (2 * count + 1, n + 1), 24);
        }
        entry(&mut file, ".symtab", 2, 0, 8, &symbols, (2 * count + 2, locals), 24);
        entry(&mut file, ".strtab", 3, 0, 1, &names, (0, 0), 0);
        entry(&mut file, ".note.GNU-stack", 1, 0, 1, &[], (0, 0), 0);
        entry(&mut file, ".shstrtab", 3, 0, 1, &[], (0, 0), 0);
        while file.len() % 8 != 0 {
            file.push(0);
        }
        let at = file.len() as u64;
        file[40..48].copy_from_slice(&at.to_le_bytes());
        for (i, number) in [64u16, 0, 0, 64, 2 * count as u16 + 5, 2 * count as u16 + 4].iter().enumerate() {
            file[52 + 2 * i..54 + 2 * i].copy_from_slice(&number.to_le_bytes());
        }
        file.extend(table);
        Ok(file)
    }
}

fn put(to: &mut Vec<u8>, size: usize, number: usize) {
    to.extend_from_slice(&number.to_le_bytes()[..size]);
}
