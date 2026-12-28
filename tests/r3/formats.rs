use std::io::Write;
fn show(n: u64) {
    let mut b = [b' '; 21];
    let mut n = n;
    let mut i = 20;
    b[20] = b'\n';
    loop {
        i -= 1;
        b[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    std::io::stdout().write_all(&b).unwrap();
}
#[derive(Clone, Copy)]
struct Opts {
    fill: char,
    w: Option<usize>,
    p: Option<usize>,
}
fn pad(o: &Opts, s: &str) -> u64 {
    if o.w.is_none() && o.p.is_none() {
        return 1;
    }
    if let Some(w) = o.w {
        return w as u64 + s.len() as u64;
    }
    7
}
fn main() {
    show(42);
    let a = [1u8, 2, 3, 4, 5];
    let s = &a[1..4];
    show(s.len() as u64);
    show(s[2] as u64);
    let t = &s[1..];
    show(t.len() as u64);
    show(pad(
        &Opts {
            fill: ' ',
            w: None,
            p: None,
        },
        "abc",
    ));
    show(pad(
        &Opts {
            fill: ' ',
            w: Some(3),
            p: None,
        },
        "abc",
    ));
    show(pad(
        &Opts {
            fill: ' ',
            w: None,
            p: Some(2),
        },
        "abc",
    ));
    let mut v = Vec::new();
    v.extend_from_slice(b"hello\n");
    std::io::stdout().write_all(&v).unwrap();
    let mut st = String::new();
    st.push_str("abc");
    st.push('d');
    show(st.len() as u64);
    let n = 42.to_string();
    show(n.len() as u64);
    let n = "abc".to_string();
    show(n.len() as u64);
    let n = format!("{}", "abc");
    show(n.len() as u64);
    let n = format!("x{}y", 'c');
    show(n.len() as u64);
    show(core::fmt::Arguments::as_str(&format_args!("hello")).is_some() as u64);
}
