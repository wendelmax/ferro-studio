# Migração para FERRO e Rust, com retirada de `.por`

Este plano implementa o [ADR 0016](../adr/0016-ferro-como-linguagem-autoral-e-retirada-do-por.md).
O nome do produto não muda. As pastas `ferro-studio-next` e
`ferro-studio-next-integration` servem como referências de requisitos e
design e serão conciliadas/removidas conforme a solicitação existente.

## Baseline auditado em 2026-11-22

### Já disponível em FERRO/Rust

- Arquivos `.fer`, parser próprio, cinco tipos primitivos, bindings imutáveis
  por padrão e `mutavel` explícito.
- Funções auxiliares FERRO com parâmetros/retornos tipados, chamadas para frente,
  recursão e semântica de valor para `cadeia`.
- Vetores homogêneos tipados e não vazios (`vetor<T>`), indexação zero-based,
  `tamanho`, cópias independentes em atribuições/parâmetros/retornos,
  visualização no debugger e bounds checks localizados; matrizes e resize ainda
  não fazem parte do subset FERRO.
- Declaração, atribuição, expressões, `escreva`, `leia`, `se/senao`,
  `enquanto`, `para`, `pare` e `continue`.
- Execução normal através de Rust gerado e `rustc`; fonte mapeada a Rust com
  diagnósticos do subset suportado.
- Depurador `.fer` sobre HIR → bytecode → VM compartilhada, com escopos,
  breakpoints, stepping, entrada, limites tipados e cancelamento.
- Rust standalone e Cargo reais, `rustfmt`, `rustc` diagnostics e argumentos.
- Shell Tauri, CodeMirror, workspace, temas, painéis, source maps e preferências
  por workspace.

### Lacunas que bloqueiam a retirada do dialeto clássico

| Domínio | Estado FERRO/Rust | Trabalho para fechar |
|---|---|---|
| Linguagem | Entrada, funções auxiliares, primitivos e controle básico | Coleções, indexação, tipos compostos, comandos ausentes e diagnósticos completos |
| Conceitos de Rust | Mutabilidade explícita; modo Rust real; ownership em simulação editorial | Ownership/borrowing verificáveis no código do aluno, estruturas/enums, `Option`/`Result`, pattern matching e explicações ligadas a diagnósticos reais |
| Bibliotecas | I/O primitiva; execução e limites próprios | Portar/adaptar bibliotecas úteis com contratos seguros em FERRO, Rust gerado e debugger |
| Conteúdo | Conteúdo Progressivo parcial | Exemplos, ajuda, onboarding, soluções de referência e explicações próprias para FERRO/Rust |
| Exercícios | Correção e progresso de `.pex` clássico | Formato versionado e avaliador FERRO/Rust; progresso só por testes aprovados |
| IDE | Muitos fluxos FERRO e Rust já existem | FERRO como idioma padrão em novo arquivo, detecção estrita, formatador, completions, snippets, explorer, importação/exportação e mensagens sem fallback para `.por` |
| CLI e distribuição | CLI clássico; Tauri reconhece `.por`/`.pex`/`.fer`/`.rs` | CLI FERRO/Rust, associação e filtros só FERRO/Rust, instaladores e documentação atualizados |

## Ordem e gates

### Fase 0 — Inventário verificável

- Reconciliar cada linha da matriz de paridade e os requisitos `DESIGN_AS_CODE`,
  contratos funcionais e features Gherkin existentes.
- Marcar cada capacidade como `FERRO pronto`, `FERRO parcial`, `ausente`,
  `adaptado` ou `não aplicável`, com teste e owner do próximo incremento.
- Registrar formatos, bibliotecas, recursos com licença e caminhos de produção
  que ainda chamam parser/semântica/runtime clássicos.

**Gate:** não iniciar remoção de código clássico enquanto a matriz tiver linha
sem decisão, evidência ou critério de aceite.

### Fase 1 — Fechar a linguagem FERRO

1. ✅ Expandir HIR e frontend para funções declaradas pelo aluno, parâmetros,
   retornos e chamadas; definir erros, ordem, escopo e recursão.
2. Adicionar coleções e acesso/indexação com limites e spans; depois completar
   controles de fluxo de uso educacional, mantendo sintaxe FERRO em português e
   mutabilidade explícita.
3. Introduzir structs/enums, correspondência de padrões e tipos algébricos,
   incluindo `Option`/`Result` com propagação segura e diagnósticos didáticos.
4. Para cada fatia: teste falhando primeiro, lower à HIR, execução VM e Rust
   gerado quando aplicável, limites, diagnósticos em português, source maps e
   comparação observável.

**Gate:** todos os recursos publicados como suportados funcionam em execução
normal e debugger; gramática fora do subset gera erro localizado.

### Fase 2 — Ganhos de Rust com evidência

1. Substituir cenários roteirizados do laboratório de ownership por análise do
   buffer FERRO/Rust ou por trace real da execução identificada com sua
   proveniência.
2. Ensinar ownership, moves, empréstimos imutáveis/mutáveis, escopo, cópia e
   clone com exemplos progressivos compilados/testados por `rustc`.
3. Depois de ownership/borrowing e threads, ensinar compartilhamento com
   `Arc`, `Send`/`Sync`, `Mutex<T>` para estado composto e `Atomic*` para
   operações simples em tipos atômicos; apresentar `Ordering` após os casos
   básicos de sincronização.
4. Acrescentar módulos, organização de projeto e ferramentas Cargo conforme
   cada conceito tiver um caminho seguro no produto.

**Gate:** UI nunca apresenta simulação como estado real; explicação e diagnóstico
apontam para código e revisão atuais.

### Fase 3 — Bibliotecas e capacidades da IDE

- Portar bibliotecas do catálogo clássico em grupos verificáveis, com API FERRO
  idiomática e adaptadores Rust; funções sem equivalente seguro recebem decisão
  de produto em vez de stub enganoso.
- Reimplementar em FERRO/Rust os fluxos mantidos de gráficos, teclado, mouse,
  som, arquivos, calendários, JSON/XML, rede e serviços, observando capabilities,
  consentimento e limites atuais.
- Fechar editor: autocompletion, hover/help, outline, rename/go-to-definition,
  formatador, source maps, debugging, workspace e testes.

**Gate:** matriz por biblioteca/API com assinatura, semântica, efeito, limites,
backend normal/debug e testes multiplataforma.

### Fase 4 — Aprendizagem e conteúdo FERRO/Rust

- Fazer `.fer` o template e idioma padrão no onboarding e na criação de arquivo.
- Substituir exemplos e ajuda do pseudocódigo clássico por material FERRO original,
  com créditos/licenças mantidos para qualquer conteúdo reaproveitado.
- Criar exercícios em formato próprio e versionado, com starter, conceitos,
  casos de teste, dicas e origem; avaliá-los no serviço sem comando de shell do
  frontend. Suportar FERRO primeiro, Rust quando houver runner isolado e aceito.
- Migrar progressão de iniciante → ponte → Rust sem mudar fonte ao trocar de
  modo. Persistir domínio só após resultado verificável da versão avaliada.

**Gate:** todas as ações de prática levam a exercícios executáveis; nenhum
progresso nasce de abrir conteúdo, executar sem aprovação ou conteúdo editorial.

### Fase 5 — CLI, projetos e experiência FERRO/Rust por padrão

- Tornar o CLI capaz de criar, verificar, executar e depurar `.fer` e projetos
  `.rs`/Cargo; remover o default implícito para pseudocódigo clássico.
- Fazer detecção de linguagem estrita: `.fer`, `.rs` e formatos de exercício
  conhecidos; extensão desconhecida não vira `.por` por fallback.
- Migrar explorer, exportação, diálogo de arquivos, OS associations, drag/drop,
  mensagens, docs e instaladores.

**Gate:** nenhum fluxo de produto interpreta silenciosamente `.por`/`.pex`.

### Fase 6 — Remover legado e lançar (✅ Concluída)

- ✅ Confirmados os gates das Fases 1–5 e revisadas todas as referências legadas.
- ✅ Excluídos comandos Tauri clássicos, `ferro-syntax`, `ferro-semantics`,
  compilador AST clássico (`ferro-bytecode/src/compiler.rs`), CLI clássico,
  exercícios `.pex`, assets/corpus clássicos (`tests/corpus/`) e associações `.por`/`.pex`.
- ✅ Spans e diagnósticos extraídos para `ferro-hir` sem dependências externas,
  mantendo `ferro-vm --no-default-features` e `ferro-wasm` (`wasm32-unknown-unknown`).
- ✅ Documentação (`README.md`, `docs/ARQUITETURA.md`,
  `docs/UX.md`) atualizada informando que `.por`/`.pex` não são abertos e
  orientando usuários legados ao Ferro Studio original.

**Gate:** ✅ CI Linux/Windows/macOS, smoke gráfico Tauri em `.fer`, CLI offline,
criação/execução/debug FERRO, exercícios `.fer`, Rust standalone/Cargo,
WASM `wasm32-unknown-unknown` e ausência de suporte/fallback silencioso a `.por`/`.pex`.

## Políticas transversais

- Não renomear o produto baseado em `ferro-studio-next`.
- Não apagar arquivos do usuário nem tentar convertê-los silenciosamente.
- Não ampliar o dialeto para imitar sintaxe Rust sem benefício pedagógico
  explicável. FERRO é linguagem autoral; `.rs` é Rust real.
- Não copiar código ou assets GPL do Webstudio; manter revisões de licença.
- Preservar Rust + Tauri desktop e os contratos de workspace/processos seguros.
- Criar PRs por feature independente; só mesclar CI completamente verde, sem
  coautoria ou trailers “Generated by”.
