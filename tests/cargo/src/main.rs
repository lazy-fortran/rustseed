fn main() {
    println!("{} {} {}", env!("CARGO_PKG_VERSION"), env!("WRITTEN"), part::call("seed"));
}
