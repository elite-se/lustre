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
    /// `subrange [0, 3] of int`: an `int` that is meant to stay in a range.
    /// It is an `int` wherever it is used; the range is assumed of the inputs
    /// of the node analysed and checked everywhere else.
    Subrange(Range),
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

/// The bounds of a subrange, both included. `None` for a side left open
/// with `*`. A bound is a size: known, or the text of an expression over the
/// inputs declared `const`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Range {
    pub low: Option<Size>,
    pub high: Option<Size>,
}

impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let side = |bound: &Option<Size>| bound.as_ref().map_or("*".to_owned(), Size::to_string);
        write!(f, "[{}, {}]", side(&self.low), side(&self.high))
    }
}

/// A record type. Two records are the same type only if they have the same
/// name, as in Kind 2.
///
/// A tuple, `[int, bool]`, is a record too, with the fields `0`, `1`, ...,
/// which no identifier can name. Its name is the same for the same types of
/// elements, a subrange read as `int`: the values of the two are the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub name: String,
    /// The fields, in declaration order.
    pub fields: Vec<(String, Type)>,
    pub tuple: bool,
}

impl Record {
    /// The tuple of `elements`, `[int, bool]`.
    pub fn tuple(elements: Vec<Type>) -> Record {
        let names: Vec<String> = elements.iter().map(Type::plain_name).collect();
        Record {
            name: format!("[{}]", names.join(", ")),
            fields: elements
                .into_iter()
                .enumerate()
                .map(|(at, ty)| (at.to_string(), ty))
                .collect(),
            tuple: true,
        }
    }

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
        matches!(
            self,
            Type::Int | Type::Subrange(_) | Type::Real | Type::Error
        )
    }

    /// The type that an expression of this type has: a subrange is an `int`,
    /// an array of subranges an array of `int`. A record keeps its fields,
    /// since it is the same type wherever it is used.
    pub fn widened(&self) -> Type {
        match self {
            Type::Subrange(_) => Type::Int,
            Type::Array(element, size) => Type::Array(Box::new(element.widened()), size.clone()),
            Type::Tuple(elements) => Type::Tuple(elements.iter().map(Type::widened).collect()),
            other => other.clone(),
        }
    }

    /// The ranges of a type with subranges, for the name of the property that
    /// checks them: `[0, 3]`, also for an array of `subrange [0, 3] of int`.
    pub fn range_text(&self) -> String {
        match self {
            Type::Subrange(range) => range.to_string(),
            Type::Array(element, _) => element.range_text(),
            other => format!("the subranges of `{other}`"),
        }
    }

    /// Whether a value of this type has a range to stay in, anywhere inside.
    pub fn has_range(&self) -> bool {
        match self {
            Type::Subrange(_) => true,
            Type::Array(element, _) => element.has_range(),
            Type::Record(record) => record.fields.iter().any(|(_, field)| field.has_range()),
            Type::Tuple(elements) => elements.iter().any(Type::has_range),
            _ => false,
        }
    }

    /// A number of any kind: `int`, `real` or a machine integer.
    pub fn is_number(&self) -> bool {
        self.is_numeric() || matches!(self, Type::Machine(_))
    }

    /// The type as written, a subrange as `int`: what tells two tuple types
    /// apart.
    fn plain_name(&self) -> String {
        match self {
            Type::Subrange(_) => "int".to_owned(),
            Type::Array(element, size) => format!("{}^{size}", element.plain_name()),
            ty => ty.to_string(),
        }
    }

    /// Whether a value of type `other` may stand where `self` is expected.
    pub fn accepts(&self, other: &Type) -> bool {
        match (self, other) {
            (Type::Error, _) | (_, Type::Error) => true,
            (Type::Int | Type::Subrange(_), Type::Int | Type::Subrange(_)) => true,
            (Type::Tuple(a), Type::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.accepts(b))
            }
            (Type::Array(a, m), Type::Array(b, n)) => m == n && a.accepts(b),
            (Type::Record(a), Type::Record(b)) if a.tuple && b.tuple => {
                a.fields.len() == b.fields.len()
                    && a.fields
                        .iter()
                        .zip(&b.fields)
                        .all(|((_, a), (_, b))| a.accepts(b))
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
            Type::Record(record) if record.tuple => {
                f.write_str("[")?;
                for (index, (_, element)) in record.fields.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{element}")?;
                }
                f.write_str("]")
            }
            Type::Abstract(name)
            | Type::Enum(Enum { name, .. })
            | Type::Record(Record { name, .. }) => f.write_str(name),
            Type::Machine(machine) => write!(f, "{machine}"),
            Type::Subrange(range) => write!(f, "subrange {range} of int"),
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
