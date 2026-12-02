# Ícones semânticos e paleta da marca

## Objetivo

Dar identificação visual consistente às ações, navegação e conteúdos da IDE e do Playground, aproximando as duas interfaces da identidade cobre/laranja do Ferro Studio.

## Decisões visuais

- Continuar usando SVGs próprios, sem adicionar dependências de ícones.
- Usar ícones de traço simples, com estilo, tamanho e alinhamento coerentes entre os dois frontends.
- Completar ícones em navegação, ações, painéis e conteúdos onde ajudem a identificar ação, tipo de arquivo, exemplo, lição ou recurso.
- Manter rótulos textuais; ícones não substituem nomes ou nomes acessíveis.
- Usar cobre/laranja como cor de destaque comum, mantendo variações para temas claro e escuro.
- Harmonizar fundo, superfícies, bordas e texto entre os frontends.
- Preservar cores próprias de sintaxe e estados de erro, alerta e sucesso.
- Usar, no tema claro padrão, destaque `#c2410c`, hover `#9a3412`, superfície de destaque `#fff7ed`, fundo `#ffffff`, superfície `#f8f8f8`, borda `#d4d4d4`, texto `#1f1f1f` e texto secundário `#595959`.
- Usar, no tema escuro padrão, destaque `#fb923c`, hover `#fdba74`, superfície de destaque `#2a1d17`, fundo `#1f1f1f`, superfície `#181818`, borda `#3c3c3c`, texto `#d4d4d4` e texto secundário `#9d9d9d`.
- Preservar a seleção clara `#ffedd5` e a pintura de seleção atrás da sintaxe introduzida em `origin/main` (`e5f6980`); preservar também a seleção escura atual.
- Manter os demais temas selecionáveis da IDE intactos; a atualização vale para o tema padrão.

## Escopo

- IDE desktop: completar o catálogo/reuso dos ícones e aplicar ícones semânticos às telas e controles que ainda dependem de glifos ou texto sem representação visual.
- Playground: usar a mesma linguagem de ícones nas ações, navegação, painéis, listas de arquivos, exemplos e lições.
- Cores: harmonizar a paleta padrão clara/escura nos arquivos de tokens do desktop e do Playground sem mexer nos presets alternativos.

## Fora do escopo

- Trocar a identidade da marca por azul.
- Decorar conteúdo sem significado funcional ou categoria clara.
- Remover rótulos ou mudar comportamento, navegação, atalhos e execução.
- Alterar código/fundo da seleção de texto atualizado na `main`.

## Validação

- Conferir visualmente IDE e Playground em claro e escuro.
- Conferir contraste de texto/ícones de ação contra as superfícies e estados.
- Confirmar que seleção de texto continua atrás da sintaxe no Playground.
- Compilar o frontend desktop e servir o Playground localmente; não alterar os presets alternativos.
