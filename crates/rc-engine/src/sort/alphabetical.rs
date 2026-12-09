//! Letter-first alphabetical sorting with Turkish case pairs and alphabetic positions.
//! NFC keeps composed and decomposed macOS filenames in the same alphabetic position.

use std::{cmp::Ordering, iter::Peekable};

use unicode_normalization::UnicodeNormalization;

pub(super) fn compare(a: &str, b: &str, numbers: bool) -> Ordering {
    let (mut a, mut b) = (a.nfc().peekable(), b.nfc().peekable());
    let mut case_order = Ordering::Equal;
    loop {
        let (Some(&x), Some(&y)) = (a.peek(), b.peek()) else {
            return a
                .peek()
                .is_none()
                .cmp(&b.peek().is_none())
                .reverse()
                .then(case_order);
        };
        if numbers && x.is_ascii_digit() && y.is_ascii_digit() {
            let (x_len, x_digits) = digits(&mut a);
            let (y_len, y_digits) = digits(&mut b);
            let order = x_len
                .cmp(&y_len)
                .then_with(|| x_digits.take(x_len).cmp(y_digits.take(y_len)));
            if order != Ordering::Equal {
                return order;
            }
        } else {
            let order = rank(x).cmp(&rank(y));
            if order != Ordering::Equal {
                return order;
            }
            // Case breaks ties only after the complete alphabetic/numeric comparison.
            // Track it alongside the aligned characters so leading zeros do not shift it.
            case_order = case_order.then_with(|| y.is_uppercase().cmp(&x.is_uppercase()));
            a.next();
            b.next();
        }
    }
}

/// Consume a digit run, returning its significant length and a cursor at its first digit.
fn digits<I: Iterator<Item = char> + Clone>(text: &mut Peekable<I>) -> (usize, Peekable<I>) {
    while text.peek() == Some(&'0') {
        text.next();
    }
    let start = text.clone();
    let mut len = 0;
    while text.peek().is_some_and(char::is_ascii_digit) {
        text.next();
        len += 1;
    }
    (len, start)
}

/// Compare letter identity before case, with Turkish I/dotless-i and dotted-I/i pairs.
/// Other letters use Unicode lowercase mappings; punctuation retains its code-point order.
fn rank(c: char) -> u32 {
    let c = match c {
        'I' => '\u{131}',
        '\u{130}' => 'i',
        _ => c.to_lowercase().next().unwrap_or(c),
    };
    let (base, offset) = match c {
        '\u{E7}' => ('c', 1),
        '\u{11F}' => ('g', 1),
        '\u{131}' => ('h', 1),
        '\u{F6}' => ('o', 1),
        '\u{15F}' => ('s', 1),
        '\u{FC}' => ('u', 1),
        _ => (c, 0),
    };
    u32::from(base) * 2 + offset
}
