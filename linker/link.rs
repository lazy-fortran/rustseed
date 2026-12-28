// Finds what a program needs, gives everything its address and writes the addresses into the code
use crate::input::*;
use crate::{fail, Settings};
use std::collections::{HashMap, HashSet};

const START: usize = 0x400000; // of a program. A library starts at 0 and is moved when it is loaded
const PAGE: usize = 4096;

// What a symbol means, in all files together
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Meaning {
    Place(usize, usize, usize), // object, section, distance
    Number(usize),
    Elsewhere(usize), // number of an outside name
}

// Kinds of changes: how an address is written at a place, by their numbers in ELF
const WORD: usize = 1; // the address, 8 bytes
const NEAR: usize = 2; // its distance from here
const NEAR_FUNCTION: usize = 4;
const NEAR_CELL: [usize; 3] = [9, 41, 42]; // the distance to a cell with the address
const SHORT: [usize; 2] = [10, 11]; // the address, 4 bytes
const OF_THREAD_PAIR: usize = 19; // the distance to a pair of cells for __tls_get_addr
const FAR: usize = 24; // the distance in 8 bytes
// For the loader
pub const CELL_BY_NAME: usize = 6;
pub const MOVED: usize = 8; // a number that grows with the start of the library
pub const LIBRARY_NUMBER: usize = 16;
pub const DISTANCE_OF_THREAD: usize = 17;

struct Change {
    at: usize,
    kind: usize,
    symbol: usize,
    add: usize,
}

fn changes(section: &Section) -> impl Iterator<Item = Change> {
    section.changes.chunks_exact(24).map(|c| Change { at: number(c, 0, 8), kind: number(c, 8, 4), symbol: number(c, 12, 4), add: number(c, 16, 8) })
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Cell {
    Address(Meaning),
    Pair(Meaning),
    Jump(usize), // code that jumps to a function elsewhere
}

pub struct Part {
    pub name: &'static str,
    pub kind: usize,
    pub flags: usize,
    pub address: usize,
    pub size: usize,
    pub bytes: Vec<u8>, // shorter than size: then zeros
}

pub struct Image {
    pub parts: Vec<Part>,
    pub entry: usize,
    pub own_values: Option<(usize, usize, usize, usize)>, // of threads: address, bytes in the file, all bytes, align
    pub dynamic: (usize, usize),
    pub symbols: Vec<(Bytes, usize, usize, bool)>, // name, address, bytes, whether it is code
}

struct Linker<'a> {
    settings: &'a Settings,
    inputs: Inputs,
    globals: HashMap<Bytes, (usize, usize)>, // object and symbol that define a name
    outside: Vec<(Bytes, bool)>, // names that stay open for the loader, and whether they may be missing
    outside_numbers: HashMap<Bytes, usize>,
    used_libraries: HashSet<usize>,
    in_libraries: HashMap<Bytes, usize>,
    waiting: Vec<(usize, usize)>, // sections that were reached
    cells: Vec<Cell>,
    cell_numbers: HashMap<Cell, usize>,
    missing: Vec<String>,
}

pub fn round_up(n: usize, align: usize) -> usize {
    (n + align - 1) / align * align
}

impl<'a> Linker<'a> {
    fn enter(&mut self, object: usize) {
        for (i, symbol) in self.inputs.objects[object].symbols.iter().enumerate() {
            if !symbol.is_global || symbol.section == 0 {
                continue;
            }
            let own = (object, i);
            let before = *self.globals.entry(symbol.name).or_insert(own);
            if before != own && !symbol.is_weak {
                let (a, b) = before;
                if self.inputs.objects[a].symbols[b].is_weak {
                    self.globals.insert(symbol.name, own);
                } else {
                    fail(&format!("{} is defined in {} and in {}", String::from_utf8_lossy(symbol.name), self.inputs.objects[a].path, self.inputs.objects[object].path));
                }
            }
        }
    }

    // Everything in an object that is needed as soon as the object is
    fn reach_object(&mut self, object: usize) {
        for i in 0..self.inputs.objects[object].sections.len() {
            let section = &self.inputs.objects[object].sections[i];
            if section.kind == INITIALIZERS || section.name.starts_with(b".init_array") {
                self.reach(object, i);
            }
        }
    }

    fn reach(&mut self, object: usize, section: usize) {
        let own = &mut self.inputs.objects[object].sections[section];
        if !own.reached && own.flags & LOADED != 0 {
            own.reached = true;
            self.waiting.push((object, section));
        }
    }

    fn outside(&mut self, name: Bytes, is_weak: bool) -> Meaning {
        let next = self.outside.len();
        let own = *self.outside_numbers.entry(name).or_insert(next);
        if own == next {
            self.outside.push((name, is_weak));
        }
        if !is_weak {
            self.outside[own].1 = false;
        }
        Meaning::Elsewhere(own)
    }

    fn name(&mut self, name: Bytes, is_weak: bool) -> Meaning {
        if let Some(&(object, symbol)) = self.globals.get(name) {
            let symbol = &self.inputs.objects[object].symbols[symbol];
            if symbol.section == ABSOLUTE {
                return Meaning::Number(symbol.value);
            }
            return Meaning::Place(object, symbol.section, symbol.value);
        }
        if let Some(&library) = self.in_libraries.get(name) {
            self.used_libraries.insert(library);
            return self.outside(name, is_weak);
        }
        if let Some(&member) = self.inputs.offers.get(name) {
            let (path, bytes) = self.inputs.offered[member].clone();
            let object = self.inputs.objects.len();
            self.inputs.objects.push(read_object(path, bytes));
            self.enter(object);
            self.reach_object(object);
            return self.name(name, is_weak);
        }
        if name == b"__dso_handle" {
            return Meaning::Number(0);
        }
        if self.settings.shared {
            return self.outside(name, is_weak);
        }
        Meaning::Number(0)
    }

    fn meaning(&mut self, object: usize, symbol: usize) -> Meaning {
        let own = self.inputs.objects[object].symbols[symbol];
        if own.is_global {
            let m = self.name(own.name, own.is_weak);
            if m == Meaning::Number(0) && own.section == 0 && !own.is_weak && own.name != b"__dso_handle" {
                let line = format!("{}, for {}", String::from_utf8_lossy(own.name), self.inputs.objects[object].path);
                self.missing.push(line);
            }
            return m;
        }
        if own.section == ABSOLUTE || symbol == 0 {
            return Meaning::Number(own.value);
        }
        Meaning::Place(object, own.section, own.value)
    }

    fn cell(&mut self, cell: Cell) {
        let next = self.cells.len();
        if *self.cell_numbers.entry(cell).or_insert(next) == next {
            self.cells.push(cell);
        }
    }

    fn follow(&mut self, object: usize, section: usize) {
        let list: Vec<Change> = changes(&self.inputs.objects[object].sections[section]).collect();
        for change in list {
            let m = self.meaning(object, change.symbol);
            if let Meaning::Place(object, section, _) = m {
                self.reach(object, section);
            }
            if NEAR_CELL.contains(&change.kind) {
                self.cell(Cell::Address(m));
            } else if change.kind == OF_THREAD_PAIR {
                self.cell(Cell::Pair(m));
            } else if let (NEAR_FUNCTION, Meaning::Elsewhere(name)) = (change.kind, m) {
                self.cell(Cell::Address(m));
                self.cell(Cell::Jump(name));
            }
        }
    }
}

// The order of the parts. Those that are read, run and written are apart
const PARTS: [(&str, usize, usize); 14] = [
    (".hash", 5, LOADED),
    (".dynsym", 11, LOADED),
    (".dynstr", 3, LOADED),
    (".rela.dyn", 4, LOADED),
    (".rodata", DATA, LOADED),
    (".text", DATA, LOADED | CODE),
    (".plt", DATA, LOADED | CODE),
    (".tdata", DATA, LOADED | WRITABLE | OF_THREAD),
    (".tbss", ZEROS, LOADED | WRITABLE | OF_THREAD),
    (".init_array", INITIALIZERS, LOADED | WRITABLE),
    (".dynamic", 6, LOADED | WRITABLE),
    (".got", DATA, LOADED | WRITABLE),
    (".data", DATA, LOADED | WRITABLE),
    (".bss", ZEROS, LOADED | WRITABLE),
];
const HASH: usize = 0;
const NAMES: usize = 1;
const TEXTS: usize = 2;
const LOADER: usize = 3;
const READ: usize = 4;
const RUN: usize = 5;
const JUMPS: usize = 6;
const THREAD: usize = 7;
const THREAD_ZEROS: usize = 8;
const FIRST: usize = 9;
const DYNAMIC: usize = 10;
const CELLS: usize = 11;
const WRITE: usize = 12;
const EMPTY: usize = 13;

fn part_of(section: &Section) -> usize {
    if section.name.starts_with(b".text") || section.flags & CODE != 0 {
        RUN
    } else if section.flags & OF_THREAD != 0 {
        THREAD + (section.kind == ZEROS) as usize
    } else if section.kind == INITIALIZERS || section.name.starts_with(b".init_array") {
        FIRST
    } else if section.flags & WRITABLE == 0 {
        READ
    } else if section.kind == ZEROS {
        EMPTY
    } else {
        WRITE
    }
}

pub fn link(settings: &Settings, inputs: Inputs) -> Image {
    let mut linker = Linker {
        settings,
        inputs,
        globals: HashMap::new(),
        outside: Vec::new(),
        outside_numbers: HashMap::new(),
        used_libraries: HashSet::new(),
        in_libraries: HashMap::new(),
        waiting: Vec::new(),
        cells: Vec::new(),
        cell_numbers: HashMap::new(),
        missing: Vec::new(),
    };
    for (i, library) in linker.inputs.shared.iter().enumerate() {
        for &name in &library.symbols {
            linker.in_libraries.entry(name).or_insert(i);
        }
    }
    let given = linker.inputs.objects.len();
    for object in 0..given {
        linker.enter(object);
    }
    for object in 0..given {
        linker.reach_object(object);
    }
    // Where the search begins
    let mut exports: Vec<Bytes> = Vec::new();
    if settings.shared {
        let wanted: Option<HashSet<&[u8]>> = settings.exports.as_ref().map(|names| names.iter().map(|n| n.as_bytes()).collect());
        for object in 0..given {
            for symbol in &linker.inputs.objects[object].symbols {
                if symbol.is_global && symbol.section != 0 && wanted.as_ref().map_or(true, |w| w.contains(symbol.name) || w.contains(&b"*"[..])) {
                    exports.push(symbol.name);
                }
            }
        }
        // those that archives have
        for name in settings.exports.iter().flatten() {
            if let Some((&own, _)) = linker.inputs.offers.get_key_value(name.as_bytes()) {
                exports.push(own);
            }
        }
        exports.sort_unstable();
        exports.dedup();
    }
    let mut roots = exports.clone();
    if !settings.shared {
        roots.push(b"_start");
    }
    for &name in &roots {
        if let Meaning::Place(object, section, _) = linker.name(name, false) {
            linker.reach(object, section);
        } else {
            linker.missing.push(format!("{}, where the program begins", String::from_utf8_lossy(name)));
        }
    }
    while let Some((object, section)) = linker.waiting.pop() {
        linker.follow(object, section);
    }
    if !linker.missing.is_empty() {
        linker.missing.sort();
        linker.missing.dedup();
        fail(&format!("cannot find\n  {}", linker.missing.join("\n  ")));
    }
    linker.place(&exports)
}

fn hash(name: &[u8]) -> usize {
    let mut hash: u32 = 0;
    for &byte in name {
        hash = (hash << 4).wrapping_add(byte as u32);
        let high = hash & 0xf0000000;
        hash = (hash ^ high >> 24) & !high;
    }
    hash as usize
}

pub fn put(bytes: &mut Vec<u8>, n: usize, size: usize) {
    bytes.extend_from_slice(&n.to_le_bytes()[..size]);
}

impl<'a> Linker<'a> {
    fn address(&self, m: Meaning) -> usize {
        match m {
            Meaning::Place(object, section, distance) => self.inputs.objects[object].sections[section].address + distance,
            Meaning::Number(n) => n,
            Meaning::Elsewhere(_) => 0,
        }
    }

    fn place(mut self, exports: &[Bytes]) -> Image {
        let shared = self.settings.shared;
        // Which sections go into which part, the ones of the initializers by their names
        let mut lists: Vec<Vec<(usize, usize)>> = vec![Vec::new(); PARTS.len()];
        for (o, object) in self.inputs.objects.iter().enumerate() {
            for (s, section) in object.sections.iter().enumerate() {
                if section.reached {
                    lists[part_of(section)].push((o, s));
                }
            }
        }
        {
            let objects = &self.inputs.objects;
            lists[FIRST].sort_by_key(|&(o, s)| (objects[o].sections[s].name == b".init_array", objects[o].sections[s].name));
        }
        // The names for the loader: first those from elsewhere, then the own ones
        let mut texts = vec![0u8];
        let mut names = vec![0u8; 24];
        let mut name_list: Vec<Bytes> = vec![b""];
        for &(name, _) in &self.outside {
            name_list.push(name);
        }
        name_list.extend_from_slice(exports);
        let mut places = Vec::new();
        for name in &name_list {
            places.push(if name.is_empty() { 0 } else { texts.len() });
            if !name.is_empty() {
                texts.extend_from_slice(name);
                texts.push(0);
            }
        }
        let mut text = |s: &str| {
            let at = texts.len();
            texts.extend_from_slice(s.as_bytes());
            texts.push(0);
            at
        };
        let mut dynamic: Vec<(usize, usize)> = Vec::new();
        for (i, library) in self.inputs.shared.iter().enumerate() {
            if self.used_libraries.contains(&i) {
                dynamic.push((1, text(&library.name)));
            }
        }
        if !self.settings.own_name.is_empty() {
            dynamic.push((14, text(&self.settings.own_name)));
        }
        if !self.settings.folders.is_empty() {
            dynamic.push((29, text(&self.settings.folders.join(":"))));
        }
        let lists_of_names = name_list.len().next_power_of_two() / 2 + 1;
        let mut table = vec![0; 2 + lists_of_names + name_list.len()];
        table[0] = lists_of_names;
        table[1] = name_list.len();
        for (i, name) in name_list.iter().enumerate().skip(1) {
            let list = 2 + hash(name) % lists_of_names;
            table[2 + lists_of_names + i] = table[list];
            table[list] = i;
        }
        let mut hash_bytes = Vec::new();
        for n in table {
            put(&mut hash_bytes, n, 4);
        }
        let entries = self.loader_entries(&lists);
        // Addresses
        let base = if shared { 0 } else { START };
        let mut parts: Vec<Part> = PARTS.iter().map(|&(name, kind, flags)| Part { name, kind, flags, address: 0, size: 0, bytes: Vec::new() }).collect();
        parts[HASH].bytes = hash_bytes;
        parts[TEXTS].bytes = texts;
        let mut at = base + 0x400; // behind the header of the file
        let mut before = LOADED;
        let mut thread_align = 1;
        for p in 0..PARTS.len() {
            let access = parts[p].flags & (LOADED | CODE | WRITABLE);
            if access != before {
                at = round_up(at, PAGE);
                before = access;
            }
            let mut align = 16;
            for &(o, s) in &lists[p] {
                align = align.max(self.inputs.objects[o].sections[s].align);
            }
            if p == THREAD {
                for &(o, s) in lists[THREAD].iter().chain(&lists[THREAD_ZEROS]) {
                    thread_align = thread_align.max(self.inputs.objects[o].sections[s].align);
                }
                align = align.max(thread_align);
            }
            at = round_up(at, align);
            parts[p].address = at;
            let mut end = at;
            for &(o, s) in &lists[p] {
                let section = &mut self.inputs.objects[o].sections[s];
                end = round_up(end, section.align);
                section.address = end;
                end += section.size;
            }
            end += match p {
                HASH | TEXTS => parts[p].bytes.len(),
                NAMES => 24 * name_list.len(),
                LOADER => 24 * entries,
                JUMPS => 8 * self.cells.len(),
                CELLS => 16 * self.cells.len(),
                DYNAMIC => 16 * (dynamic.len() + 10 + 1), // ten more follow below, and the end
                _ => 0,
            };
            parts[p].size = end - at;
            if p != THREAD_ZEROS {
                at = end; // the zeros of a thread have no place in the program
            }
        }
        let own_values = parts[THREAD].address;
        // Contents
        for (i, name) in name_list.iter().enumerate().skip(1) {
            put(&mut names, places[i], 4);
            if i <= self.outside.len() {
                put(&mut names, if self.outside[i - 1].1 { 0x20 } else { 0x10 }, 1);
                names.resize(names.len() + 19, 0);
                continue;
            }
            let (object, symbol) = self.globals[name];
            let symbol = self.inputs.objects[object].symbols[symbol];
            let m = self.name(name, false);
            let mut value = self.address(m);
            if symbol.kind == 6 {
                value -= own_values;
            }
            put(&mut names, 0x10 | symbol.kind as usize, 1);
            put(&mut names, 0, 1);
            put(&mut names, 1, 2);
            put(&mut names, value, 8);
            put(&mut names, symbol.size, 8);
        }
        parts[NAMES].bytes = names;
        let mut loader = Vec::new();
        for p in 0..PARTS.len() {
            let mut bytes = std::mem::replace(&mut parts[p].bytes, Vec::new());
            if parts[p].kind != ZEROS {
                for &(o, s) in &lists[p] {
                    bytes.resize(self.inputs.objects[o].sections[s].address - parts[p].address, 0);
                    self.write_section(o, s, &mut bytes, &mut loader, &parts);
                }
            }
            parts[p].bytes = bytes;
        }
        let (cells, jumps) = self.write_cells(&mut loader, &parts);
        parts[CELLS].bytes = cells;
        parts[JUMPS].bytes = jumps;
        if loader.len() != 24 * entries {
            fail("wrong number of changes for the loader");
        }
        for &(tag, p) in [(4, HASH), (5, TEXTS), (6, NAMES), (7, LOADER), (25, FIRST)].iter() {
            dynamic.push((tag, parts[p].address));
        }
        dynamic.extend_from_slice(&[(10, parts[TEXTS].size), (11, 24), (8, loader.len()), (9, 24), (27, parts[FIRST].size)]);
        dynamic.retain(|&(tag, n)| (tag != 25 && tag != 27) || (parts[FIRST].size != 0 && n != 0));
        for &(tag, n) in &dynamic {
            put(&mut parts[DYNAMIC].bytes, tag, 8);
            put(&mut parts[DYNAMIC].bytes, n, 8);
        }
        parts[LOADER].bytes = loader;
        let thread_size = parts[THREAD_ZEROS].address + parts[THREAD_ZEROS].size - own_values;
        let has_values = parts[THREAD].size + parts[THREAD_ZEROS].size != 0;
        let mut entry = 0;
        if !shared {
            let m = self.name(b"_start", false);
            entry = self.address(m);
        }
        let mut rest = Vec::new();
        self.keep_apart(&mut rest);
        let symbols = self.symbols();
        let dynamic = (parts[DYNAMIC].address, parts[DYNAMIC].size);
        let own_values = if has_values { Some((own_values, parts[THREAD].size, thread_size, thread_align)) } else { None };
        parts.extend(rest);
        Image { parts, entry, own_values, dynamic, symbols }
    }

    // How many changes are left to the loader
    fn loader_entries(&mut self, lists: &[Vec<(usize, usize)>]) -> usize {
        let shared = self.settings.shared;
        let mut count = 0;
        for &(o, s) in lists.iter().flatten() {
            let list: Vec<Change> = changes(&self.inputs.objects[o].sections[s]).filter(|c| c.kind == WORD).collect();
            for change in list {
                count += match self.meaning(o, change.symbol) {
                    Meaning::Place(..) => shared as usize,
                    Meaning::Elsewhere(_) => 1,
                    Meaning::Number(_) => 0,
                };
            }
        }
        for &cell in &self.cells {
            count += match cell {
                Cell::Address(Meaning::Place(..)) | Cell::Pair(Meaning::Place(..)) => shared as usize,
                Cell::Address(Meaning::Elsewhere(_)) => 1,
                Cell::Pair(Meaning::Elsewhere(_)) => 2,
                _ => 0,
            };
        }
        count
    }

    fn write_section(&mut self, o: usize, s: usize, bytes: &mut Vec<u8>, loader: &mut Vec<u8>, parts: &[Part]) {
        let section = &self.inputs.objects[o].sections[s];
        let start = bytes.len();
        let address = section.address;
        bytes.extend_from_slice(section.bytes);
        let list: Vec<Change> = changes(section).collect();
        for change in list {
            let m = self.meaning(o, change.symbol);
            let here = address + change.at;
            let target = self.address(m).wrapping_add(change.add);
            let mut size = 4;
            let value;
            if change.kind == WORD {
                size = 8;
                value = target;
                match m {
                    Meaning::Place(..) if self.settings.shared => self.for_loader(loader, here, MOVED, 0, target),
                    Meaning::Elsewhere(name) => self.for_loader(loader, here, WORD, name + 1, change.add),
                    _ => {}
                }
            } else if change.kind == NEAR || change.kind == NEAR_FUNCTION {
                let mut to = target;
                if let Meaning::Elsewhere(name) = m {
                    if change.kind == NEAR {
                        fail(&format!("{} is in a library, but {} expects it here", String::from_utf8_lossy(self.outside[name].0), self.inputs.objects[o].path));
                    }
                    to = (parts[JUMPS].address + 8 * self.cell_numbers[&Cell::Jump(name)]).wrapping_add(change.add);
                }
                value = to.wrapping_sub(here);
            } else if NEAR_CELL.contains(&change.kind) || change.kind == OF_THREAD_PAIR {
                let cell = if change.kind == OF_THREAD_PAIR { Cell::Pair(m) } else { Cell::Address(m) };
                value = (parts[CELLS].address + 16 * self.cell_numbers[&cell]).wrapping_add(change.add).wrapping_sub(here);
            } else if SHORT.contains(&change.kind) && !self.settings.shared {
                value = target;
            } else if change.kind == FAR {
                size = 8;
                value = target.wrapping_sub(here);
            } else if change.kind == 0 {
                continue;
            } else {
                fail(&format!("{}: unknown kind of address {}", self.inputs.objects[o].path, change.kind));
            }
            if size == 4 && value as i32 as usize != value && !(change.kind == SHORT[0] && value >> 32 == 0) {
                fail(&format!("{}: an address is too far away", self.inputs.objects[o].path));
            }
            let at = start + change.at;
            bytes[at..at + size].copy_from_slice(&value.to_le_bytes()[..size]);
        }
    }

    fn for_loader(&self, loader: &mut Vec<u8>, at: usize, kind: usize, name: usize, add: usize) {
        put(loader, at, 8);
        put(loader, kind | name << 32, 8);
        put(loader, add, 8);
    }

    // Cells of 16 bytes, and jumps of 8 bytes through them
    fn write_cells(&mut self, loader: &mut Vec<u8>, parts: &[Part]) -> (Vec<u8>, Vec<u8>) {
        let shared = self.settings.shared;
        let mut cells = Vec::new();
        let mut jumps = Vec::new();
        for (i, &cell) in self.cells.iter().enumerate() {
            let at = parts[CELLS].address + 16 * i;
            let mut pair = (0, 0);
            match cell {
                Cell::Address(m) => {
                    pair.0 = self.address(m);
                    match m {
                        Meaning::Place(..) if shared => self.for_loader(loader, at, MOVED, 0, pair.0),
                        Meaning::Elsewhere(name) => self.for_loader(loader, at, CELL_BY_NAME, name + 1, 0),
                        _ => {}
                    }
                }
                Cell::Pair(m) => {
                    if let Meaning::Elsewhere(name) = m {
                        self.for_loader(loader, at, LIBRARY_NUMBER, name + 1, 0);
                        self.for_loader(loader, at + 8, DISTANCE_OF_THREAD, name + 1, 0);
                    } else {
                        pair = (1, self.address(m) - parts[THREAD].address);
                        if shared {
                            pair.0 = 0;
                            self.for_loader(loader, at, LIBRARY_NUMBER, 0, 0);
                        }
                    }
                }
                Cell::Jump(_) => {}
            }
            put(&mut cells, pair.0, 8);
            put(&mut cells, pair.1, 8);
            // jmp [rip + distance]
            let mut distance = 0;
            if let Cell::Jump(name) = cell {
                let to = parts[CELLS].address + 16 * self.cell_numbers[&Cell::Address(Meaning::Elsewhere(name))];
                distance = to.wrapping_sub(parts[JUMPS].address + 8 * i + 6);
            }
            put(&mut jumps, 0x25ff, 2);
            put(&mut jumps, distance, 4);
            put(&mut jumps, 0xcccc, 2);
        }
        (cells, jumps)
    }

    // What rustc wants to find in a library but no program needs
    fn keep_apart(&self, parts: &mut Vec<Part>) {
        let mut bytes = Vec::new();
        for object in &self.inputs.objects {
            for section in object.sections.iter().filter(|s| s.name == b".rustc") {
                bytes.extend_from_slice(section.bytes);
            }
        }
        if !bytes.is_empty() {
            parts.push(Part { name: ".rustc", kind: DATA, flags: 0, address: 0, size: bytes.len(), bytes });
        }
    }

    // For those who look into a program
    fn symbols(&self) -> Vec<(Bytes, usize, usize, bool)> {
        let mut list = Vec::new();
        for object in &self.inputs.objects {
            for symbol in &object.symbols {
                if (symbol.kind == 1 || symbol.kind == 2) && symbol.section != 0 && symbol.section < object.sections.len() && !symbol.name.is_empty() {
                    let section = &object.sections[symbol.section];
                    if section.reached {
                        list.push((symbol.name, section.address + symbol.value, symbol.size, symbol.kind == 2));
                    }
                }
            }
        }
        list
    }
}
