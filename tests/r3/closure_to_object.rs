struct D {
    a: Vec<u8>,
}
struct E1;
struct E2;
impl From<E1> for E2 {
    fn from(_: E1) -> E2 {
        E2
    }
}
type R<T> = Result<T, E2>;
fn make(
    k: usize,
) -> (
    Box<dyn FnOnce(&D, Option<&dyn Fn() -> R<String>>) -> R<Option<Vec<usize>>> + Send>,
    bool,
) {
    if k == 7 {
        return (Box::new(move |_: &D, _: Option<&dyn Fn() -> R<String>>| Ok(Some(vec![k]))), true);
    }
    let c = move |d: &D, p: Option<&dyn Fn() -> R<String>>| {
        if d.a.is_empty() {
            match p {
                Some(f) => {
                    let s = f()?;
                    return Ok(Some(vec![s.len()]));
                }
                None => return Ok(None),
            }
        }
        Ok(Some(vec![k, 2]))
    };
    let r: Box<dyn FnOnce(&D, Option<&dyn Fn() -> R<String>>) -> R<Option<Vec<usize>>> + Send> = Box::new(c);
    (r, false)
}
fn main() {
    let (f, b) = make(4);
    let g = || -> R<String> { Ok("abc".to_string()) };
    println!("{:?} {}", f(&D { a: vec![] }, Some(&g)).ok(), b);
}
