trait Read: Sized {
    fn read(k: usize) -> Result<Self, String>;
}
impl Read for u8 {
    fn read(k: usize) -> Result<u8, String> {
        Ok(k as u8)
    }
}
impl Read for () {
    fn read(_: usize) -> Result<(), String> {
        Ok(())
    }
}
fn get<T: Read>(k: usize) -> Result<T, String> {
    T::read(k)
}
fn eight(k: usize) -> Result<u8, String> {
    Ok(k as u8 + 1)
}
fn both(k: usize) -> Result<Option<u8>, String> {
    let a = if k == 1 { eight(k)? } else { get(k)? };
    let b = if k == 7 { return Ok(None) } else { get(k)? };
    let c: u8 = b;
    Ok(Some(a + c))
}
fn largest(list: &[u16]) -> u16 {
    let mut most = 0; // which kind of number it is, only the next use tells
    for &n in list {
        most = most.max(n);
    }
    most
}
fn main() {
    println!("{}", largest(&[3, 900, 41]));
    println!("{:?} {:?} {:?}", both(1), both(2), both(7));
}
