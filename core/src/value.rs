//! The values that a simulation computes with.
//!
//! `int` is unbounded and `real` is an exact rational, so the interpreter
//! agrees with the solver: there is no overflow and no rounding.

use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::types::Type;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(BigInt),
    Real(BigRational),
    /// A value of an enumeration, by name.
    Enum(String),
    Tuple(Vec<Value>),
    /// No value: `pre` in the first step, or anything computed from it.
    Nil,
}

impl Value {
    pub fn int(value: i64) -> Value {
        Value::Int(BigInt::from(value))
    }

    /// Whether this is a value of type `ty`. `Nil`, no value, is none.
    pub fn fits(&self, ty: &Type) -> bool {
        match (self, ty) {
            (Value::Bool(_), Type::Bool)
            | (Value::Int(_), Type::Int)
            | (Value::Real(_), Type::Real) => true,
            (Value::Enum(name), Type::Enum(ty)) => ty.variants.contains(name),
            (Value::Tuple(values), Type::Tuple(types)) => {
                values.len() == types.len()
                    && values.iter().zip(types).all(|(value, ty)| value.fits(ty))
            }
            _ => false,
        }
    }

    /// Reads a value of type `ty` as it is written in a trace: `true`, `-3`,
    /// `1.5`, `1/3` for a real that has no finite decimal form, or the name of
    /// an enumeration value.
    pub fn parse(text: &str, ty: &Type) -> Result<Value, String> {
        let text = text.trim();
        let invalid = || format!("`{text}` is not a value of type `{ty}`");
        match ty {
            Type::Bool => match text {
                "true" | "1" => Ok(Value::Bool(true)),
                "false" | "0" => Ok(Value::Bool(false)),
                _ => Err(invalid()),
            },
            Type::Int => text.parse().map(Value::Int).map_err(|_| invalid()),
            Type::Real => parse_real(text).map(Value::Real).ok_or_else(invalid),
            Type::Enum(enumeration) => enumeration
                .variants
                .iter()
                .find(|variant| *variant == text)
                .map(|variant| Value::Enum(variant.clone()))
                .ok_or_else(|| {
                    format!(
                        "{}; its values are {}",
                        invalid(),
                        enumeration.variants.join(", ")
                    )
                }),
            Type::Abstract(_) | Type::Tuple(_) | Type::Error => Err(format!(
                "a value of type `{ty}` cannot be written in a trace"
            )),
        }
    }
}

/// `1.5`, `.5`, `1.e3`, `2.5E-3`, `-7`, or a fraction `1/3`.
pub(crate) fn parse_real(text: &str) -> Option<BigRational> {
    if let Some((numerator, denominator)) = text.split_once('/') {
        let denominator: BigInt = denominator.trim().parse().ok()?;
        if denominator.is_zero() {
            return None;
        }
        return Some(BigRational::new(
            numerator.trim().parse().ok()?,
            denominator,
        ));
    }
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(at) => (&text[..at], text[at + 1..].parse::<i32>().ok()?),
        None => (text, 0),
    };
    let (negative, mantissa) = match mantissa.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, mantissa),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    if !whole
        .chars()
        .chain(fraction.chars())
        .all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let digits: BigInt = format!("{whole}{fraction}").parse().ok()?;
    let ten = BigInt::from(10);
    let scale = exponent - i32::try_from(fraction.len()).ok()?;
    let power = num_traits::pow(ten, scale.unsigned_abs() as usize);
    let value = if scale >= 0 {
        BigRational::from_integer(digits * power)
    } else {
        BigRational::new(digits, power)
    };
    Some(if negative { -value } else { value })
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Bool(value) => write!(f, "{value}"),
            Value::Int(value) => write!(f, "{value}"),
            Value::Real(value) => f.write_str(&format_real(value)),
            Value::Enum(name) => f.write_str(name),
            Value::Tuple(elements) => {
                f.write_str("(")?;
                for (index, element) in elements.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{element}")?;
                }
                f.write_str(")")
            }
            Value::Nil => f.write_str("_"),
        }
    }
}

/// A decimal such as `-0.125` where one exists, a fraction such as `1/3`
/// otherwise. Always with a `.` or a `/`, so that a real never reads as an
/// `int`.
fn format_real(value: &BigRational) -> String {
    let (two, five, ten) = (BigInt::from(2), BigInt::from(5), BigInt::from(10));
    let mut rest = value.denom().clone();
    let (mut twos, mut fives) = (0usize, 0usize);
    while (&rest % &two).is_zero() {
        rest /= &two;
        twos += 1;
    }
    while (&rest % &five).is_zero() {
        rest /= &five;
        fives += 1;
    }
    if !rest.is_one() {
        return format!("{}/{}", value.numer(), value.denom());
    }

    let places = twos.max(fives).max(1);
    let scaled = (value * BigRational::from_integer(num_traits::pow(ten, places))).to_integer();
    let digits = scaled.abs().to_string();
    let digits = format!("{digits:0>width$}", width = places + 1);
    let (whole, fraction) = digits.split_at(digits.len() - places);
    let sign = if scaled.is_negative() { "-" } else { "" };
    format!("{sign}{whole}.{fraction}")
}
