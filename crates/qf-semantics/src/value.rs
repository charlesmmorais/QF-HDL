//! Compile-time classical values and their arithmetic (manuscript §11:
//! sizes, indices, loop bounds and gate parameters are elaborated statically).

use std::fmt;

use qf_syntax::ast::BinaryOp;

/// A statically known classical value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Int(i64),
    Real(f64),
    Bool(bool),
    /// Duration in integer picoseconds.
    Time(u64),
}

impl Value {
    pub fn type_name(self) -> &'static str {
        match self {
            Value::Int(_) => "integer",
            Value::Real(_) => "real",
            Value::Bool(_) => "bool",
            Value::Time(_) => "time",
        }
    }

    pub fn as_f64(self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(i as f64),
            Value::Real(r) => Some(r),
            _ => None,
        }
    }

    pub fn as_int(self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(i),
            _ => None,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(i) => write!(f, "{i}"),
            Value::Real(r) => write!(f, "{r}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Time(ps) => write!(f, "{ps}ps"),
        }
    }
}

/// Why a constant operation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstError {
    Type(String),
    Overflow,
    DivisionByZero,
}

/// Apply a binary operator to constants.
///
/// Integer division yields an integer when exact and a real otherwise, so that
/// `pi/4` and `N/2` both behave as written.
pub fn binary(op: BinaryOp, a: Value, b: Value) -> Result<Value, ConstError> {
    use BinaryOp::*;
    use Value::*;
    let ty = || {
        ConstError::Type(format!(
            "`{}` is not defined for {} and {}",
            op.as_str(),
            a.type_name(),
            b.type_name()
        ))
    };
    Ok(match (op, a, b) {
        (And, Bool(x), Bool(y)) => Bool(x && y),
        (Or, Bool(x), Bool(y)) => Bool(x || y),
        (Eq, Bool(x), Bool(y)) => Bool(x == y),
        (Ne, Bool(x), Bool(y)) => Bool(x != y),
        (Add, Int(x), Int(y)) => Int(x.checked_add(y).ok_or(ConstError::Overflow)?),
        (Sub, Int(x), Int(y)) => Int(x.checked_sub(y).ok_or(ConstError::Overflow)?),
        (Mul, Int(x), Int(y)) => Int(x.checked_mul(y).ok_or(ConstError::Overflow)?),
        (Div, Int(_), Int(0)) => return Err(ConstError::DivisionByZero),
        (Div, Int(x), Int(y)) if x % y == 0 => Int(x / y),
        (Div, Int(x), Int(y)) => Real(x as f64 / y as f64),
        (Add, Time(x), Time(y)) => Time(x.checked_add(y).ok_or(ConstError::Overflow)?),
        (Sub, Time(x), Time(y)) => Time(x.checked_sub(y).ok_or(ConstError::Overflow)?),
        (Mul, Time(x), Int(y)) | (Mul, Int(y), Time(x)) => {
            let y = u64::try_from(y).map_err(|_| ConstError::Overflow)?;
            Time(x.checked_mul(y).ok_or(ConstError::Overflow)?)
        }
        (Div, Time(_), Int(0)) => return Err(ConstError::DivisionByZero),
        (Div, Time(x), Int(y)) if y > 0 && x % (y as u64) == 0 => Time(x / y as u64),
        (op, Time(x), Time(y)) if op.is_comparison() => Bool(compare(op, x as f64, y as f64)),
        (op, x, y) if op.is_comparison() => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => Bool(compare(op, x, y)),
            _ => return Err(ty()),
        },
        (Add | Sub | Mul | Div, x, y) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => {
                if op == Div && y == 0.0 {
                    return Err(ConstError::DivisionByZero);
                }
                Real(match op {
                    Add => x + y,
                    Sub => x - y,
                    Mul => x * y,
                    _ => x / y,
                })
            }
            _ => return Err(ty()),
        },
        _ => return Err(ty()),
    })
}

fn compare(op: BinaryOp, x: f64, y: f64) -> bool {
    match op {
        BinaryOp::Eq => x == y,
        BinaryOp::Ne => x != y,
        BinaryOp::Le => x <= y,
        BinaryOp::Ge => x >= y,
        BinaryOp::Lt => x < y,
        BinaryOp::Gt => x > y,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_is_exact_when_possible() {
        assert_eq!(
            binary(BinaryOp::Div, Value::Int(6), Value::Int(3)),
            Ok(Value::Int(2))
        );
        assert_eq!(
            binary(BinaryOp::Div, Value::Int(1), Value::Int(4)),
            Ok(Value::Real(0.25))
        );
        assert_eq!(
            binary(BinaryOp::Div, Value::Int(1), Value::Int(0)),
            Err(ConstError::DivisionByZero)
        );
    }

    #[test]
    fn times_compare_and_scale() {
        assert_eq!(
            binary(BinaryOp::Le, Value::Time(1_250_000), Value::Time(2_000_000)),
            Ok(Value::Bool(true))
        );
        assert_eq!(
            binary(BinaryOp::Mul, Value::Int(3), Value::Time(5)),
            Ok(Value::Time(15))
        );
        assert!(binary(BinaryOp::Add, Value::Time(1), Value::Int(1)).is_err());
    }

    #[test]
    fn overflow_is_reported() {
        assert_eq!(
            binary(BinaryOp::Mul, Value::Int(i64::MAX), Value::Int(2)),
            Err(ConstError::Overflow)
        );
    }
}
