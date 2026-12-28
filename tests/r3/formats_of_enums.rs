#![allow(dead_code)]
use std::num::NonZero;
use std::sync::Arc;
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ix(u32);
fn ix(i: u32) -> Ix {
    Ix(i)
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hir {
    owner: Ix,
    local: Ix,
}
#[derive(Clone, Copy, Debug, PartialEq)]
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
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ty<'t>(&'t u64);
#[derive(Clone, Copy, Debug, PartialEq)]
struct Args<'t>(&'t [u8; 3]);
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bor {
    Borrow(Mu),
    Box,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Val<'t> {
    ty: Ty<'t>,
    val: &'t u32,
}
#[derive(Clone, Debug, PartialEq)]
struct FP<'t> {
    field: Ix,
    pattern: Pat<'t>,
}
#[derive(Clone, Debug, PartialEq)]
struct Pat<'t> {
    ty: Ty<'t>,
    span: u64,
    extra: Option<Box<String>>,
    kind: K<'t>,
}
#[derive(Clone, Debug, PartialEq)]
enum K<'t> {
    Missing,
    Wild,
    Binding {
        name: Ix,
        mode: Mode,
        var: Var,
        ty: Ty<'t>,
        sub: Option<Box<Pat<'t>>>,
        primary: bool,
        short: bool,
    },
    Variant {
        adt: Ty<'t>,
        args: Args<'t>,
        index: Ix,
        subs: Vec<FP<'t>>,
    },
    Leaf {
        subs: Vec<FP<'t>>,
    },
    Deref {
        pin: Pin,
        sub: Box<Pat<'t>>,
    },
    DerefP {
        sub: Box<Pat<'t>>,
        borrow: Bor,
    },
    Constant {
        value: Val<'t>,
    },
    Range(Arc<(u8, Ty<'t>)>),
    Slice {
        prefix: Box<[Pat<'t>]>,
        slice: Option<Box<Pat<'t>>>,
        suffix: Box<[Pat<'t>]>,
    },
    Array {
        prefix: Box<[Pat<'t>]>,
        slice: Option<Box<Pat<'t>>>,
        suffix: Box<[Pat<'t>]>,
    },
    Or {
        pats: Box<[Pat<'t>]>,
    },
    Guard {
        sub: Box<Pat<'t>>,
        cond: Ix,
    },
    Never,
    Error(()),
}
static N: u64 = 77;
static A: [u8; 3] = [1, 2, 3];
static V: u32 = 9;
fn p(kind: K<'static>) -> Pat<'static> {
    Pat {
        ty: Ty(&N),
        span: 0xabcdef,
        extra: None,
        kind,
    }
}
fn all() -> Vec<K<'static>> {
    let t = Ty(&N);
    vec![
        K::Missing,
        K::Wild,
        K::Binding {
            name: ix(5),
            mode: Mode(ByRef::No, Mu::Not),
            var: Var(Hir {
                owner: ix(1),
                local: ix(2),
            }),
            ty: t,
            sub: None,
            primary: true,
            short: false,
        },
        K::Binding {
            name: ix(6),
            mode: Mode(ByRef::Yes(Pin::Not, Mu::Mut), Mu::Mut),
            var: Var(Hir {
                owner: ix(3),
                local: ix(4),
            }),
            ty: t,
            sub: Some(Box::new(p(K::Wild))),
            primary: false,
            short: true,
        },
        K::Variant {
            adt: t,
            args: Args(&A),
            index: ix(0),
            subs: vec![],
        },
        K::Variant {
            adt: t,
            args: Args(&A),
            index: ix(1),
            subs: vec![FP {
                field: ix(0),
                pattern: p(K::Never),
            }],
        },
        K::Leaf { subs: vec![] },
        K::Leaf {
            subs: vec![FP {
                field: ix(2),
                pattern: p(K::Missing),
            }],
        },
        K::Deref {
            pin: Pin::Pinned,
            sub: Box::new(p(K::Wild)),
        },
        K::DerefP {
            sub: Box::new(p(K::Wild)),
            borrow: Bor::Box,
        },
        K::DerefP {
            sub: Box::new(p(K::Wild)),
            borrow: Bor::Borrow(Mu::Mut),
        },
        K::Constant {
            value: Val { ty: t, val: &V },
        },
        K::Range(Arc::new((3, t))),
        K::Slice {
            prefix: Box::new([]),
            slice: None,
            suffix: Box::new([p(K::Wild)]),
        },
        K::Array {
            prefix: Box::new([p(K::Never)]),
            slice: Some(Box::new(p(K::Wild))),
            suffix: Box::new([]),
        },
        K::Or {
            pats: Box::new([p(K::Wild), p(K::Missing)]),
        },
        K::Guard {
            sub: Box::new(p(K::Wild)),
            cond: ix(9),
        },
        K::Never,
        K::Error(()),
    ]
}
fn vars<'a>(p: &'a Pat<'static>, f: &mut impl FnMut(&'a Pat<'static>, Var)) {
    match &p.kind {
        K::Binding { var, sub, .. } => {
            f(p, *var);
            if let Some(s) = sub {
                vars(s, f)
            }
        }
        K::Variant { subs, .. } | K::Leaf { subs } => {
            for s in subs {
                vars(&s.pattern, f)
            }
        }
        K::Or { pats } => {
            for s in pats {
                vars(s, f)
            }
        }
        _ => {}
    }
}
fn main() {
    println!("{} {} {}", size_of::<K>(), size_of::<Pat>(), size_of::<Option<K>>());
    let a = all();
    for k in &a {
        println!("{k:?}");
    }
    let b = a.clone();
    println!("{}", a == b);
    let o: Vec<Option<K>> = a.iter().cloned().map(Some).chain([None]).collect();
    println!("{:?}", o.iter().map(|x| x.is_some()).collect::<Vec<_>>());
    let q = p(K::Or {
        pats: a.into_iter().map(p).collect(),
    });
    let mut n = 0;
    vars(&q, &mut |p, v| {
        n += 1;
        println!("{v:?} {}", p.span)
    });
    println!("{n}");
    let r: Result<Pat, u32> = Ok(q);
    println!("{}", r.is_ok());
    let e: Result<Pat, u32> = Err(4);
    println!("{:?}", e);
    let NZ = NonZero::new(4u8);
    println!("{NZ:?}");
}
