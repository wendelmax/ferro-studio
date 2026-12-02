# Fechamento do aceite de contratos genéricos

> Continuação da issue [#422](https://github.com/wendelmax/ferro-studio/issues/422), após a primeira fatia em VM mesclada no PR #427.

**Objetivo:** completar a validação pedagógica e técnica da primeira versão de contratos: dois registros usam a mesma função genérica, o depurador mostra a implementação concreta e a IDE apresenta a sintaxe aceita.

**Base:** `main` atualizado após o merge do PR #427.

**Decisões preservadas:** `contrato`, `implemente`, `<Nome que implementa Contrato>`, receptor `este`, despacho estático na VM, sem `dyn`, sem web e sem requisito de paridade com Rust gerado.

## Tarefas

### Task 1: Demonstrar duas implementações na mesma função genérica

- **Files:** `crates/ferro-vm/tests/ferro_core.rs`
- **Test:** `dispatches_contract_operation_for_inferred_generic_record`
- Estender o caso atual com um segundo registro, a mesma implementação de contrato e chamadas à mesma função genérica.
- Esperado: a saída comprova que cada chamada seleciona a implementação do registro recebido.
- Verificar: teste direcionado de `ferro_core`.

### Task 2: Validar inspeção do depurador

- **Files:** `crates/ferro-service/tests/ferro_debugger.rs`
- **Test:** `ferro_debugger_inspects_each_concrete_contract_implementation`
- Pausar dentro das operações dos dois registros e conferir nome da função no topo da pilha, receptor e campo concreto visível.
- Esperado: ambas as pausas apontam para a implementação correta e os valores do receptor correspondem ao registro de cada chamada.
- Verificar: teste direcionado de `ferro_debugger`.

### Task 3: Fixar diagnósticos de conformidade

- **Files:** `crates/ferro-frontend/tests/semantics.rs`
- **Tests:** `rejects_incomplete_contract_implementation`, `rejects_invalid_contract_receiver`, `rejects_unknown_contract_operation`, `rejects_generic_argument_without_contract_implementation`
- Esperado: cada fonte inválida retorna o código de diagnóstico próprio e mensagem em português, sem iniciar execução.
- Verificar: testes de integração do `ferro-frontend`.

### Task 4: Integrar a sintaxe à IDE desktop

- **Files:** `apps/desktop/src/ferro-language.ts`, `apps/desktop/tests/ferro-editor-loops.test.mjs`, `apps/desktop/tests/ferro-completions.test.mjs`, `apps/desktop/src/assets/tips/syntax.json`, `apps/desktop/src/assets/tips/snippets/contrato.fer`
- **Tests:** `FERRO highlighting recognizes contract declarations`; `FERRO completes and documents contract declarations`
- Realçar e completar `contrato` e `implemente`, com snippets e hover explicativos.
- Adicionar uma dica de sintaxe e snippet Ferro.
- Esperado: os tokens recebem destaque, autocomplete apresenta as duas declarações e o hover descreve o papel de contratos e da implementação.
- Verificar: testes direcionados do editor e catálogo de dicas.

### Task 5: Atualizar documentação e aceite

- **Files:** `docs/superpowers/specs/2026-12-02-rfc-contratos-e-implementacoes.md`
- Atualizar estado e limites da RFC para refletir os testes executáveis, a inspeção no depurador e a integração da IDE.
- Esperado: pendências restantes ficam restritas a escopo posterior (encaminhamento de genéricos, enums e bibliotecas), sem afirmar que esses recursos foram entregues.
- Verificar: `git diff --check`, `cargo fmt --all --check`, testes direcionados e `cargo clippy --all-targets -- -D warnings`.

## Fora de escopo

- Aplicações web, DI/IoC, enums implementadores, contratos exportados por bibliotecas, encaminhamento/recursão de genéricos e conclusão contextual de operações por tipo.
- Alterar a árvore principal que contém mudanças locais não commitadas.
