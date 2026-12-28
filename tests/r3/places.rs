#![feature(rustc_attrs)]
#![allow(internal_features, dead_code)]
use std::collections::HashMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Ix(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Hir {
    owner: Ix,
    local: Ix,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Var(Hir);
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mu {
    Not,
    Mut,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pin {
    Not,
    Pinned,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum ByRef {
    Yes(Pin, Mu),
    No,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mode(ByRef, Mu);
#[derive(Clone, Copy, Debug)]
struct Span {
    a: u32,
    b: u16,
    c: u16,
}
#[derive(Clone, Copy, Debug)]
struct Info {
    span: Span,
    scope: Ix,
}
#[derive(Debug, Clone, Copy)]
enum Loc {
    One(Ix),
    Guard { a: Ix, b: Ix },
}
#[derive(Clone, Copy)]
struct Has(bool);
enum K {
    Wild,
    Bind {
        name: Ix,
        mode: Mode,
        var: Var,
        ty: &'static str,
        sub: Option<Box<Pat>>,
        prim: bool,
    },
    D(Box<Pat>),
    T(Vec<Pat>),
}
struct Pat {
    ty: &'static str,
    span: Span,
    kind: K,
}
enum N<'a> {
    None,
    Deref { p: &'a N<'a> },
}
impl<'a> N<'a> {
    fn deref(&'a self) -> N<'a> {
        N::Deref { p: self }
    }
    fn n(&self) -> u32 {
        match self {
            N::None => 0,
            N::Deref { p } => 1 + p.n(),
        }
    }
}
#[derive(Clone, Debug)]
struct Pl {
    l: Ix,
    p: &'static [u8],
}
struct B {
    scope: Ix,
    vars: HashMap<Var, Loc>,
    n: u32,
}
impl B {
    fn new_scope(&mut self) -> Ix {
        self.n += 1;
        Ix(self.n)
    }
    fn set(&mut self, h: Hir, _o: Ix, _s: Span) {
        self.scope = Ix(h.local.0 + 100)
    }
    fn decl(
        &mut self,
        info: Info,
        vis: Ix,
        name: Ix,
        mode: Mode,
        var: Var,
        ty: &'static str,
        u: Option<Box<u32>>,
        g: Has,
        m: Option<(Option<Pl>, Span)>,
        sp: Span,
    ) {
        println!("{info:?} {vis:?} {name:?} {mode:?} {var:?} {ty} {u:?} {} {m:?} {sp:?}", g.0);
        let l = if g.0 { Loc::Guard { a: name, b: vis } } else { Loc::One(vis) };
        self.vars.insert(var, l);
    }
    fn visit(&mut self, p: &Pat, u: &N<'_>, f: &mut impl FnMut(&mut Self, Ix, Mode, Var, Span, &'static str, &N<'_>)) {
        let sub = |this: &mut Self, p, u: &_, f: &mut _| this.visit(p, u, f);
        match p.kind {
            K::Bind {
                name,
                mode,
                var,
                ty,
                sub: ref s,
                prim,
                ..
            } => {
                if prim {
                    f(self, name, mode, var, p.span, ty, u);
                }
                if let Some(s) = s.as_ref() {
                    sub(self, s, u, f)
                }
            }
            K::Wild => {}
            K::D(ref s) => sub(self, s, &u.deref(), f),
            K::T(ref v) => {
                for s in v {
                    sub(self, s, u, f)
                }
            }
        }
    }
    fn all(&mut self, mut vis: Option<Ix>, p: &Pat, g: Option<u32>, m: Option<(Option<&Pl>, Span)>) -> Option<Ix> {
        self.visit(p, &N::None, &mut |this, name, mode, var, span, ty, u| {
            let saved = this.scope;
            this.set(var.0, saved, span);
            let v = *vis.get_or_insert_with(|| this.new_scope());
            let info = Info { span, scope: this.scope };
            let t = if u.n() > 0 { Some(Box::new(u.n())) } else { None };
            this.decl(
                info,
                v,
                name,
                mode,
                var,
                ty,
                t,
                Has(g.is_some()),
                m.map(|(x, y)| (x.cloned(), y)),
                p.span,
            );
            this.scope = saved;
        });
        vis
    }
    fn look(&self, v: Var) -> Loc {
        self.vars[&v]
    }
}
fn main() {
    let sp = Span { a: 7, b: 8, c: 9 };
    let var = |i| {
        Var(Hir {
            owner: Ix(0),
            local: Ix(i),
        })
    };
    let b = |i, s| Pat {
        ty: "t",
        span: sp,
        kind: K::Bind {
            name: Ix(i + 50),
            mode: Mode(ByRef::Yes(Pin::Not, Mu::Mut), Mu::Not),
            var: var(i),
            ty: "u",
            sub: s,
            prim: true,
        },
    };
    let p = Pat {
        ty: "a",
        span: sp,
        kind: K::T(vec![
            b(3, None),
            Pat {
                ty: "b",
                span: sp,
                kind: K::D(Box::new(b(4, Some(Box::new(b(5, None)))))),
            },
            Pat {
                ty: "w",
                span: sp,
                kind: K::Wild,
            },
        ]),
    };
    let mut x = B {
        scope: Ix(1),
        vars: HashMap::new(),
        n: 20,
    };
    let pl = Pl { l: Ix(6), p: &[1, 2] };
    println!("{:?}", x.all(None, &p, None, Some((Some(&pl), sp))));
    for i in 3..6 {
        println!("{:?}", x.look(var(i)));
    }
    println!("{:?}", x.all(Some(Ix(2)), &p, Some(1), None));
    for i in 3..6 {
        println!("{:?}", x.look(var(i)));
    }
}
