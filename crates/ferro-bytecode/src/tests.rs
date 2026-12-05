use ferro_hir as hir;

use crate::{FerroDebugShape, Op, compile_ferro};

fn span(start: u32, end: u32) -> hir::Span {
    hir::Span::new(start, end)
}

fn empty_program() -> hir::Program {
    hir::Program {
        record_types: vec![],
        enum_types: vec![],
        contracts: vec![],
        contract_implementations: vec![],
        bindings: vec![],
        body: vec![],
        functions: vec![],
        span: span(0, 0),
    }
}

#[test]
fn compiles_record_literal_field_access_and_field_assign_with_debug_metadata() {
    let s = span(1, 20);
    let record_id = hir::TypeId(0);
    let binding_id = hir::BindingId(0);

    let mut program = empty_program();
    program.record_types.push(hir::RecordDef {
        id: record_id,
        name: "Ponto".into(),
        fields: vec![
            hir::RecordField {
                name: "x".into(),
                ty: hir::Type::Integer,
                span: s,
            },
            hir::RecordField {
                name: "y".into(),
                ty: hir::Type::Integer,
                span: s,
            },
        ],
        span: s,
    });
    program.bindings.push(hir::Binding {
        id: binding_id,
        source_name: "p".into(),
        ty: hir::Type::Record(record_id),
        mutability: hir::Mutability::Mutable,
        is_const: false,
        span: s,
    });
    program.body = vec![
        hir::Stmt {
            kind: hir::StmtKind::Declare {
                binding: binding_id,
                initializer: Some(hir::Expr {
                    kind: hir::ExprKind::RecordLiteral {
                        type_id: record_id,
                        fields: vec![
                            hir::Expr {
                                kind: hir::ExprKind::Integer(3),
                                ty: hir::Type::Integer,
                                span: s,
                            },
                            hir::Expr {
                                kind: hir::ExprKind::Integer(4),
                                ty: hir::Type::Integer,
                                span: s,
                            },
                        ],
                    },
                    ty: hir::Type::Record(record_id),
                    span: s,
                }),
            },
            span: s,
        },
        hir::Stmt {
            kind: hir::StmtKind::FieldAssign {
                binding: binding_id,
                fields: vec![0],
                op: hir::AssignOp::Add,
                value: hir::Expr {
                    kind: hir::ExprKind::Integer(1),
                    ty: hir::Type::Integer,
                    span: s,
                },
            },
            span: s,
        },
        hir::Stmt {
            kind: hir::StmtKind::Write(vec![hir::Expr {
                kind: hir::ExprKind::Field {
                    value: Box::new(hir::Expr {
                        kind: hir::ExprKind::Binding(binding_id),
                        ty: hir::Type::Record(record_id),
                        span: s,
                    }),
                    field_index: 0,
                },
                ty: hir::Type::Integer,
                span: s,
            }]),
            span: s,
        },
    ];

    let module = compile_ferro(&program).expect("record program should compile");
    let inicio = module.function("inicio").expect("entry function exists");
    assert_eq!(inicio.code.len(), inicio.spans.len());
    assert_eq!(inicio.code.len(), inicio.nodes.len());

    let debug = inicio.locals[0]
        .ferro_debug
        .as_ref()
        .expect("record local should carry ferro_debug");
    assert_eq!(debug.name, "Ponto");
    assert!(matches!(
        &debug.shape,
        FerroDebugShape::Record { fields } if fields.len() == 2 && fields[0].name == "x"
    ));
}

#[test]
fn compiles_enum_constructor_and_choose_arms_with_valid_jumps() {
    let s = span(5, 30);
    let enum_id = hir::TypeId(0);
    let val_binding = hir::BindingId(0);
    let payload_binding = hir::BindingId(1);

    let mut program = empty_program();
    program.enum_types.push(hir::EnumDef {
        id: enum_id,
        name: "Sinal".into(),
        variants: vec![
            hir::EnumVariant {
                name: "Codigo".into(),
                payload_types: vec![hir::Type::Integer],
                span: s,
            },
            hir::EnumVariant {
                name: "Desligado".into(),
                payload_types: vec![],
                span: s,
            },
        ],
        builtin: None,
        span: s,
    });
    program.bindings = vec![
        hir::Binding {
            id: val_binding,
            source_name: "sinal".into(),
            ty: hir::Type::Enum(enum_id),
            mutability: hir::Mutability::Immutable,
            is_const: false,
            span: s,
        },
        hir::Binding {
            id: payload_binding,
            source_name: "n".into(),
            ty: hir::Type::Integer,
            mutability: hir::Mutability::Immutable,
            is_const: false,
            span: s,
        },
    ];
    program.body = vec![
        hir::Stmt {
            kind: hir::StmtKind::Declare {
                binding: val_binding,
                initializer: Some(hir::Expr {
                    kind: hir::ExprKind::EnumConstructor {
                        type_id: enum_id,
                        variant_index: 0,
                        payload: vec![hir::Expr {
                            kind: hir::ExprKind::Integer(42),
                            ty: hir::Type::Integer,
                            span: s,
                        }],
                    },
                    ty: hir::Type::Enum(enum_id),
                    span: s,
                }),
            },
            span: s,
        },
        hir::Stmt {
            kind: hir::StmtKind::Choose {
                value: hir::Expr {
                    kind: hir::ExprKind::Binding(val_binding),
                    ty: hir::Type::Enum(enum_id),
                    span: s,
                },
                arms: vec![
                    hir::ChooseArm {
                        variant_index: Some(0),
                        payload_bindings: vec![payload_binding],
                        body: vec![hir::Stmt {
                            kind: hir::StmtKind::Write(vec![hir::Expr {
                                kind: hir::ExprKind::Binding(payload_binding),
                                ty: hir::Type::Integer,
                                span: s,
                            }]),
                            span: s,
                        }],
                        span: s,
                    },
                    hir::ChooseArm {
                        variant_index: None,
                        payload_bindings: vec![],
                        body: vec![],
                        span: s,
                    },
                ],
            },
            span: s,
        },
    ];

    let module = compile_ferro(&program).expect("enum program should compile");
    let inicio = module.function("inicio").unwrap();
    assert_eq!(inicio.code.len(), inicio.spans.len());
    assert!(matches!(
        inicio.locals[0].ferro_debug.as_ref().map(|d| &d.shape),
        Some(FerroDebugShape::Enum { variants }) if variants.len() == 2
    ));

    let code_len = inicio.code.len() as u32;
    for op in &inicio.code {
        if let Op::Jump(target)
        | Op::JumpIfFalse(target)
        | Op::JumpIfTrue(target)
        | Op::JumpIfFalseKeep(target)
        | Op::JumpIfTrueKeep(target) = *op
        {
            assert!(target < code_len, "jump target {target} >= {code_len}");
        }
    }
}

#[test]
fn compiles_contract_dispatch_for_generic_function() {
    let s = span(2, 18);
    let record_id = hir::TypeId(0);
    let contract_id = hir::ContractId(0);
    let impl_fn_id = hir::FunctionId(0);
    let generic_fn_id = hir::FunctionId(1);

    let mut program = empty_program();
    program.record_types.push(hir::RecordDef {
        id: record_id,
        name: "Caixa".into(),
        fields: vec![hir::RecordField {
            name: "valor".into(),
            ty: hir::Type::Integer,
            span: s,
        }],
        span: s,
    });
    program.contracts.push(hir::ContractDef {
        id: contract_id,
        name: "Medivel".into(),
        operations: vec![hir::ContractOperation {
            name: "medida".into(),
            parameters: vec![hir::ContractParameter {
                name: "este".into(),
                ty: hir::Type::TypeParameter(0),
                span: s,
            }],
            return_type: Some(hir::Type::Integer),
            span: s,
        }],
        span: s,
    });
    program
        .contract_implementations
        .push(hir::ContractImplementation {
            contract_id,
            record_id,
            functions: vec![impl_fn_id],
            span: s,
        });
    program.functions = vec![
        hir::Function {
            id: impl_fn_id,
            source_name: "Caixa::medida".into(),
            parameters: vec![hir::BindingId(0)],
            bindings: vec![hir::Binding {
                id: hir::BindingId(0),
                source_name: "este".into(),
                ty: hir::Type::Record(record_id),
                mutability: hir::Mutability::Immutable,
                is_const: false,
                span: s,
            }],
            return_type: Some(hir::Type::Integer),
            generic_parameters: vec![],
            body: vec![],
            tail_expression: Some(hir::Expr {
                kind: hir::ExprKind::Field {
                    value: Box::new(hir::Expr {
                        kind: hir::ExprKind::Binding(hir::BindingId(0)),
                        ty: hir::Type::Record(record_id),
                        span: s,
                    }),
                    field_index: 0,
                },
                ty: hir::Type::Integer,
                span: s,
            }),
            span: s,
        },
        hir::Function {
            id: generic_fn_id,
            source_name: "ler_medida".into(),
            parameters: vec![hir::BindingId(0)],
            bindings: vec![hir::Binding {
                id: hir::BindingId(0),
                source_name: "item".into(),
                ty: hir::Type::TypeParameter(0),
                mutability: hir::Mutability::Immutable,
                is_const: false,
                span: s,
            }],
            return_type: Some(hir::Type::Integer),
            generic_parameters: vec![hir::GenericParameter {
                name: "T".into(),
                contract_id,
                span: s,
            }],
            body: vec![],
            tail_expression: Some(hir::Expr {
                kind: hir::ExprKind::ContractCall {
                    contract_id,
                    operation_index: 0,
                    type_parameter: 0,
                    receiver: Box::new(hir::Expr {
                        kind: hir::ExprKind::Binding(hir::BindingId(0)),
                        ty: hir::Type::TypeParameter(0),
                        span: s,
                    }),
                    arguments: vec![],
                },
                ty: hir::Type::Integer,
                span: s,
            }),
            span: s,
        },
    ];
    program.body = vec![hir::Stmt {
        kind: hir::StmtKind::Write(vec![hir::Expr {
            kind: hir::ExprKind::Call {
                function: generic_fn_id,
                arguments: vec![hir::Expr {
                    kind: hir::ExprKind::RecordLiteral {
                        type_id: record_id,
                        fields: vec![hir::Expr {
                            kind: hir::ExprKind::Integer(9),
                            ty: hir::Type::Integer,
                            span: s,
                        }],
                    },
                    ty: hir::Type::Record(record_id),
                    span: s,
                }],
            },
            ty: hir::Type::Integer,
            span: s,
        }]),
        span: s,
    }];

    let module = compile_ferro(&program).expect("contract dispatch should compile");
    assert_eq!(module.contract_dispatch, vec![vec![1, impl_fn_id.0]]);

    let generic = module.function("ler_medida").unwrap();
    assert!(generic.code.iter().any(|op| matches!(
        op,
        Op::CallContract {
            dispatch: u32::MAX,
            type_parameter: 0,
            operation: 0,
            argc: 1,
        }
    )));

    let inicio = module.function("inicio").unwrap();
    assert!(inicio.code.iter().any(|op| matches!(
        op,
        Op::Call {
            function,
            argc: 1,
            dispatch: Some(0),
        } if *function == generic_fn_id.0
    )));
}

#[test]
fn reports_loop_control_outside_loop_with_exact_span_and_handles_empty_module() {
    let empty = compile_ferro(&empty_program()).expect("empty program compiles");
    assert_eq!(empty.entry, 0);
    assert!(empty.function("inicio").is_some());
    assert!(empty.function("inexistente").is_none());
    let inicio = empty.function("inicio").unwrap();
    assert_eq!(inicio.code.last(), Some(&Op::Return));
    assert_eq!(inicio.code.len(), inicio.spans.len());
    assert_eq!(inicio.code.len(), inicio.nodes.len());

    let err_span = span(12, 16);
    let mut bad = empty_program();
    bad.body.push(hir::Stmt {
        kind: hir::StmtKind::LoopControl {
            control: hir::LoopControl::Break,
        },
        span: err_span,
    });
    let err = compile_ferro(&bad).unwrap_err();
    assert_eq!(err.span, err_span);
}
