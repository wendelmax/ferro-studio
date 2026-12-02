# Contratos e parâmetros genéricos limitados — plano de implementação

> Plano de execução para a RFC `docs/superpowers/specs/2026-12-02-rfc-contratos-e-implementacoes.md`.

**Objetivo:** implementar contratos de comportamento para registros e funções genéricas com limites de contrato, executadas pela VM Ferro sem objetos dinâmicos.

**Arquitetura:** o parser registra contratos, implementações e parâmetros genéricos na coleta de assinaturas. A HIR representa esses itens nominalmente e preserva limites e chamadas de contrato. A VM resolve a operação pelo tipo concreto associado ao parâmetro genérico; o depurador mantém nomes e tipos legíveis. A geração de Rust não é requisito.

**Tecnologias:** Rust, crates `ferro-frontend`, `ferro-hir`, `ferro-bytecode`, `ferro-vm` e serviço de depuração.

**Especificação:** `docs/superpowers/specs/2026-12-02-rfc-contratos-e-implementacoes.md`.

## Decisões desta fatia

- `contrato Nome { funcao operacao(...) -> Tipo; }` declara operações; corpos padrão não existem.
- `implemente Contrato para Registro { funcao operacao(este, ...) { ... } }` fornece os corpos. `este` é um parâmetro receptor reservado, tipado pelo registro implementador, disponível só dentro do corpo de implementação.
- Apenas `registro` implementa contratos nesta primeira fatia; enums ficam para extensão posterior.
- Cada implementação precisa fornecer exatamente todas as operações declaradas.
- Funções usam a forma candidata `funcao nome<T que implementa Contrato>(...)` e inferem o tipo concreto por seus argumentos; chamadas não precisam de sintaxe de tipo explícita.
- Parâmetros de tipo são identificadores de tipo locais à função, não palavras reservadas; `T` não é especial.
- Chamadas sobre o receptor genérico são verificadas pelo limite do contrato. O bytecode carrega a informação concreta do parâmetro genérico e o dispatcher da VM chama a implementação associada; não há valor `dyn`/objeto de contrato armazenado pelo programa.
- `vazio` continua sendo retorno sem valor. A execução de uma operação `vazio` não produz valor na pilha.
- DI, IoC, herança, implementações parciais, métodos padrão, despacho dinâmico, Rust gerado e mudanças no protocolo de telas ficam fora.

## Restrições globais

- Preservar sintaxe e diagnósticos em português.
- Preservar execução de código Ferro existente.
- Implementação limitada à VM Ferro e ao depurador.
- Não modificar alterações locais da interface desktop existentes no checkout original.

## Pontos de revisão

- Implementação com operação faltante, duplicada ou incompatível deve falhar estaticamente.
- Uso de operação não declarada no limite do tipo genérico deve falhar estaticamente.
- Mesmo nome de parâmetro de tipo em funções diferentes não pode vazar entre escopos.
- Dois tipos concretos devem poder implementar o mesmo contrato e executar a mesma função genérica.
- O receptor `este` não pode ser usado fora de uma implementação.

## Tarefas

1. Atualizar a RFC com as decisões acima e remover exemplos que não compilam.
2. Adicionar tipos HIR para contratos, implementações, parâmetros de tipo e chamadas a operações.
3. Coletar assinaturas de contratos/implementações e funções genéricas; validar nomes, limites, receptor e conformidade.
4. Lowering de chamadas genéricas e de operações do contrato com informação de tipo concreto.
5. Adicionar despacho estático limitado na VM e preservar a informação necessária no depurador.
6. Atualizar referência de sintaxe/autocomplete e um exemplo desktop mínimo somente depois que o código executar.
7. Fazer checagem de compilação dos crates alterados e registrar limitações de verificação.
