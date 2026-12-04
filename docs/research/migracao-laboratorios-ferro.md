# Auditoria dos laboratórios e lições

Atualizado em 2026-12-04 para a issue [#476](https://github.com/wendelmax/ferro-studio/issues/476).

## Inventário

| Experiência | Conteúdo e origem | Arquivos abertos | Execução/verificação | Estado e encaminhamento |
|---|---|---|---|---|
| Laboratório visual de ownership | Quatro cenários escritos em Rust: move, empréstimo compartilhado, empréstimo mutável e escopo. Passos e estados de memória são snapshots fixos, marcados como simulação didática. | Não abre arquivo no editor. O botão de verificação envia o texto embutido; quatro fixtures `.rs` existem apenas nos testes. | Opcionalmente chama o verificador real de fonte Rust (`rustc`). Os testes compilam/executam três fixtures e esperam erro de compilação no cenário de move. Não usa a VM Ferro. | Único laboratório que depende de Rust. Migrar a experiência para Ferro exige mudar o objetivo: Ferro hoje ensina cópia de valores e não implementa move, empréstimos ou `&T`/`&mut T`. Não reapresentar os mesmos estados como semântica Ferro. |
| Inspetor Aprender | Conceitos e exemplos editoriais em Ferro; inclui “Cadeias como valores” e “Parâmetros de texto”. | Não abre arquivo automaticamente nem lê o buffer; seleção é manual. | Não executa nem registra progresso. Cada conceito pode apontar para um exercício `.licao` separado. | Já usa exemplos Ferro e não mostra comparação Rust no inspetor. Manter esta separação. Evidência: `apps/desktop/src/learning-content.ts` e teste `learning-content.test.mjs`. |
| Trilha de aprendizagem da IDE | Seis etapas; exemplos `.fer` e exercícios `.licao` embutidos, com código inicial em Ferro. A etapa chamada “Ownership e dados compostos” pratica registros, enums e coleções, sem regras de move/borrowing. | Abrir exemplo abre `.fer`; escolher uma lição abre o respectivo exercício no editor Ferro. | Exercícios são analisados e avaliados pelo frontend, bytecode e VM Ferro com casos de entrada/saída; não chamam `rustc`. | Já é Ferro-native. Renomear a etapa para “Valores e dados compostos” (ou equivalente) para não sugerir ownership Rust que Ferro não implementa. Evidência: `apps/desktop/src/learning/trail.ts` e `crates/ferro-service/src/ferro_exercises.rs`. |
| Lições `.licao` importadas | JSON versionado com enunciado, código inicial, dicas e casos; conteúdo Ferro. | Abre a lição e cria um documento Ferro associado ao exercício; não abre `.rs`. | Mesma avaliação isolada pela VM Ferro usada pelas lições embutidas. | Ferro-native. Preservar o formato e os limites do avaliador. |
| Lições do playground web | Seis desafios com código inicial e soluções Ferro: variáveis, decisões, laços, vetores, cadeias e Resultado. | Não acessam o sistema de arquivos; o código fica no editor do navegador. | Executam no runtime WASM Ferro e comparam a saída com o resultado esperado. | Ferro-native. Evidência: `apps/web-playground/lessons.mjs` e `scripts/check-web-lessons.mjs`. |

## Limite semântico encontrado

O conceito `ownership` no inspetor já foi reescrito como “Cadeias como valores”: atribuir uma cadeia preserva os dois nomes. O laboratório visual separado continua ensinando regras de Rust com fontes Rust. O nome `ownership` também aparece como identificador da etapa Ferro que, na prática, ensina registros, enums e coleções.

Portanto, trocar apenas os exemplos de sintaxe do laboratório não seria uma migração correta. O modelo pedagógico precisa refletir o comportamento executável de Ferro. Se o produto voltar a ensinar move e empréstimos de Rust, isso exigirá primeiro uma decisão de produto e suporte semântico próprio; esta migração não deve ser usada para afirmar que Ferro tem essas regras.

## Plano em fatias

1. **Primeira fatia — experiência Ferro-native:** substituir o painel Rust de ownership por uma prática guiada de valores e dados compostos em Ferro, usando o formato `.licao` e o avaliador Ferro que já existe. Os exemplos devem demonstrar a cópia de valores e o uso de registros/coleções; não devem inventar estados de move, empréstimo ou memória que a linguagem não implementa. Remover do laboratório `rustc`, fixtures `.rs` e a alegação de que o painel demonstra ownership de Rust. Renomear a etapa homônima da trilha para “Valores e dados compostos” e manter os exercícios já existentes.
2. **Cobertura de aprendizado:** adicionar pelo menos um exercício `.licao` para as etapas de registros/enums e coleções, se os exercícios existentes não cobrirem a sequência desejada após a renomeação. Manter progresso baseado somente na avaliação Ferro aprovada.
3. **Revisão final de conteúdo:** auditar títulos, ajuda, dicas e referências curriculares para garantir que os termos move/borrowing/ownership não sejam apresentados como recursos implementados em Ferro. Textos que ensinam Rust real ficam fora da trilha Ferro e dependem de decisão explícita do produto.

## Próxima issue implementável

Criar a primeira fatia como issue própria, limitada à migração da prática e ao nome da etapa da trilha. Critérios: a prática usa um exercício `.licao` avaliado pelo frontend e VM Ferro; nenhum código, botão, chamada de compilador ou fixture Rust permanece no laboratório; exemplos e títulos refletem cópia de valores e dados compostos; move/borrowing não são atribuídos à semântica Ferro; exercícios e progresso existentes continuam funcionando.
