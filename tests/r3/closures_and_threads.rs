use std::cell::RefCell;
type F = fn(&mut Vec<u32>, u32);
fn push(v: &mut Vec<u32>, a: u32) {
    v.push(a)
}
fn twice(v: &mut Vec<u32>, a: u32) {
    v.push(a);
    v.push(a)
}
struct P {
    f: F,
    n: u32,
}
static T: &[(&str, F)] = &[("a", push), ("b", twice)];
thread_local! { static S: RefCell<Vec<u32>> = RefCell::new(vec![]); }
fn make() -> Vec<Box<dyn Fn(u32)>> {
    let mut out: Vec<Box<dyn Fn(u32)>> = vec![];
    for (_name, f) in T {
        out.push(Box::new(|a| S.with_borrow_mut(|s| f(s, a))));
    }
    out
}
struct C<'a, 'm> {
    set: &'a [u32],
    own: Vec<u32>,
    m: &'m mut u32,
}
impl<'a, 'm> C<'a, 'm> {
    fn it(&self) -> impl Fn(u32) -> bool + 'a + use<'a, 'm> {
        let set = &self.set;
        |x| set.contains(&x)
    }
    fn it2(&self) -> Box<dyn Fn(u32) -> bool + 'a> {
        Box::new(|x| self.set.contains(&x))
    }
    fn count(&mut self) {
        let mut g = || {
            *self.m += 1;
            self.own.push(1);
        };
        g();
        g();
        let k = || self.own.len();
        println!("{}", k());
    }
}
fn returned<'a>(x: &'a mut (u32, Vec<u32>)) -> impl FnMut() -> usize + 'a {
    || {
        x.0 += 1;
        x.1.push(x.0);
        x.1.len()
    }
}
fn len<'a>(x: &'a Option<String>) -> impl Fn() -> usize + 'a {
    || match x {
        Some(s) => s.len(),
        None => 0,
    }
}
fn main() {
    let l = make();
    let z = [0usize; 40];
    println!("{}", z.len());
    for (i, f) in l.iter().enumerate() {
        f(i as u32 + 5)
    }
    S.with_borrow(|s| println!("{s:?}"));
    let v = vec![1, 2, 3];
    let mut m = 5;
    let (a, b);
    {
        let mut c = C {
            set: &v,
            own: vec![9],
            m: &mut m,
        };
        c.count();
        a = c.it();
        b = c.it2();
    }
    println!("{} {} {} {}", a(2), a(7), b(3), b(8));
    println!("{m}");
    let mut p = (3, vec![]);
    {
        let mut r = returned(&mut p);
        r();
        println!("{}", r());
    }
    println!("{p:?}");
    let o = Some("hello".to_string());
    let q = len(&o);
    println!("{}", q());
    let bx = Box::new((String::from("x"), String::from("y")));
    let h = || bx.0.len();
    println!("{} {}", h(), bx.1);
    let k = move || bx.0.len() + 1;
    println!("{}", k());
    let bx = Box::new((String::from("x"), String::from("y")));
    let k = || {
        let s = bx.0;
        s
    };
    println!("{}", k());
    let mut t = ((1, String::from("a")), 2);
    {
        let mut w = || {
            t.0.1.push('b');
            let n = || t.0.1.len();
            n()
        };
        println!("{}", w());
    }
    println!("{t:?}");
    let pp = P { f: push, n: 3 };
    let rp = &pp;
    let mut vv = vec![];
    {
        let mut j = || (rp.f)(&mut vv, rp.n);
        j();
        j();
    }
    println!("{vv:?}");
}
