//! The smallest project slimfit measures: one function, one test.

pub fn twice(n: u32) -> u32 {
    n * 2
}

#[cfg(test)]
mod tests {
    #[test]
    fn twice_doubles() {
        assert_eq!(super::twice(2), 4);
    }
}
