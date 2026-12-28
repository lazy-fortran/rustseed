use counted::Counted;

#[derive(Counted)]
struct Three {
    _a: u8,
    _b: Vec<(u8, char)>,
    _c: Option<fn(usize) -> usize>,
}
#[derive(Counted)]
struct Two {
    _a: u8,
    #[skipped]
    _b: u8,
    _c: &'static str,
}

fn main() {
    println!("{} {} {} {}", Three::FIELDS, Three::USE, Two::FIELDS, Two::USE);
}
