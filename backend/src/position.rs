//! Sort keys for sibling pages.
//!
//! A position is a fixed-width (12 digit) base36 number, zero padded. Fixed
//! width means SQLite's default BINARY collation orders keys numerically, so a
//! reorder or insert writes exactly one row instead of renumbering the list.
//! When two neighbours are adjacent (no integer left between them), the caller
//! resequences that sibling list; with 36^12 slots that is effectively never.

const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
const WIDTH: usize = 12;
const MAX: i128 = 36_i128.pow(WIDTH as u32) - 1;

pub fn encode(mut n: i128) -> String {
    debug_assert!((0..=MAX).contains(&n));
    let mut out = vec![b'0'; WIDTH];
    for slot in out.iter_mut().rev() {
        *slot = DIGITS[(n % 36) as usize];
        n /= 36;
    }
    String::from_utf8(out).expect("base36 is ascii")
}

fn decode(s: &str) -> Option<i128> {
    if s.len() != WIDTH {
        return None;
    }
    let mut n: i128 = 0;
    for b in s.bytes() {
        let d = DIGITS.iter().position(|c| *c == b)? as i128;
        n = n * 36 + d;
    }
    Some(n)
}

/// Middle of the sibling list, used for the first page and its first child.
pub fn first() -> String {
    encode(MAX / 2)
}

/// A key strictly between `prev` and `next`. `None` means the two neighbours are
/// adjacent, so the caller has to resequence the sibling list.
pub fn between(prev: Option<&str>, next: Option<&str>) -> Option<String> {
    let low = match prev {
        Some(p) => decode(p)?,
        None => -1,
    };
    let high = match next {
        Some(n) => decode(n)?,
        None => MAX + 1,
    };
    if high - low < 2 {
        return None;
    }
    Some(encode(low + (high - low) / 2))
}

/// Evenly spread `count` keys over the whole range (the rare resequence path).
pub fn spaced(count: usize) -> Vec<String> {
    if count == 0 {
        return Vec::new();
    }
    let step = MAX / (count as i128 + 1);
    (1..=count).map(|i| encode(step * i as i128)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_sort_lexicographically_like_they_should() {
        let mut keys = vec![first()];
        let mut last = keys[0].clone();
        for _ in 0..50 {
            last = between(Some(&last), None).unwrap();
            keys.push(last.clone());
        }
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted, "append-only keys must stay ordered");
        assert_eq!(keys.len(), 51);
    }

    #[test]
    fn between_handles_prefixes() {
        let a = "a00000000000";
        let b = "b00000000000";
        let m = between(Some(a), Some(b)).unwrap();
        assert!(a < m.as_str() && m.as_str() < b, "{m}");

        let n = between(None, Some("100000000000")).unwrap();
        assert!(n.as_str() < "100000000000");

        let p = between(Some("z00000000000"), None).unwrap();
        assert!(p.as_str() > "z00000000000");
    }

    #[test]
    fn adjacent_keys_ask_for_resequencing() {
        assert_eq!(between(Some("100000000000"), Some("100000000001")), None);
        assert_eq!(between(Some("000000000000"), Some("000000000001")), None);
    }

    #[test]
    fn spaced_keys_stay_ordered() {
        let keys = spaced(10);
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted);
        assert_eq!(keys.len(), 10);
    }
}
