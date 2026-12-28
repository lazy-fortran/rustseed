#[derive(Debug)]
struct Pat {
    span: u32,
    kind: K,
    extra: Option<Box<Vec<u32>>>,
}
#[derive(Debug)]
enum K {
    Wild,
    D { pin: bool, sub: Box<Pat> },
    E { sub: Box<Pat>, b: u8 },
}
impl Drop for Pat {
    fn drop(&mut self) {
        println!("drop {}", self.span)
    }
}
struct C {
    t: Option<u32>,
    n: Vec<u32>,
}
impl C {
    fn un(&mut self, i: u32) -> Box<Pat> {
        if i > 100 {
            return Box::new(Pat {
                span: 1,
                kind: K::Wild,
                extra: None,
            });
        }
        let mut span = i;
        let kind = match i {
            0 => K::Wild,
            1 => return self.un(200),
            _ => {
                span += 5;
                K::E { sub: self.un(0), b: 3 }
            }
        };
        Box::new(Pat { span, kind, extra: None })
    }
    fn low(&mut self, i: u32, adj: &[u8]) -> Box<Pat> {
        let mut o = None;
        if let Some(s) = &mut self.t
            && adj.iter().any(|a| *a == 1)
        {
            o = Some(*s);
            *s += 1;
        }
        let u = match i {
            7 if self.n.contains(&i) => self.low(1, adj),
            _ => self.un(i),
        };
        let a = adj.iter().rev().fold(u, |p, a| {
            let span = p.span + 1;
            let kind = match *a {
                0 => K::D { pin: false, sub: p },
                1 => {
                    let b = self.n.len() as u8;
                    K::E { sub: p, b }
                }
                _ => K::D { pin: true, sub: p },
            };
            Box::new(Pat { span, kind, extra: None })
        });
        if let Some(s) = &mut self.t
            && adj.iter().any(|a| *a == 1)
        {
            *s -= o.unwrap();
        }
        a
    }
}
fn from(c: &mut C, i: u32, e: Option<u32>) -> Box<Pat> {
    let mut p = c.low(i, &[0, 1, 2]);
    if let Some(l) = e
        && let Some(&u) = c.n.get(l as usize)
    {
        p.extra.get_or_insert_default().push(u);
    }
    p
}
struct Param {
    pat: Option<Box<Pat>>,
    ty: u32,
}
fn params<'a>(c: &'a mut C, l: &'a [u32]) -> impl Iterator<Item = Param> + 'a {
    l.iter().enumerate().map(move |(i, p)| {
        let ty = if i == 9 { 1 } else { l[i] };
        let pat: Box<Pat> = from(c, *p, Some(0));
        Param { pat: Some(pat), ty }
    })
}
fn main() {
    let mut c = C { t: Some(3), n: vec![7, 8] };
    println!("{:?}", c.low(3, &[]));
    println!("{:?}", c.low(0, &[0, 1]));
    println!("{:?}", from(&mut c, 7, Some(1)));
    let mut v: Vec<Param> = vec![];
    for p in params(&mut c, &[0, 1, 2, 7]) {
        v.push(p)
    }
    for p in &v {
        println!("{:?} {}", p.pat, p.ty)
    }
    let w: Vec<Param> = params(&mut c, &[0, 1, 2, 7]).collect();
    println!("{}", w.len());
}
