//! The values that a simulation computes with.
//!
//! `int` is unbounded and `real` is an exact rational, so the interpreter
//! agrees with the solver: there is no overflow and no rounding.

use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::types::{MachineType, Size, Type};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(BigInt),
    Real(BigRational),
    /// A value of an enumeration, by name.
    Enum(String),
    /// A machine integer: its type, and its value as a number, in range.
    Machine(MachineType, BigInt),
    /// The elements of an array, from index 0.
    Array(Vec<Value>),
    /// The fields of a record, in declaration order.
    Record(Vec<(String, Value)>),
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
            | (Value::Int(_), Type::Int | Type::Subrange(_))
            | (Value::Real(_), Type::Real) => true,
            (Value::Enum(name), Type::Enum(ty)) => ty.variants.contains(name),
            (Value::Machine(machine, _), Type::Machine(ty)) => machine == ty,
            (Value::Record(values), Type::Record(record)) => {
                values.len() == record.fields.len()
                    && values
                        .iter()
                        .zip(&record.fields)
                        .all(|((name, value), (field, ty))| name == field && value.fits(ty))
            }
            (Value::Array(values), Type::Array(element, size)) => {
                let length = match size {
                    Size::Known(size) => usize::try_from(*size).ok() == Some(values.len()),
                    Size::Symbolic(..) => true,
                };
                length && values.iter().all(|value| value.fits(element))
            }
            (Value::Tuple(values), Type::Tuple(types)) => {
                values.len() == types.len()
                    && values.iter().zip(types).all(|(value, ty)| value.fits(ty))
            }
            _ => false,
        }
    }

    /// This value read as a value of type `ty`: a machine integer that a
    /// solver gave as bits takes the sign of its type. Other values stay.
    pub fn as_type(self, ty: &Type) -> Value {
        match (self, ty) {
            (Value::Machine(_, value), Type::Machine(machine)) => {
                Value::Machine(*machine, wrap(*machine, &value))
            }
            (value, _) => value,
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
            // A value outside a subrange is read; the run reports it.
            Type::Int | Type::Subrange(_) => text.parse().map(Value::Int).map_err(|_| invalid()),
            Type::Real => parse_real(text).map(Value::Real).ok_or_else(invalid),
            Type::Array(element, size) => {
                let inner = text
                    .strip_prefix('[')
                    .and_then(|rest| rest.strip_suffix(']'))
                    .ok_or_else(|| format!("{}; an array is written `[1, 2, 3]`", invalid()))?;
                let values = if inner.trim().is_empty() {
                    Vec::new()
                } else {
                    split_top_level(inner)
                        .iter()
                        .map(|part| Value::parse(part, element))
                        .collect::<Result<Vec<_>, _>>()?
                };
                if let Size::Known(size) = size
                    && usize::try_from(*size).ok() != Some(values.len())
                {
                    return Err(format!(
                        "{}: it has {} elements, and `{ty}` has {size}",
                        invalid(),
                        values.len()
                    ));
                }
                Ok(Value::Array(values))
            }
            // `(1, true)`, or as in the program, `'(1, true)`.
            Type::Record(tuple) if tuple.tuple => {
                let inner = text
                    .strip_prefix('\'')
                    .unwrap_or(text)
                    .strip_prefix('(')
                    .and_then(|rest| rest.strip_suffix(')'))
                    .ok_or_else(|| format!("{}; a tuple is written `(1, true)`", invalid()))?;
                let parts = split_top_level(inner);
                if parts.len() != tuple.fields.len() {
                    return Err(format!(
                        "{}: it has {} elements, and `{ty}` has {}",
                        invalid(),
                        parts.len(),
                        tuple.fields.len()
                    ));
                }
                let mut fields = Vec::new();
                for (part, (field, ty)) in parts.iter().zip(&tuple.fields) {
                    fields.push((field.clone(), Value::parse(part, ty)?));
                }
                Ok(Value::Record(fields))
            }
            Type::Record(record) => {
                let inner = text
                    .strip_prefix('{')
                    .and_then(|rest| rest.strip_suffix('}'))
                    .ok_or_else(|| {
                        format!("{}; a record is written `{{x = 1; y = true}}`", invalid())
                    })?;
                let mut given: Vec<(String, Value)> = Vec::new();
                for part in split_top_level_by(inner, ';') {
                    if part.is_empty() {
                        continue;
                    }
                    let (name, value) = part
                        .split_once('=')
                        .ok_or_else(|| format!("{}: `{part}` is not `field = value`", invalid()))?;
                    let name = name.trim();
                    let ty = record
                        .field(name)
                        .ok_or_else(|| format!("{}: `{ty}` has no field `{name}`", invalid()))?;
                    given.push((name.to_owned(), Value::parse(value, ty)?));
                }
                // In declaration order, every field once.
                let mut fields = Vec::new();
                for (field, _) in &record.fields {
                    let value = given
                        .iter()
                        .find(|(name, _)| name == field)
                        .map(|(_, value)| value.clone())
                        .ok_or_else(|| format!("{}: no value for field `{field}`", invalid()))?;
                    fields.push((field.clone(), value));
                }
                Ok(Value::Record(fields))
            }
            Type::Machine(machine) => {
                let value: BigInt = text.parse().map_err(|_| invalid())?;
                let (low, high) = range(*machine);
                if value < low || value > high {
                    return Err(format!("{}; its values are {low} to {high}", invalid()));
                }
                Ok(Value::Machine(*machine, value))
            }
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

/// `text` cut at its commas, except those inside brackets and braces:
/// `1, [2, 3]` is `1` and `[2, 3]`.
pub(crate) fn split_top_level(text: &str) -> Vec<String> {
    split_top_level_by(text, ',')
}

/// `text` cut at `separator` outside brackets and braces.
pub(crate) fn split_top_level_by(text: &str, separator: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut depth = 0usize;
    for c in text.chars() {
        match c {
            '[' | '{' | '(' => depth += 1,
            ']' | '}' | ')' => depth = depth.saturating_sub(1),
            c if c == separator && depth == 0 => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        parts.last_mut().expect("never empty").push(c);
    }
    parts.iter().map(|part| part.trim().to_owned()).collect()
}

/// The smallest and the largest value of a machine integer type.
pub fn range(machine: MachineType) -> (BigInt, BigInt) {
    let size = BigInt::one() << machine.bits;
    if machine.signed {
        let half = &size >> 1u32;
        (-&half, half - 1)
    } else {
        (BigInt::zero(), size - 1)
    }
}

/// `value` wrapped around into the range of `machine`, as two's complement
/// arithmetic does: `int8` of 200 is -56.
pub fn wrap(machine: MachineType, value: &BigInt) -> BigInt {
    let size = BigInt::one() << machine.bits;
    let mut wrapped = value % &size;
    if wrapped.is_negative() {
        wrapped += &size;
    }
    if machine.signed && wrapped >= (&size >> 1u32) {
        wrapped -= size;
    }
    wrapped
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
            Value::Machine(_, value) => write!(f, "{value}"),
            // A tuple: its fields are `0`, `1`, ..., which no record has.
            Value::Record(fields)
                if fields
                    .iter()
                    .enumerate()
                    .all(|(at, (name, _))| *name == at.to_string()) =>
            {
                f.write_str("(")?;
                for (index, (_, value)) in fields.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{value}")?;
                }
                f.write_str(")")
            }
            Value::Record(fields) => {
                f.write_str("{")?;
                for (index, (name, value)) in fields.iter().enumerate() {
                    if index > 0 {
                        f.write_str("; ")?;
                    }
                    write!(f, "{name} = {value}")?;
                }
                f.write_str("}")
            }
            Value::Array(elements) => {
                f.write_str("[")?;
                for (index, element) in elements.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{element}")?;
                }
                f.write_str("]")
            }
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
