use std::fmt;

pub use lustre_parser::ast::MachineType;

/// The type of an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    Bool,
    Int,
    Real,
    /// A type declared without a definition: `type handle;`.
    Abstract(String),
    /// `type color = enum { red, green };`.
    Enum(Enum),
    /// `int8` to `int64`, `uint8` to `uint64`: wraps around.
    Machine(MachineType),
    /// `T^n`: `n` elements of type `T`, indexed from 0.
    Array(Box<Type>, Size),
    /// `type point = struct { x, y: int };`.
    Record(Record),
    /// What a call to a node with several outputs yields.
    Tuple(Vec<Type>),
    /// The type of an expression that already has an error. It is compatible
    /// with every type, so that one mistake is reported once.
    Error,
}

/// The number of elements of an array type.
#[derive(Clone, Debug)]
pub enum Size {
    /// Known from the program alone: literals and constants.
    Known(i64),
    /// Depends on an input declared `const`: the size as written, such as
    /// `n` or `n + 1`, and the expression. Two such sizes are the same if
    /// they are written the same.
    Symbolic(String, Box<lustre_parser::ast::Expr>),
}

impl PartialEq for Size {
    fn eq(&self, other: &Size) -> bool {
        match (self, other) {
            (Size::Known(a), Size::Known(b)) => a == b,
            (Size::Symbolic(a, _), Size::Symbolic(b, _)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Size {}

impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Size::Known(size) => write!(f, "{size}"),
            Size::Symbolic(text, _) if text.chars().all(|c| c.is_alphanumeric() || c == '_') => {
                f.write_str(text)
            }
            Size::Symbolic(text, _) => write!(f, "({text})"),
        }
    }
}

/// A record type. Two records are the same type only if they have the same
/// name, as in Kind 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub name: String,
    /// The fields, in declaration order.
    pub fields: Vec<(String, Type)>,
}

impl Record {
    pub fn field(&self, name: &str) -> Option<&Type> {
        self.fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, ty)| ty)
    }
}

/// An enumeration type. Two enumerations are the same type only if they have
/// the same name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enum {
    pub name: String,
    /// The values, in declaration order.
    pub variants: Vec<String>,
}

impl Type {
    pub fn is_numeric(&self) -> bool {
        matches!(self, Type::Int | Type::Real | Type::Error)
    }

    /// A number of any kind: `int`, `real` or a machine integer.
    pub fn is_number(&self) -> bool {
        self.is_numeric() || matches!(self, Type::Machine(_))
    }

    /// Whether a value of type `other` may stand where `self` is expected.
    pub fn accepts(&self, other: &Type) -> bool {
        match (self, other) {
            (Type::Error, _) | (_, Type::Error) => true,
            (Type::Tuple(a), Type::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.accepts(b))
            }
            (Type::Array(a, m), Type::Array(b, n)) => m == n && a.accepts(b),
            _ => self == other,
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Bool => f.write_str("bool"),
            Type::Int => f.write_str("int"),
            Type::Real => f.write_str("real"),
            Type::Abstract(name)
            | Type::Enum(Enum { name, .. })
            | Type::Record(Record { name, .. }) => f.write_str(name),
            Type::Machine(machine) => write!(f, "{machine}"),
            Type::Array(element, size) => write!(f, "{element}^{size}"),
            Type::Tuple(elements) => {
                f.write_str("(")?;
                for (index, element) in elements.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{element}")?;
                }
                f.write_str(")")
            }
            Type::Error => f.write_str("{unknown}"),
        }
    }
}
