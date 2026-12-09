//! Avaliador deliberadamente restrito para condições de breakpoint.
//!
//! Não executa bytecode nem chama o interpretador normal: só aceita literais,
//! bindings escalares e operadores puros. O chamador deve fornecer apenas
//! bindings ativos do frame pausado.

use std::collections::HashMap;

use ferro_bytecode::LocalInfo;
use ferro_hir::{BinaryOp, Expr, ExprKind, Type, UnaryOp};

use crate::Value;

/// Número máximo de nós visitados por condição.
pub const DEFAULT_NODE_BUDGET: usize = 256;
/// Profundidade máxima da árvore avaliada.
pub const MAX_EXPRESSION_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConditionBinding(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConditionError {
    BudgetExceeded,
    TooDeep,
    UnsupportedExpression,
    MissingBinding,
    InactiveBinding,
    UnsupportedValue,
    NonBooleanResult,
    InvalidOperation,
    ParseFailed(String),
}

impl std::fmt::Display for ConditionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::BudgetExceeded => "A condição excedeu o limite de avaliação",
            Self::TooDeep => "A condição excedeu o limite de profundidade",
            Self::UnsupportedExpression => "A expressão não é permitida em condições de breakpoint",
            Self::MissingBinding => "Variável indisponível no frame atual",
            Self::InactiveBinding => "A variável não está ativa neste escopo",
            Self::UnsupportedValue => "Tipo de variável não permitido na condição",
            Self::NonBooleanResult => "A condição precisa resultar em logico",
            Self::InvalidOperation => "Operação inválida para os valores atuais",
            Self::ParseFailed(message) => message,
        };
        f.write_str(message)
    }
}

/// Avalia uma condição HIR sem chamar a VM. `bindings` deve conter apenas
/// slots ativos do frame corrente; bindings inativos são sempre recusados.
pub fn evaluate(
    expression: &Expr,
    bindings: &HashMap<ConditionBinding, (Value, bool)>,
    node_budget: usize,
) -> Result<bool, ConditionError> {
    let mut remaining = node_budget;
    let value = evaluate_value(expression, bindings, &mut remaining, 0)?;
    match value {
        Value::Bool(value) => Ok(value),
        _ => Err(ConditionError::NonBooleanResult),
    }
}

pub(super) fn evaluate_frame(
    expression: &Expr,
    locals: &[LocalInfo],
    values: &[Value],
    active: &[bool],
    node_budget: usize,
) -> Result<bool, ConditionError> {
    let bindings = locals
        .iter()
        .enumerate()
        .filter_map(|(slot, _)| {
            Some((
                ConditionBinding(slot as u32),
                (values.get(slot)?.clone(), *active.get(slot)?),
            ))
        })
        .collect();
    evaluate(expression, &bindings, node_budget)
}

fn evaluate_value(
    expression: &Expr,
    bindings: &HashMap<ConditionBinding, (Value, bool)>,
    remaining: &mut usize,
    depth: usize,
) -> Result<Value, ConditionError> {
    if depth > MAX_EXPRESSION_DEPTH {
        return Err(ConditionError::TooDeep);
    }
    *remaining = remaining
        .checked_sub(1)
        .ok_or(ConditionError::BudgetExceeded)?;

    match &expression.kind {
        ExprKind::Boolean(value) => Ok(Value::Bool(*value)),
        ExprKind::Integer(value) if expression.ty == Type::Integer => Ok(Value::Int(*value)),
        ExprKind::Real(value) if expression.ty == Type::Real => Ok(Value::Real(*value)),
        ExprKind::Character(value) if expression.ty == Type::Character => Ok(Value::Char(*value)),
        ExprKind::String(value) if expression.ty == Type::String => Ok(Value::str(value.clone())),
        ExprKind::Binding(id) => {
            let Some((value, active)) = bindings.get(&ConditionBinding(id.0)) else {
                return Err(ConditionError::MissingBinding);
            };
            if !active {
                return Err(ConditionError::InactiveBinding);
            }
            let matches_type = matches!(
                (&expression.ty, value),
                (Type::Boolean, Value::Bool(_))
                    | (Type::Integer, Value::Int(_))
                    | (Type::Real, Value::Real(_))
                    | (Type::Character, Value::Char(_))
                    | (Type::String, Value::Str(_))
            );
            if matches_type {
                Ok(value.clone())
            } else {
                Err(ConditionError::UnsupportedValue)
            }
        }
        ExprKind::Parenthesized(inner) => evaluate_value(inner, bindings, remaining, depth + 1),
        ExprKind::Unary {
            op: UnaryOp::Not,
            operand,
        } => match evaluate_value(operand, bindings, remaining, depth + 1)? {
            Value::Bool(value) => Ok(Value::Bool(!value)),
            _ => Err(ConditionError::InvalidOperation),
        },
        ExprKind::Binary {
            op: BinaryOp::And,
            left,
            right,
        } => match evaluate_value(left, bindings, remaining, depth + 1)? {
            Value::Bool(false) => Ok(Value::Bool(false)),
            Value::Bool(true) => match evaluate_value(right, bindings, remaining, depth + 1)? {
                Value::Bool(value) => Ok(Value::Bool(value)),
                _ => Err(ConditionError::InvalidOperation),
            },
            _ => Err(ConditionError::InvalidOperation),
        },
        ExprKind::Binary {
            op: BinaryOp::Or,
            left,
            right,
        } => match evaluate_value(left, bindings, remaining, depth + 1)? {
            Value::Bool(true) => Ok(Value::Bool(true)),
            Value::Bool(false) => match evaluate_value(right, bindings, remaining, depth + 1)? {
                Value::Bool(value) => Ok(Value::Bool(value)),
                _ => Err(ConditionError::InvalidOperation),
            },
            _ => Err(ConditionError::InvalidOperation),
        },
        ExprKind::Binary { op, left, right }
            if matches!(
                op,
                BinaryOp::Equal
                    | BinaryOp::NotEqual
                    | BinaryOp::Greater
                    | BinaryOp::Less
                    | BinaryOp::GreaterEqual
                    | BinaryOp::LessEqual
            ) =>
        {
            let left = evaluate_value(left, bindings, remaining, depth + 1)?;
            let right = evaluate_value(right, bindings, remaining, depth + 1)?;
            compare(*op, left, right).map(Value::Bool)
        }
        // Deliberately reject calls, reads, indexing, field access, vector
        // operations, interpolation and all arithmetic not needed by the
        // first safe subset.
        _ => Err(ConditionError::UnsupportedExpression),
    }
}

fn compare(op: BinaryOp, left: Value, right: Value) -> Result<bool, ConditionError> {
    use std::cmp::Ordering;
    let ordering = match (left, right) {
        (Value::Int(a), Value::Int(b)) => a.partial_cmp(&b),
        (Value::Real(a), Value::Real(b)) => a.partial_cmp(&b),
        (Value::Char(a), Value::Char(b)) => a.partial_cmp(&b),
        (Value::Str(a), Value::Str(b)) => a.partial_cmp(&b),
        (Value::Bool(a), Value::Bool(b)) => a.partial_cmp(&b),
        _ => return Err(ConditionError::InvalidOperation),
    };
    let Some(ordering) = ordering else {
        return Ok(matches!(op, BinaryOp::NotEqual));
    };
    Ok(match op {
        BinaryOp::Equal => ordering == Ordering::Equal,
        BinaryOp::NotEqual => ordering != Ordering::Equal,
        BinaryOp::Greater => ordering == Ordering::Greater,
        BinaryOp::Less => ordering == Ordering::Less,
        BinaryOp::GreaterEqual => ordering != Ordering::Less,
        BinaryOp::LessEqual => ordering != Ordering::Greater,
        _ => return Err(ConditionError::InvalidOperation),
    })
}

#[cfg(test)]
mod tests {
    use ferro_bytecode::{LocalInfo, ValueType};
    use ferro_hir::{BinaryOp, Expr, ExprKind, Span, Type};

    use super::{ConditionBinding, ConditionError, DEFAULT_NODE_BUDGET, evaluate, evaluate_frame};
    use crate::Value;
    use std::collections::HashMap;

    fn expr(kind: ExprKind, ty: Type) -> Expr {
        Expr {
            kind,
            ty,
            span: Span::default(),
        }
    }

    fn binary(op: BinaryOp, left: Expr, right: Expr) -> Expr {
        expr(
            ExprKind::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            },
            Type::Boolean,
        )
    }

    fn empty() -> HashMap<ConditionBinding, (Value, bool)> {
        HashMap::new()
    }

    #[test]
    fn evaluates_boolean_comparison_using_active_typed_frame_binding() {
        let condition = binary(
            BinaryOp::Greater,
            expr(ExprKind::Binding(ferro_hir::BindingId(0)), Type::Integer),
            expr(ExprKind::Integer(3), Type::Integer),
        );
        let bindings = HashMap::from([(ConditionBinding(0), (Value::Int(4), true))]);
        assert_eq!(
            evaluate(&condition, &bindings, DEFAULT_NODE_BUDGET),
            Ok(true)
        );
    }

    #[test]
    fn rejects_inactive_binding() {
        let condition = expr(ExprKind::Binding(ferro_hir::BindingId(0)), Type::Boolean);
        let bindings = HashMap::from([(ConditionBinding(0), (Value::Bool(true), false))]);
        assert_eq!(
            evaluate(&condition, &bindings, 10),
            Err(ConditionError::InactiveBinding)
        );
    }

    #[test]
    fn frame_evaluation_maps_binding_ids_to_active_local_slots() {
        let condition = expr(ExprKind::Binding(ferro_hir::BindingId(1)), Type::Boolean);
        let locals = vec![
            LocalInfo {
                name: "temporario".into(),
                ty: ValueType::Logico,
                dims: 0,
                by_ref: false,
                ferro_debug: None,
            },
            LocalInfo {
                name: "ativo".into(),
                ty: ValueType::Logico,
                dims: 0,
                by_ref: false,
                ferro_debug: None,
            },
        ];
        assert_eq!(
            evaluate_frame(
                &condition,
                &locals,
                &[Value::Bool(false), Value::Bool(true)],
                &[false, true],
                10,
            ),
            Ok(true)
        );
    }

    #[test]
    fn rejects_calls_reads_host_calls_and_mutating_vector_operations() {
        let unsupported = [
            expr(
                ExprKind::Call {
                    function: ferro_hir::FunctionId(0),
                    arguments: vec![],
                },
                Type::Boolean,
            ),
            expr(
                ExprKind::Read {
                    target: Some(Type::Boolean),
                },
                Type::Boolean,
            ),
            expr(
                ExprKind::HostCall {
                    module: "Teste".into(),
                    name: "efeito".into(),
                    arguments: vec![],
                },
                Type::Boolean,
            ),
            expr(
                ExprKind::VectorPop {
                    binding: ferro_hir::BindingId(0),
                },
                Type::Boolean,
            ),
        ];
        for condition in unsupported {
            assert_eq!(
                evaluate(&condition, &empty(), 10),
                Err(ConditionError::UnsupportedExpression)
            );
        }
    }

    #[test]
    fn refuses_expression_when_node_budget_is_exceeded() {
        let condition = binary(
            BinaryOp::Equal,
            expr(ExprKind::Integer(1), Type::Integer),
            expr(ExprKind::Integer(1), Type::Integer),
        );
        assert_eq!(
            evaluate(&condition, &empty(), 2),
            Err(ConditionError::BudgetExceeded)
        );
    }

    #[test]
    fn rejects_division_and_overflow_prone_arithmetic_without_executing_it() {
        for op in [BinaryOp::Divide, BinaryOp::Add, BinaryOp::Multiply] {
            let arithmetic = expr(
                ExprKind::Binary {
                    op,
                    left: Box::new(expr(ExprKind::Integer(i32::MAX), Type::Integer)),
                    right: Box::new(expr(ExprKind::Integer(0), Type::Integer)),
                },
                Type::Integer,
            );
            let condition = binary(
                BinaryOp::Greater,
                arithmetic,
                expr(ExprKind::Integer(0), Type::Integer),
            );
            assert_eq!(
                evaluate(&condition, &empty(), DEFAULT_NODE_BUDGET),
                Err(ConditionError::UnsupportedExpression)
            );
        }
    }
}
