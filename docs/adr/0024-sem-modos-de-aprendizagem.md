# ADR 0024: Sem modos de aprendizagem — a prévia Rust é um botão e o painel segue o arquivo

- **Status:** Aceita
- **Data:** 2026-11-29
- **Responsável:** mantenedor do produto
- **Substitui:** [ADR 0009](0009-modo-de-aprendizagem-por-workspace.md)

## Contexto

A IDE tinha três modos de aprendizagem (Iniciante, Ponte para Rust e Rust),
escolhidos num seletor da barra superior e repetidos nas Configurações, e
guardados por projeto (ADR 0009). Na prática, cada modo só mudava duas coisas:

- **Ponte** abria a prévia Rust ao lado do código, exatamente o que o botão
  **Rust** da barra superior já fazia (ele só alternava entre Iniciante e
  Ponte);
- **Iniciante** e **Rust** mudavam os exemplos do painel Aprender. A linguagem
  do arquivo já vinha da extensão (`.fer` ou `.rs`), não do modo.

Quem testou a IDE achou que os modos criavam complexidade sem necessidade: o
aluno tinha de decidir "em que modo estou?" sem ganhar nada que um clique não
desse.

## Decisão

Não há mais modos para escolher.

1. **Prévia Rust:** o botão **Rust** (e "Alternar prévia Rust" na paleta)
   abre e fecha o Rust gerado ao lado do pseudocódigo, com a navegação entre
   os dois, o diff e a exportação. A IDE lembra se a prévia estava aberta;
   quem usava a Ponte começa com ela aberta.
2. **Painel Aprender:** segue o arquivo aberto. Num `.fer`, os exemplos são em
   Ferro, com "Ver em Rust" recolhido abaixo; com a prévia Rust aberta, a
   comparação Rust aparece ao lado, como na antiga Ponte. Num `.rs`, os
   exemplos são em Rust, mesmo sem a toolchain.
3. **Arquivos `.rs`:** funcionam quando a toolchain Rust está instalada; as
   Configurações dizem se ela foi encontrada. Não há opção desabilitada.
4. Saem o seletor da barra superior e o das Configurações, e a preferência
   por projeto da ADR 0009. A barra de status só mostra "Prévia Rust aberta"
   quando ela está aberta.

Internamente, a IDE ainda calcula uma visão (`beginner`, `bridge` ou `rust`)
para o painel, mas ela vem do arquivo e da prévia, nunca de uma escolha.

## Consequências

- Uma decisão a menos para o aluno; tudo o que os modos faziam continua a um
  clique.
- O modo de um projeto não é mais guardado: a prévia aberta vale para todos.
- O laboratório de ownership abre a prévia Rust em vez de mudar de modo.
