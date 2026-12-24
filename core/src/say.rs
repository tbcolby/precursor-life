//! Numbers in words and figures.

/// With commas: 1,103.
pub fn commas(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// In a few letters: 1,103 or 12.5 million.
pub fn short(n: u64) -> String {
    const NAMES: [(u64, &str); 5] = [
        (1_000_000_000_000_000_000, "quintillion"),
        (1_000_000_000_000_000, "quadrillion"),
        (1_000_000_000_000, "trillion"),
        (1_000_000_000, "billion"),
        (1_000_000, "million"),
    ];
    match NAMES.iter().find(|(m, _)| n >= *m) {
        None => commas(n),
        Some((m, name)) => {
            let tenths = (n / (m / 10)) as u32;
            match (tenths / 10, tenths % 10) {
                (a, _) if a >= 100 => format!("{a} {name}"),
                (a, 0) => format!("{a} {name}"),
                (a, b) => format!("{a}.{b} {name}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        assert_eq!(["0", "999", "1,000", "1,234,567"].map(String::from), [0, 999, 1000, 1_234_567].map(commas));
        let long = [999_999, 1_000_000, 1_260_000, 123_456_789, 5_000_000_000, u64::MAX].map(short);
        assert_eq!(long, ["999,999", "1 million", "1.2 million", "123 million", "5 billion", "18.4 quintillion"]);
    }
}
