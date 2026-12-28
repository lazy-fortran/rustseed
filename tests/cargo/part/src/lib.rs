pub fn call(name: &str) -> String {
    if cfg!(feature = "loud") { name.to_uppercase() } else { name.into() }
}
#[test]
fn is_loud() {
    assert_eq!(call("a"), if cfg!(feature = "loud") { "A" } else { "a" });
}
