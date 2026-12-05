use super::*;

#[test]
fn records_binding_identity_mutability_and_source_spans() {
    let span = Span::new(3, 8);
    let id = BindingId(7);
    let binding = Binding {
        id,
        source_name: "idade".into(),
        ty: Type::Integer,
        mutability: Mutability::Mutable,
        is_const: false,
        span,
    };
    let expr = Expr {
        kind: ExprKind::Binding(id),
        ty: Type::Integer,
        span,
    };
    let program = Program {
        record_types: vec![],
        enum_types: vec![],
        contracts: vec![],
        contract_implementations: vec![],
        bindings: vec![binding],
        body: vec![Stmt {
            kind: StmtKind::Declare {
                binding: id,
                initializer: Some(expr),
            },
            span,
        }],
        functions: vec![],
        span,
    };
    assert_eq!(program.bindings[0].id, id);
    assert_eq!(program.bindings[0].mutability, Mutability::Mutable);
    assert_eq!(program.body[0].span, span);
}

#[test]
fn shadowed_names_can_have_distinct_bindings() {
    let outer = BindingId(0);
    let inner = BindingId(1);
    assert_ne!(outer, inner);
}

#[test]
fn record_and_enum_types_support_vector_mapping_and_hir_nodes() {
    let span = Span::new(10, 25);
    let record_id = TypeId(0);
    let enum_id = TypeId(1);

    assert_eq!(
        Type::vector_of(Type::Record(record_id)),
        Some(Type::VectorRecord(record_id))
    );
    assert_eq!(
        Type::VectorRecord(record_id).vector_element(),
        Some(Type::Record(record_id))
    );
    assert_eq!(
        Type::vector_of(Type::Enum(enum_id)),
        Some(Type::VectorEnum(enum_id))
    );
    assert_eq!(
        Type::VectorEnum(enum_id).vector_element(),
        Some(Type::Enum(enum_id))
    );
    assert_eq!(Type::vector_of(Type::TypeParameter(0)), None);

    let record_def = RecordDef {
        id: record_id,
        name: "Ponto".into(),
        fields: vec![
            RecordField {
                name: "x".into(),
                ty: Type::Integer,
                span,
            },
            RecordField {
                name: "y".into(),
                ty: Type::Integer,
                span,
            },
        ],
        span,
    };
    let enum_def = EnumDef {
        id: enum_id,
        name: "Estado".into(),
        variants: vec![
            EnumVariant {
                name: "Ativo".into(),
                payload_types: vec![Type::Integer],
                span,
            },
            EnumVariant {
                name: "Vazio".into(),
                payload_types: vec![],
                span,
            },
        ],
        builtin: Some(BuiltinEnum::Option(Type::Integer)),
        span,
    };

    let lit = Expr {
        kind: ExprKind::RecordLiteral {
            type_id: record_id,
            fields: vec![
                Expr {
                    kind: ExprKind::Integer(1),
                    ty: Type::Integer,
                    span,
                },
                Expr {
                    kind: ExprKind::Integer(2),
                    ty: Type::Integer,
                    span,
                },
            ],
        },
        ty: Type::Record(record_id),
        span,
    };
    let field_access = Expr {
        kind: ExprKind::Field {
            value: Box::new(lit),
            field_index: 1,
        },
        ty: Type::Integer,
        span,
    };
    let enum_ctor = Expr {
        kind: ExprKind::EnumConstructor {
            type_id: enum_id,
            variant_index: 0,
            payload: vec![field_access],
        },
        ty: Type::Enum(enum_id),
        span,
    };
    let choose = Stmt {
        kind: StmtKind::Choose {
            value: enum_ctor,
            arms: vec![
                ChooseArm {
                    variant_index: Some(0),
                    payload_bindings: vec![BindingId(0)],
                    body: vec![],
                    span,
                },
                ChooseArm {
                    variant_index: None,
                    payload_bindings: vec![],
                    body: vec![],
                    span,
                },
            ],
        },
        span,
    };

    assert_eq!(record_def.fields.len(), 2);
    assert_eq!(enum_def.variants.len(), 2);
    assert!(matches!(choose.kind, StmtKind::Choose { arms, .. } if arms.len() == 2));
}

#[test]
fn contracts_and_generic_parameters_link_operations_and_implementations() {
    let span = Span::new(0, 40);
    let contract_id = ContractId(0);
    let record_id = TypeId(0);
    let fn_id = FunctionId(0);

    let contract = ContractDef {
        id: contract_id,
        name: "Medivel".into(),
        operations: vec![ContractOperation {
            name: "medida".into(),
            parameters: vec![ContractParameter {
                name: "este".into(),
                ty: Type::TypeParameter(0),
                span,
            }],
            return_type: Some(Type::Integer),
            span,
        }],
        span,
    };
    let implementation = ContractImplementation {
        contract_id,
        record_id,
        functions: vec![fn_id],
        span,
    };
    let generic_fn = Function {
        id: fn_id,
        source_name: "calcular".into(),
        parameters: vec![BindingId(0)],
        bindings: vec![Binding {
            id: BindingId(0),
            source_name: "item".into(),
            ty: Type::TypeParameter(0),
            mutability: Mutability::Immutable,
            is_const: false,
            span,
        }],
        return_type: Some(Type::Integer),
        generic_parameters: vec![GenericParameter {
            name: "T".into(),
            contract_id,
            span,
        }],
        body: vec![],
        tail_expression: Some(Expr {
            kind: ExprKind::ContractCall {
                contract_id,
                operation_index: 0,
                type_parameter: 0,
                receiver: Box::new(Expr {
                    kind: ExprKind::Binding(BindingId(0)),
                    ty: Type::TypeParameter(0),
                    span,
                }),
                arguments: vec![],
            },
            ty: Type::Integer,
            span,
        }),
        span,
    };

    assert_eq!(contract.operations.len(), 1);
    assert_eq!(implementation.functions, vec![fn_id]);
    assert_eq!(generic_fn.generic_parameters[0].contract_id, contract_id);
}

#[test]
fn span_join_and_line_col_handle_edge_cases() {
    let empty = "";
    assert_eq!(line_col(empty, 0), (1, 1));
    assert_eq!(line_col(empty, 99), (1, 1));

    let utf8 = "olá\nmundo";
    // 'o'(0) 'l'(1) 'á'(2..4) '\n'(4) 'm'(5)
    assert_eq!(line_col(utf8, 0), (1, 1));
    assert_eq!(line_col(utf8, 4), (1, 4));
    assert_eq!(line_col(utf8, 5), (2, 1));
    assert_eq!(line_col(utf8, 100), (2, 6));

    let left = Span::in_source(SourceId(2), 15, 20);
    let right = Span::in_source(SourceId(9), 4, 12);
    let joined = left.join(right);
    assert_eq!(joined.source, SourceId(2));
    assert_eq!((joined.start, joined.end), (4, 20));
}
