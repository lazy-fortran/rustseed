fn n(x: &[i32]) -> usize {
    x.len()
}
fn main() {
    let v = vec![
        1,
        #[cfg(target_os = "windows")]
        2,
        #[cfg(unix)]
        3,
        4,
    ];
    let w = vec![
        #[cfg(target_os = "windows")]
        2,
        #[cfg(not(unix))]
        3,
    ];
    let a: [i32; 2] = [
        #[cfg(unix)]
        7,
        #[cfg(windows)]
        8,
        9,
    ];
    println!("{v:?} {} {a:?}", n(&w));
}
