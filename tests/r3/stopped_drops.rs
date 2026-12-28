use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
struct D(&'static str);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn maybe(b: bool) -> Option<D> {
    let x = D("x");
    let y = D("y");
    if b {
        return Some(x);
    }
    let _z = y;
    None
}
fn moves(n: i32) {
    let a = D("a");
    let b = (D("b1"), D("b2"));
    if n > 1 {
        drop(a);
    }
    if n > 2 {
        let (p, _) = b;
        println!("p {}", p.0);
    }
    println!("end {}", n);
}
fn main() {
    let m = Arc::new(Mutex::new(0));
    let mut hs = vec![];
    for i in 0..8 {
        let m = m.clone();
        hs.push(thread::spawn(move || {
            for _ in 0..1000 {
                *m.lock().unwrap() += i;
            }
            i * 2
        }));
    }
    let r: Vec<i32> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    println!("{:?} {}", r, *m.lock().unwrap());
    let (tx, rx) = mpsc::channel();
    for i in 0..3 {
        let tx = tx.clone();
        thread::spawn(move || tx.send(i * 10).unwrap());
    }
    drop(tx);
    let mut g: Vec<i32> = rx.iter().collect();
    g.sort();
    println!("{:?}", g);
    maybe(true);
    maybe(false);
    moves(1);
    moves(2);
    moves(3);
    let rc = Rc::new(D("rc"));
    let w = Rc::downgrade(&rc);
    println!("{}", Rc::strong_count(&rc));
    drop(rc);
    println!("{}", w.upgrade().is_none());
    let args: Vec<String> = std::env::args().skip(1).collect();
    println!("{:?}", args);
    let e = std::fs::read_to_string("/nonexistent");
    println!("{:?}", e);
    let v: Vec<u32> = Vec::new();
    let i = args.len() + 3;
    println!("{}", v[i]);
}
