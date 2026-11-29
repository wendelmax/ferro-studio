# Revisão de acessibilidade da ajuda adaptativa — issue #356

## Achados e correções

- O painel Testes aplica `display: flex` ao bloco de orientação; declarar
  explicitamente `display: none` com `[hidden]` para os modos que o ocultam.
- Explicações de diagnóstico ficam associadas ao botão da mensagem por
  `aria-describedby`, sem remover seu nome técnico nem ação de navegação.
- A tabela usa larguras reservadas para severidade/linha, layout fixo e quebra de
  palavras longas para evitar overflow em painéis estreitos.
- Manter contraste da explicação e ajuda do compilador ao realçar a linha.
- Os botões da orientação e a dispensa do Explorador já têm foco visível e são
  controles nativos de teclado; preservar esse comportamento.

## Verificação

- Conferência de HTML/CSS e dos caminhos de renderização dos níveis Complete,
  Reduced e Off.
- `git diff --check` e build frontend.
- Não foi feita verificação manual com leitor de tela; o CI executa os checks
  automatizados do app.
