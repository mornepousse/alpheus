//! The calculator's values and what is done to them: the operators and the functions by name.

use super::calc_error::CalcError;

/// A value: exact while every operation is exact and in range, else a float.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Value {
    Int(i128),
    Float(f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Func {
    Sqrt,
    Cbrt,
    Abs,
    Ln,
    Log,
    Log2,
    Exp,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Round,
    Floor,
    Ceil,
    Min,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
}

pub(super) fn func(name: &str) -> Option<Func> {
    Some(match name {
        "sqrt" => Func::Sqrt,
        "cbrt" => Func::Cbrt,
        "abs" => Func::Abs,
        "ln" => Func::Ln,
        "log" => Func::Log,
        "log2" => Func::Log2,
        "exp" => Func::Exp,
        "sin" => Func::Sin,
        "cos" => Func::Cos,
        "tan" => Func::Tan,
        "asin" => Func::Asin,
        "acos" => Func::Acos,
        "atan" => Func::Atan,
        "round" => Func::Round,
        "floor" => Func::Floor,
        "ceil" => Func::Ceil,
        "min" => Func::Min,
        "max" => Func::Max,
        _ => return None,
    })
}

pub(super) fn to_f(v: Value) -> f64 {
    match v {
        Value::Int(n) => n as f64,
        Value::Float(f) => f,
    }
}

/// A float result, refused when it is not a finite number.
pub(super) fn fin(f: f64) -> Result<Value, CalcError> {
    if f.is_nan() {
        Err(CalcError::Domain)
    } else if f.is_infinite() {
        Err(CalcError::Overflow)
    } else {
        Ok(Value::Float(f))
    }
}

pub(super) fn arith(op: Op, a: Value, b: Value) -> Result<Value, CalcError> {
    if let (Value::Int(x), Value::Int(y)) = (a, b) {
        let exact = match op {
            Op::Add => x.checked_add(y),
            Op::Sub => x.checked_sub(y),
            Op::Mul => x.checked_mul(y),
            Op::Div => {
                if y == 0 {
                    return Err(CalcError::DivisionByZero);
                }
                x.checked_rem(y).filter(|&r| r == 0).and_then(|_| x.checked_div(y))
            }
            Op::Rem => {
                if y == 0 {
                    return Err(CalcError::DivisionByZero);
                }
                match x.checked_rem(y) {
                    Some(r) => Some(r),
                    None => return Err(CalcError::Overflow),
                }
            }
            Op::Pow => u32::try_from(y).ok().and_then(|e| x.checked_pow(e)),
        };
        if let Some(n) = exact {
            return Ok(Value::Int(n));
        }
    }
    let (x, y) = (to_f(a), to_f(b));
    match op {
        Op::Add => fin(x + y),
        Op::Sub => fin(x - y),
        Op::Mul => fin(x * y),
        Op::Div | Op::Rem if y == 0.0 => Err(CalcError::DivisionByZero),
        Op::Div => fin(x / y),
        Op::Rem => fin(x % y),
        Op::Pow => fin(x.powf(y)),
    }
}

pub(super) fn call(f: Func, args: &[Value]) -> Result<Value, CalcError> {
    if matches!(f, Func::Min | Func::Max) {
        let mut best = *args.first().ok_or(CalcError::Domain)?;
        for &v in args.iter().skip(1) {
            let take = match (best, v) {
                (Value::Int(a), Value::Int(b)) => (f == Func::Min && b < a) || (f == Func::Max && b > a),
                _ => (f == Func::Min && to_f(v) < to_f(best)) || (f == Func::Max && to_f(v) > to_f(best)),
            };
            if take {
                best = v;
            }
        }
        return Ok(best);
    }
    let v = *args.first().ok_or(CalcError::Domain)?;
    if let Value::Int(n) = v {
        match f {
            Func::Round | Func::Floor | Func::Ceil => return Ok(v),
            Func::Abs => {
                if let Some(a) = n.checked_abs() {
                    return Ok(Value::Int(a));
                }
            }
            _ => {}
        }
    }
    let x = to_f(v);
    match f {
        Func::Sqrt if x < 0.0 => Err(CalcError::Domain),
        Func::Ln | Func::Log | Func::Log2 if x <= 0.0 => Err(CalcError::Domain),
        Func::Sqrt => fin(x.sqrt()),
        Func::Cbrt => fin(x.cbrt()),
        Func::Abs => fin(x.abs()),
        Func::Ln => fin(x.ln()),
        Func::Log => fin(x.log10()),
        Func::Log2 => fin(x.log2()),
        Func::Exp => fin(x.exp()),
        Func::Sin => fin(x.sin()),
        Func::Cos => fin(x.cos()),
        Func::Tan => fin(x.tan()),
        Func::Asin => fin(x.asin()),
        Func::Acos => fin(x.acos()),
        Func::Atan => fin(x.atan()),
        Func::Round => fin(x.round()),
        Func::Floor => fin(x.floor()),
        Func::Ceil => fin(x.ceil()),
        Func::Min | Func::Max => Err(CalcError::Domain),
    }
}
