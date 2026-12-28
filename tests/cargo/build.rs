fn main() {
    println!("cargo::rustc-env=WRITTEN={}", std::env::var("PROFILE").unwrap());
}
