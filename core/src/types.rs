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
    /// What a call to a node with several outputs yields.
    Tuple(Vec<Type>),
    /// The type of an expression that already has an error. It is compatible
    /// with every type, so that one mistake is reported once.
    Error,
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
            Type::Abstract(name) | Type::Enum(Enum { name, .. }) => f.write_str(name),
            Type::Machine(machine) => write!(f, "{machine}"),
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
