# ADR 0025: Programa multi-projeto

- **Status:** Aceita
- **Data:** 2026-11-30
- **Responsável:** mantenedor do produto
- **Relacionados:** [ADR 0018 — Projetos desktop](0018-projetos-desktop-ferro-com-designer-visual.md), [ADR 0022 — Jogos 2D](0022-projetos-de-jogos-2d-ferro-e-exportacao-macroquad.md), [ADR 0023 — Formatos e marca](0023-identidade-e-marca-ferro-studio.md)
- **Emendas:** nenhuma.

## Contexto

Um aplicativo com telas ou um jogo pode precisar compartilhar regras e tipos
ou separar um inventário de recursos. Inferir dependências pela pasta
esconderia essa estrutura do aluno; um registro de pacotes exigiria rede e
versionamento desnecessários. O
[desenho do programa multi-projeto](../superpowers/specs/2026-11-30-programa-multi-projeto-design.md)
detalha as alternativas.

## Decisão

- Um `.programa` lista projetos `.projeto` com chaves únicas e caminhos
  relativos. `ProjetoInicial` indica um Desktop ou Jogo. A IDE mantém uma
  única raiz no Explorador; caminhos não podem escapar dela. Fechar ou
  selecionar o projeto de partida na sessão não reescreve o manifesto.
- Cada projeto declara filhos `<Referencia Projeto="Chave" />`. As referências
  formam um grafo acíclico e transitivo. Bibliotecas têm finalidades `Logica`,
  `Recursos` ou `Jogo`; não são executáveis. O código usa nomes qualificados
  pela chave do projeto e os namespaces padrão ficam reservados.
- `<Recurso Nome="..." Arquivo="..." Tipo="Imagem|Som" />` declara uma
  constante tipada em biblioteca de recursos. Na VM, as fontes alcançáveis
  são ligadas mantendo a origem dos diagnósticos; a exportação copia os
  recursos necessários. Arquivos `.fer` avulsos continuam sem manifesto.

```xml
<Programa Nome="Arcade" Formato="1" ProjetoInicial="Jogo">
  <Projeto Nome="Jogo" Caminho="Jogo/jogo.projeto" />
  <Projeto Nome="Regras" Caminho="Regras/regras.projeto" />
</Programa>
```

## Consequências

A VM é o padrão, inclusive para um jogo com `<Janela>` como partida. A
exportação do arquivo `.programa` gera um workspace Cargo. Separadamente,
passar a pasta raiz à CLI (`ferro exportar-cargo Arcade destino`) ou usar a
ação de exportação nativa na IDE gera um único projeto Macroquad para o jogo
de partida e as bibliotecas ligadas. O workspace completo não integra esse
binário, e a IDE não oferece execução pelo workspace Cargo com partida Jogo.
A [issue #387](https://github.com/wendelmax/ferro-studio/issues/387) acompanha
essa integração e o tipo de projeto para CLI elaborada. Não há dependências
remotas, registro de pacotes ou suporte multi-projeto no playground web.
