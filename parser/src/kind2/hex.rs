//! Hexadecimal numbers, as Kind 2 reads them: `0x1F` is an integer, `0x1.8`
//! and `0x1p4` are reals, with a binary exponent after `p`. The AST holds
//! numbers in decimal digits, so they are converted here, exactly: a
//! hexadecimal fraction always has a finite decimal expansion.

/// The largest binary exponent accepted. A larger one would make a number
/// of thousands of digits.
pub(super) const MAX_EXPONENT: u32 = 10_000;

/// The decimal digits of `text` if it is a hexadecimal number, `text`
/// itself otherwise. `None` if its exponent is beyond [`MAX_EXPONENT`].
pub(super) fn decimal(text: &str) -> Option<String> {
    let Some(hex) = text.strip_prefix("0x") else {
        return Some(text.to_owned());
    };
    let (mantissa, exponent) = match hex.split_once('p') {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i64>().ok()?),
        None => (hex, 0),
    };
    let real = mantissa.contains('.') || hex.contains('p');
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));

    let mut number = Big::zero();
    for digit in whole.chars().chain(fraction.chars()) {
        number.mul_add(
            16,
            digit
                .to_digit(16)
                .expect("the lexer allows hex digits only"),
        );
    }
    if !real {
        return Some(number.to_string());
    }
    // The value is number * 2^exponent.
    let exponent = exponent - 4 * fraction.len() as i64;
    if exponent.unsigned_abs() > u64::from(MAX_EXPONENT) {
        return None;
    }
    if exponent >= 0 {
        for _ in 0..exponent {
            number.mul_add(2, 0);
        }
        return Some(format!("{number}.0"));
    }
    // number / 2^k = number * 5^k / 10^k.
    let places = exponent.unsigned_abs() as usize;
    for _ in 0..places {
        number.mul_add(5, 0);
    }
    let digits = format!("{number:0>width$}", width = places + 1);
    let (whole, fraction) = digits.split_at(digits.len() - places);
    let fraction = match fraction.trim_end_matches('0') {
        "" => "0",
        fraction => fraction,
    };
    Some(format!("{whole}.{fraction}"))
}

/// A natural number in base 10^9, least significant limb first.
struct Big(Vec<u32>);

const BASE: u64 = 1_000_000_000;

impl Big {
    fn zero() -> Self {
        Big(vec![0])
    }

    /// self = self * factor + addend.
    fn mul_add(&mut self, factor: u32, addend: u32) {
        let mut carry = u64::from(addend);
        for limb in &mut self.0 {
            let value = u64::from(*limb) * u64::from(factor) + carry;
            *limb = (value % BASE) as u32;
            carry = value / BASE;
        }
        while carry > 0 {
            self.0.push((carry % BASE) as u32);
            carry /= BASE;
        }
    }
}

impl std::fmt::Display for Big {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut limbs = self.0.iter().rev().skip_while(|limb| **limb == 0);
        let text = match limbs.next() {
            None => "0".to_owned(),
            Some(first) => {
                let rest: String = limbs.map(|limb| format!("{limb:09}")).collect();
                format!("{first}{rest}")
            }
        };
        f.pad_integral(true, "", &text)
    }
}

#[cfg(test)]
mod tests {
    use super::decimal;

    #[test]
    fn hexadecimal_numbers_become_exact_decimals() {
        let cases = [
            ("31", "31"),
            ("1.5e3", "1.5e3"),
            ("0x1F", "31"),
            ("0x00ff", "255"),
            ("0x0", "0"),
            ("0xFFFFFFFFFFFFFFFFFF", "4722366482869645213695"),
            ("0x1.8", "1.5"),
            ("0x.8", "0.5"),
            ("0x1.", "1.0"),
            ("0xA.8", "10.5"),
            ("0x0.1", "0.0625"),
            ("0x1p4", "16.0"),
            ("0x1.8p1", "3.0"),
            ("0x1.8p-1", "0.75"),
            ("0x1.8p+1", "3.0"),
            ("0x1p-3", "0.125"),
            (
                "0x1.00000000000001",
                "1.00000000000000001387778780781445675529539585113525390625",
            ),
        ];
        for (text, expected) in cases {
            assert_eq!(decimal(text).as_deref(), Some(expected), "{text}");
        }
        assert_eq!(decimal("0x1p10001"), None);
    }
}
