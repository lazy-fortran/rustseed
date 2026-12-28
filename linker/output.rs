// Writes the file
use crate::input::{CODE, LOADED, OF_THREAD, WRITABLE, ZEROS};
use crate::link::{put, round_up, Image, Part};
use crate::{fail, Settings};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

struct Segment {
    kind: usize,
    access: usize,
    from: usize,
    at: usize,
    file_size: usize,
    size: usize,
    align: usize,
}

// Neighbours with the same access become one segment
fn segments(parts: &[Part], base: usize) -> Vec<Segment> {
    let mut list: Vec<Segment> = Vec::new();
    for part in parts {
        let of_thread = part.flags & OF_THREAD != 0 && part.kind == ZEROS;
        if part.flags & LOADED == 0 || part.size == 0 || of_thread {
            continue;
        }
        let access = 4 | (part.flags & WRITABLE != 0) as usize * 2 | (part.flags & CODE != 0) as usize;
        let end = part.address + part.size;
        if list.last().map_or(true, |s| s.access != access) {
            let at = if list.is_empty() { base } else { part.address / 4096 * 4096 };
            list.push(Segment { kind: 1, access, from: at - base, at, file_size: 0, size: 0, align: 4096 });
        }
        let last = list.len() - 1;
        let own = &mut list[last];
        own.size = end - own.at;
        if part.kind != ZEROS {
            own.file_size = own.size;
        }
    }
    list
}

pub fn write(settings: &Settings, image: Image) {
    let mut parts = image.parts;
    let base = parts[0].address / 4096 * 4096;
    let mut segments = segments(&parts, base);
    if let Some((at, file_size, size, align)) = image.own_values {
        segments.push(Segment { kind: 7, access: 4, from: at - base, at, file_size, size, align });
    }
    let (at, size) = image.dynamic;
    segments.push(Segment { kind: 2, access: 6, from: at - base, at, file_size: size, size, align: 8 });
    segments.push(Segment { kind: 0x6474e551, access: 6, from: 0, at: 0, file_size: 0, size: 0, align: 16 }); // the stack holds no code
    if !settings.without_names {
        let mut symbols = vec![0; 24];
        let mut texts = vec![0];
        for (name, address, size, is_code) in &image.symbols {
            put(&mut symbols, texts.len(), 4);
            put(&mut symbols, if *is_code { 2 } else { 1 }, 1);
            put(&mut symbols, 0, 1);
            put(&mut symbols, parts.iter().rposition(|p| p.flags & LOADED != 0 && p.address <= *address).map_or(0, |i| i + 1), 2);
            put(&mut symbols, *address, 8);
            put(&mut symbols, *size, 8);
            texts.extend_from_slice(name);
            texts.push(0);
        }
        parts.push(Part { name: ".symtab", kind: 2, flags: 0, address: 0, size: symbols.len(), bytes: symbols });
        parts.push(Part { name: ".strtab", kind: 3, flags: 0, address: 0, size: texts.len(), bytes: texts });
    }
    parts.push(Part { name: ".shstrtab", kind: 3, flags: 0, address: 0, size: 0, bytes: Vec::new() });
    let mut names = vec![0];
    let mut file: Vec<u8> = vec![0; 0x400];
    let mut table: Vec<u8> = vec![0; 64];
    let number_of = |parts: &[Part], name: &str| parts.iter().position(|p| p.name == name).map_or(0, |i| i + 1);
    let links = [(".hash", number_of(&parts, ".dynsym")), (".dynsym", number_of(&parts, ".dynstr")), (".rela.dyn", number_of(&parts, ".dynsym")), (".dynamic", number_of(&parts, ".dynstr")), (".symtab", number_of(&parts, ".strtab"))];
    let last = parts.len() - 1;
    for (i, part) in parts.iter_mut().enumerate() {
        put(&mut table, names.len(), 4);
        names.extend_from_slice(part.name.as_bytes());
        names.push(0);
        if i == last {
            part.bytes = std::mem::replace(&mut names, Vec::new());
            part.size = part.bytes.len();
        }
        let mut from = round_up(file.len(), 16);
        if part.flags & LOADED != 0 {
            from = part.address - base;
        }
        if !part.bytes.is_empty() {
            file.resize(from, 0);
            file.extend_from_slice(&part.bytes);
        }
        let link = links.iter().find(|l| l.0 == part.name).map_or(0, |l| l.1);
        let last_local = match part.name {
            ".dynsym" => 1,
            ".symtab" => part.size / 24,
            _ => 0,
        };
        let entry = match part.name {
            ".dynsym" | ".symtab" | ".rela.dyn" => 24,
            ".dynamic" => 16,
            ".hash" => 4,
            _ => 0,
        };
        for &(n, size) in [(part.kind, 4), (part.flags, 8), (part.address, 8), (from, 8), (part.size, 8), (link, 4), (last_local, 4), (16, 8), (entry, 8)].iter() {
            put(&mut table, n, size);
        }
    }
    let section_place = round_up(file.len(), 8);
    file.resize(section_place, 0);
    file.extend_from_slice(&table);
    let mut header = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0".to_vec();
    for &(n, size) in [(if settings.shared { 3 } else { 2 }, 2), (62, 2), (1, 4), (image.entry, 8), (64, 8), (section_place, 8), (0, 4), (64, 2), (56, 2), (segments.len(), 2), (64, 2), (parts.len() + 1, 2), (parts.len(), 2)].iter() {
        put(&mut header, n, size);
    }
    for s in &segments {
        for &(n, size) in [(s.kind, 4), (s.access, 4), (s.from, 8), (s.at, 8), (s.at, 8), (s.file_size, 8), (s.size, 8), (s.align, 8)].iter() {
            put(&mut header, n, size);
        }
    }
    file[..header.len()].copy_from_slice(&header);
    // an old file may be running: it is replaced, not overwritten
    let _ = std::fs::remove_file(&settings.output);
    let written = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o777).open(&settings.output).and_then(|mut f| {
        std::io::Write::write_all(&mut f, &file)?;
        let mode = f.metadata()?.permissions().mode();
        f.set_permissions(std::fs::Permissions::from_mode(mode | (mode & 0o444) >> 2))
    });
    if let Err(e) = written {
        fail(&format!("{}: {}", settings.output.display(), e));
    }
}
