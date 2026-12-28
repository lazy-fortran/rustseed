// The addresses of a computer by its name: written as numbers, from the file /etc/hosts, or from the servers in /etc/resolv.conf, which
// are asked by the protocol DNS (RFC 1035). A name is always taken as whole: no other domain is added to it
use crate::files::{close, open, poll, read};
use crate::network::{connect, recv, send, socket};
use crate::*;
use core::ptr::null_mut;

const NO_NAME: i32 = -2;
const TRY_AGAIN: i32 = -3;
const NO_SERVICE: i32 = -8;
const NO_MEMORY: i32 = -10;
const FAMILY_4: i32 = 2;
const FAMILY_6: i32 = 10;

#[derive(Clone, Copy, PartialEq)]
enum Computer {
    Four([u8; 4]),
    Six([u8; 16]),
}

// ------ Addresses as text

fn four(text: &[u8]) -> Option<[u8; 4]> {
    let mut result = [0u8; 4];
    let mut count = 0;
    for part in text.split(|c| *c == b'.') {
        if count == 4 || part.is_empty() || part.len() > 3 {
            return None;
        }
        let mut n = 0usize;
        for c in part {
            if !(b'0'..=b'9').contains(c) {
                return None;
            }
            n = 10 * n + (*c - b'0') as usize;
        }
        if n > 255 {
            return None;
        }
        result[count] = n as u8;
        count += 1;
    }
    if count == 4 { Some(result) } else { None }
}

// Groups of four hexadecimal digits. :: stands for as many zeros as are missing, and the end may be an address of four bytes
fn six(text: &[u8]) -> Option<[u8; 16]> {
    let mut result = [0u8; 16];
    let (mut count, mut gap) = (0, 16);
    let mut at = 0;
    if text.starts_with(b"::") {
        gap = 0;
        at = 2;
    }
    while at < text.len() {
        let mut end = at;
        while end < text.len() && text[end] != b':' {
            end += 1;
        }
        let part = &text[at..end];
        if part.contains(&b'.') && end == text.len() && count <= 12 {
            result[count..count + 4].copy_from_slice(&four(part)?);
            count += 4;
            break;
        }
        if part.is_empty() || part.len() > 4 || count == 16 {
            return None;
        }
        let mut n = 0usize;
        for c in part {
            n = 16 * n + (*c as char).to_digit(16)? as usize;
        }
        result[count] = (n >> 8) as u8;
        result[count + 1] = n as u8;
        count += 2;
        if text[end..].starts_with(b"::") {
            if gap < 16 {
                return None;
            }
            gap = count;
            end += 1;
        } else if end + 1 == text.len() {
            return None;
        }
        at = end + 1;
    }
    if gap == 16 {
        return if count == 16 { Some(result) } else { None };
    }
    if count == 16 {
        return None;
    }
    let mut whole = [0u8; 16];
    whole[..gap].copy_from_slice(&result[..gap]);
    whole[16 - (count - gap)..].copy_from_slice(&result[gap..count]);
    Some(whole)
}

fn computer(text: &[u8]) -> Option<Computer> {
    four(text).map(Computer::Four).or_else(|| six(text).map(Computer::Six))
}

// ------ The result: a list of blocks, each with its address behind it

#[repr(C)]
pub struct Entry {
    flags: i32,
    family: i32,
    kind: i32,
    protocol: i32,
    size: u32,
    address: *mut u8,
    name: *mut u8,
    next: *mut Entry,
}

struct List {
    first: *mut Entry,
    last: *mut Entry,
    family: i32,
    kind: i32,
    protocol: i32,
    port: u16,
}

impl List {
    // The address of a computer with a port, as the kernel wants it. Gives its size
    unsafe fn write(computer: Computer, port: u16, to: *mut u8) -> u32 {
        core::ptr::write_bytes(to, 0, 28);
        *(to.add(2) as *mut [u8; 2]) = port.to_be_bytes();
        match computer {
            Computer::Four(bytes) => {
                *(to as *mut u16) = FAMILY_4 as u16;
                *(to.add(4) as *mut [u8; 4]) = bytes;
                16
            }
            Computer::Six(bytes) => {
                *(to as *mut u16) = FAMILY_6 as u16;
                *(to.add(8) as *mut [u8; 16]) = bytes;
                28
            }
        }
    }
    unsafe fn add(&mut self, computer: Computer) {
        let family = if let Computer::Four(_) = computer { FAMILY_4 } else { FAMILY_6 };
        if self.family != 0 && self.family != family {
            return;
        }
        let entry = memory::malloc(core::mem::size_of::<Entry>() + 28) as *mut Entry;
        if entry.is_null() {
            return;
        }
        let address = entry.add(1) as *mut u8;
        let size = List::write(computer, self.port, address);
        *entry = Entry { flags: 0, family, kind: self.kind, protocol: self.protocol, size, address, name: null_mut(), next: null_mut() };
        if self.last.is_null() {
            self.first = entry;
        } else {
            (*self.last).next = entry;
        }
        self.last = entry;
    }
}

// ------ Files with lines of words

unsafe fn lines(path: &[u8], each: &mut dyn FnMut(&[u8])) {
    let file = open(path.as_ptr(), 0x80000, 0);
    if file < 0 {
        return;
    }
    let mut buffer = [0u8; 4096];
    let mut filled = 0;
    loop {
        let n = read(file, buffer.as_mut_ptr().add(filled), buffer.len() - filled);
        if n <= 0 {
            break;
        }
        filled += n as usize;
        let mut from = 0;
        while let Some(length) = buffer[from..filled].iter().position(|c| *c == b'\n') {
            each(without_comment(&buffer[from..from + length]));
            from += length + 1;
        }
        // a line that is longer than the buffer is lost
        if from == 0 && filled == buffer.len() {
            from = filled;
        }
        buffer.copy_within(from..filled, 0);
        filled -= from;
    }
    each(without_comment(&buffer[..filled]));
    close(file);
}
fn without_comment(line: &[u8]) -> &[u8] {
    &line[..line.iter().position(|c| *c == b'#' || *c == b';').unwrap_or(line.len())]
}
fn words(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    line.split(|c| *c == b' ' || *c == b'\t' || *c == b'\r').filter(|word| !word.is_empty())
}

// ------ DNS

const ADDRESS_4: u8 = 1;
const ADDRESS_6: u8 = 28;

// A question: number, one question that wants the server to ask others, the name in parts with their lengths, kind, class internet
fn question(name: &[u8], kind: u8, number: [u8; 2], to: &mut [u8; 300]) -> Option<usize> {
    to[..12].copy_from_slice(&[number[0], number[1], 1, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    let mut at = 12;
    let name = if name.ends_with(b".") { &name[..name.len() - 1] } else { name };
    if name.len() > 253 {
        return None;
    }
    for part in name.split(|c| *c == b'.') {
        if part.is_empty() || part.len() > 63 {
            return None;
        }
        to[at] = part.len() as u8;
        to[at + 1..at + 1 + part.len()].copy_from_slice(part);
        at += 1 + part.len();
    }
    to[at..at + 5].copy_from_slice(&[0, 0, kind, 0, 1]);
    Some(at + 5)
}

// Behind a name: parts with their lengths until 0, or two bytes that say where the rest is
fn behind_name(message: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let length = *message.get(at)? as usize;
        if length >= 0xc0 {
            return Some(at + 2);
        }
        at += 1 + length;
        if length == 0 {
            return Some(at);
        }
    }
}

// None if this does not answer the question. Otherwise whether the server knew something about the name
unsafe fn answer(message: &[u8], asked: &[u8], list: &mut List) -> Option<bool> {
    if message.len() < asked.len() || message[..2] != asked[..2] || message[2] & 0x80 == 0 || !message[12..asked.len()].eq_ignore_ascii_case(&asked[12..]) {
        return None;
    }
    let failure = message[3] & 15;
    if failure != 0 {
        return if failure == 3 { Some(false) } else { None };
    }
    let mut at = asked.len();
    for _i in 0..(message[6] as usize) << 8 | message[7] as usize {
        // kind, class, 4 bytes of time, length
        at = behind_name(message, at)?;
        let head = message.get(at..at + 10)?;
        let length = (head[8] as usize) << 8 | head[9] as usize;
        let data = message.get(at + 10..at + 10 + length)?;
        if head[0] == 0 && head[1] == ADDRESS_4 && length == 4 {
            list.add(Computer::Four([data[0], data[1], data[2], data[3]]));
        }
        if head[0] == 0 && head[1] == ADDRESS_6 && length == 16 {
            let mut bytes = [0u8; 16];
            bytes.copy_from_slice(data);
            list.add(Computer::Six(bytes));
        }
        at += 10 + length;
    }
    Some(true)
}

// Both questions at once. Whether the server answered
unsafe fn ask(server: Computer, name: &[u8], list: &mut List) -> bool {
    let mut address = [0u8; 28];
    let size = List::write(server, 53, address.as_mut_ptr());
    // for messages, closed when another program starts
    let connection = socket(if size == 16 { FAMILY_4 } else { FAMILY_6 } as usize, 0x80002, 0);
    if connection < 0 {
        return false;
    }
    let mut questions = [[0u8; 300]; 2];
    let mut lengths = [0usize; 2];
    let mut numbers = [0u8; 4];
    process::getrandom(numbers.as_mut_ptr() as usize, 4, 0);
    let mut open_questions = 0;
    if connect(connection as usize, address.as_ptr() as usize, size as usize) == 0 {
        for (i, kind, family) in [(0, ADDRESS_4, FAMILY_4), (1, ADDRESS_6, FAMILY_6)].iter() {
            if list.family != 0 && list.family != *family {
                continue;
            }
            if let Some(length) = question(name, *kind, [numbers[2 * i], numbers[2 * i + 1]], &mut questions[*i]) {
                lengths[*i] = length;
                open_questions += 1;
                send(connection as usize, questions[*i].as_ptr() as usize, length, 0x4000);
            }
        }
    }
    let asked = open_questions;
    while open_questions > 0 {
        let mut wait = [connection as u64 & 0xffffffff | 1 << 32]; // file and what to wait for: something to read
        if poll(wait.as_mut_ptr() as usize, 1, 3000) <= 0 {
            break;
        }
        let mut message = [0u8; 4096];
        let n = recv(connection as usize, message.as_mut_ptr() as usize, message.len(), 0);
        if n < 0 {
            break;
        }
        for i in 0..2 {
            if lengths[i] > 0 && answer(&message[..n as usize], &questions[i][..lengths[i]], list).is_some() {
                lengths[i] = 0;
                open_questions -= 1;
            }
        }
    }
    close(connection as i32);
    asked > 0 && open_questions == 0 || !list.first.is_null()
}

#[no_mangle]
pub unsafe extern "C" fn getaddrinfo(name: *const u8, service: *const u8, hints: *const Entry, to: *mut *mut Entry) -> i32 {
    let mut list = List { first: null_mut(), last: null_mut(), family: 0, kind: 1, protocol: 0, port: 0 };
    let mut passive = false;
    if !hints.is_null() {
        list.family = (*hints).family;
        list.protocol = (*hints).protocol;
        passive = (*hints).flags & 1 != 0;
        if (*hints).kind != 0 {
            list.kind = (*hints).kind;
        }
    }
    if !service.is_null() {
        let mut port = 0usize;
        for c in text(service) {
            if !(b'0'..=b'9').contains(c) || port > 65535 {
                return NO_SERVICE;
            }
            port = 10 * port + (*c - b'0') as usize;
        }
        list.port = port as u16;
    }
    if name.is_null() {
        let mut own = [0u8; 16];
        own[15] = !passive as u8;
        list.add(Computer::Six(own));
        list.add(Computer::Four(if passive { [0; 4] } else { [127, 0, 0, 1] }));
    } else if let Some(computer) = computer(text(name)) {
        list.add(computer);
    } else {
        let name = text(name);
        let mut known = false;
        lines(b"/etc/hosts\0", &mut |line| {
            let mut words = words(line);
            if let Some(computer) = words.next().and_then(computer) {
                if words.any(|own| own.eq_ignore_ascii_case(name)) {
                    list.add(computer);
                    known = true;
                }
            }
        });
        if !known {
            let mut servers = [Computer::Four([127, 0, 0, 1]); 3];
            let mut count = 0;
            lines(b"/etc/resolv.conf\0", &mut |line| {
                let mut words = words(line);
                if words.next() == Some(b"nameserver") && count < 3 {
                    if let Some(server) = words.next().and_then(computer) {
                        servers[count] = server;
                        count += 1;
                    }
                }
            });
            for _try in 0..2 {
                for server in servers[..if count == 0 { 1 } else { count }].iter() {
                    known = known || ask(*server, name, &mut list);
                }
            }
            if !known {
                return TRY_AGAIN;
            }
        }
    }
    *to = list.first;
    if list.first.is_null() { NO_NAME } else { 0 }
}

#[no_mangle]
pub unsafe extern "C" fn freeaddrinfo(list: *mut Entry) {
    let mut entry = list;
    while !entry.is_null() {
        let next = (*entry).next;
        memory::free(entry as Address);
        entry = next;
    }
}

#[no_mangle]
pub unsafe extern "C" fn gai_strerror(error: i32) -> *const u8 {
    let text: &[u8] = match error {
        NO_NAME => b"no computer has this name\0",
        TRY_AGAIN => b"no server for names answers\0",
        NO_SERVICE => b"a service is known by its number only\0",
        NO_MEMORY => b"no memory\0",
        _ => b"unknown error\0",
    };
    text.as_ptr()
}

// The files are read for every question
#[no_mangle]
pub unsafe extern "C" fn __res_init() -> i32 {
    0
}
