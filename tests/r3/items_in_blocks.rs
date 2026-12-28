// Items of a block belong to all of it, also to blocks before them, and hide variables only inside of their function
fn main() {
    fn before() -> usize {
        1
    }
    let a = 10;
    let b = a + before();
    println!("{} {} {}", b, name(3), outer(3));
    fn name(k: usize) -> usize {
        let name = k + 1;
        let other = name * 2;
        {
            fn other() -> usize {
                7
            }
            other() + name
        }
    }
}

fn outer(k: usize) -> usize {
    let list = [1, 5].iter().map(|x| {
        use std::cmp::max;
        join(max(*x, k))
    });
    return list.sum();

    #[cfg(unix)]
    fn join(k: usize) -> usize {
        k
    }
    #[cfg(windows)]
    fn join(k: usize) -> usize {
        k + 1
    }
}
