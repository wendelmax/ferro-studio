# Programa multi-projeto (estilo solução do Visual Studio)

## Intenção

Permitir que um **programa** seja composto por vários **projetos**, com referências
entre eles, como uma solução do Visual Studio. Um projeto de tela pode consumir
projetos biblioteca: uns separam regras e tipos, outros agrupam sprites, sons e
fontes. Jogos 2D já têm tipo de projeto próprio (`Tipo="Jogo"`, ADR 0022, Fase 1
implementada na `main` atual) e passam a participar do `.programa` nesta entrega,
inclusive como projeto de partida, com a janela 2D e os recursos vindos das
bibliotecas. Jogos simples e scripts de console continuam como `.fer` avulsos.
CLI elaborada fica para a issue #387. O objetivo didático é ensinar organização
e reutilização sem exigir registro de pacotes, rede ou ferramentas externas.

Este documento registra o desenho arquitetural. Nenhuma implementação é feita
antes da aprovação.

## Estado atual e restrições

- A IDE abre **uma raiz porvez** no Explorador. O backend registra várias raízes
  (`WorkspaceState` com `HashMap` de IDs e `cap_std::fs::Dir`, em
  `apps/desktop/src-tauri/src/workspace.rs:1191-1275`), mas
  `apps/desktop/src/workspace/explorer.ts:71` mantém um único `workspaceState`.
- Leitura/escrita passam por `checked_file`, que impede sair da raiz e seguir
  symlinks (`workspace.rs:2473-2479`).
- O manifesto atual é `.ferproj`, com raiz `<Projeto>`; aceita `Tipo="Desktop"`
  (padrão, com `JanelaInicial`) e `Tipo="Jogo"` (com `Entrada` e `<Janela>`),
  conforme ADR 0022 Fase 1, já implementada na `main` atual
  (`crates/ferro-tela/src/project.rs`, PRs #384 e #386). Esta entrega renomeia a
  extensão para `.projeto` e acrescenta bibliotecas, sem remover o tipo Jogo.
- Já existe um tipo de projeto chamado “programa” na interface: a opção cria uma
  pasta só com `principal.fer`, sem manifesto (`workspace.rs:3093-3164`,
  `explorer.ts:496-529`).
- Um `.fer` é analisado e executado como um único programa; a HIR usa spans de
  bytes relativos a uma fonte. Não há módulos entre projetos do usuário.
- A execução de telas copia o projeto para uma pasta temporária e substitui os
  textos das abas abertas (`screen_app.rs:113-129`).
- Os exportadores Cargo geram **um único `[package]`**
  (`workspace.rs:2704-2744`, `crates/ferro-rust/src/screen.rs:314-328`). O
  serviço Cargo já entende workspaces para descoberta de binários
  (`ferro-service/src/cargo_project.rs:97-218`).
- O playground web não tem workspaces, manifestos nem Cargo; trabalha com abas
  em memória e arquivos via File System Access API.
- A spec/plano ainda não commitados de fechamento e autosave
  (`docs/superpowers/specs/2026-11-30-close-work-autosave-design.md`) define
  “Fechar solução” como sinônimo de fechar a raiz única e coloca multi-raiz fora
  de escopo.

## Objetivos

1. Um arquivo de programa explicita os projetos que o compõem e qual é o projeto
   de partida.
2. Um projeto declara referências a outros projetos; as referências formam um
   grafo acíclico, resolvido por caminho dentro da raiz do programa.
3. Bibliotecas de lógica expõem funções e tipos com namespace próprio.
4. Bibliotecas de recursos expõem **constantes tipadas geradas** a partir de um
   inventário no manifesto, e empacotam os arquivos na exportação.
5. Executar, depurar, analisar e exportar um programa considera as referências,
   sem mudar os fluxos de um projeto isolado.
6. A interface mostra o programa, seus projetos e as referências no Explorador.

## Não objetivos

- Registro, versão semver, cache de pacotes ou bibliotecas `.ferlib`
  (alternativa C, abaixo).
- Referências entre programas distintos, dependências remotas ou download.
- Nova sintaxe de importação (`use`) na primeira versão: o código usa nome
  qualificado, como já faz com `Matematica` e `Texto`.
- Suporte multi-projeto no playground web nesta entrega.
- `CLI elaborado` nesta entrega: jogos 2D passam a ser membros de primeira
  classe do `.programa`, mantendo o funcionamento isolado; jogos simples e
  scripts de console continuam como `.fer` avulsos. A exportação Rust/Macroquad
  de jogos dentro do workspace e a CLI elaborada ficam para a issue #387.
- Mesclagem de mudanças, controle de versão embutido ou edição colaborativa.

## Anti-objetivos

- Fazer do `.programa` um segundo workspace independente, com raiz própria
  fora do projeto aberto.
- Obrigar o aluno a instalar Rust para executar um programa Ferro com
  bibliotecas Ferro.
- Tornar “programa” sinônimo de arquivo `.fer` nas mensagens e na ajuda.

## Abordagens consideradas

### A. `.programa` + referências de projeto por caminho (escolhida)

Um manifesto de programa lista projetos por caminho relativo e nomeia o projeto
inicial. Cada projeto declara suas próprias referências pelo nome do projeto.
Bibliotecas são projetos Ferro com `Tipo="Biblioteca"` e finalidade. Na VM as
fontes entram como módulos de um único programa; na exportação, um workspace
Cargo com um crate por projeto.

**Vantagens:** explicitude estilo Solution Explorer, operação offline, reuso do
parser de marcação, da HIR, do supervisionamento Cargo e dos testes existentes.
**Custos:** exige spans com identificação de arquivo, resolução de grafo e
geração de símbolos a partir do inventário de recursos.

### B. Pasta-convenção, sem manifesto de programa

Qualquer pasta com vários `.projeto` dentro seria um programa; referências
inferidas por varredura ou nome.

**Vantagem:** nenhum formato novo. **Custo:** raiz ambígua, dependências
implícitas, colisão de nomes, nenhum projeto de partida declarado e nenhuma
equivalência real com solução do Visual Studio.

### C. Bibliotecas empacotadas e versionadas

Cada biblioteca viraria um artefato `.ferlib` com versão; projetos referenciariam
por nome e versão, com cache local ou registro.

**Vantagem:** reutilização entre programas. **Custo:** semver, empacotamento,
confiança e distribuição — infraestrutura grande demais para o objetivo
pedagógico. A opção A deixa esse caminho aberto no futuro.

**Escolha: A.** B não entrega o modelo de solução que foi pedido; C antecipa
infraestrutura sem necessidade imediata.

## Decisões

As decisões marcadas como **(usuário)** foram tomadas por quem pediu o
trabalho. As demais são decisões técnicas deste desenho.

### 1. Nomes e formatos

**(Usuário)** O manifesto do contêiner é `.programa`; o manifesto de projeto
passa a ser `.projeto` (antes `.ferproj`).

- O `.programa` usa a mesma marcação pseudo-XAML dos demais manifestos:

  ```xml
  <Programa Nome="Aventura" Formato="1" ProjetoInicial="App">
      <Projeto Nome="App" Caminho="App/app.projeto" />
      <Projeto Nome="Regras" Caminho="Regras/regras.projeto" />
      <Projeto Nome="Sprites" Caminho="Sprites/sprites.projeto" />
  </Programa>
  ```

- `Nome` em `<Projeto>` é a **chave estável** de referência: identificador ASCII
  (`[A-Za-z_][A-Za-z0-9_]*`), único no programa. O `Nome` dentro do `.projeto`
  continua sendo o nome de exibição e pode conter espaços e acentos.
- `Caminho` é relativo à pasta do `.programa`, sem `..`, sem componente absoluto,
  sem symlink no manifesto nem em qualquer diretório intermediário. O arquivo
  apontado precisa existir e ter a raiz `<Projeto>`.
- `ProjetoInicial` é a chave de um projeto executável (`Desktop` ou `Jogo`).
  Bibliotecas não podem ser projeto inicial.
- **(Decisão técnica)** A raiz aberta contém no máximo um `.programa`. Mais de um
  arquivo `.programa` na raiz é erro de validação, com a lista dos arquivos
  encontrados; não há escolha de programa ativo por sessão.
- O `.projeto` ganha filhos `<Referencia Projeto="Chave" />`; repetição é erro e
  uma referência a chave inexistente é erro com sugestão de nome próximo.
- O ADR 0023 evitou `.projeto` por ser uma extensão genérica no sistema
  operacional. Mitigação adotada: associar a extensão ao ícone do Ferro Studio
  nos instaladores, manter `<Projeto>` como marca de identidade no conteúdo e
  rejeitar arquivos com raiz diferente com mensagem específica. Como `.ferproj`
  nunca foi publicado em versão lançada, não há janela de migração: a troca é
  direta, inclusive nos testes e fixtures do repositório.

- **(Decisão técnica)** A opção antiga “Programa” do diálogo de Novo Projeto
  passa a se chamar **“Programa simples (um arquivo)”**. Pastas com
  `principal.fer` e sem `.programa` continuam abrindo e executando como antes;
  um programa de um projeto não precisa de manifesto novo.

### 2. Grafo de referências

- O carregador de programa fica em `ferro-service` (módulo novo, por exemplo
  `programa.rs`) e devolve um `Programa` com projetos em ordem topológica.
- Referências são **transitivas**: se `App` referencia `Regras`, e `Regras`
  referencia `TextoUtil`, o aplicativo vê os dois namespaces.
- Ciclos são erro de análise, com o caminho do ciclo na mensagem.
- Um projeto pode pertencer a apenas um `.programa` por sessão; o mesmo projeto
  referenciado por dois projetos do programa é carregado uma única vez.
- Nomes de namespaces seguem a chave do projeto, não o nome de exibição.
- **(Decisão técnica)** Uma chave igual a namespace embutido (`Matematica`,
  `Texto`, `Util`, `Tipos`, `Calendario`, `Arquivos`, `Json`, `Internet`,
  `Graficos`, `Teclado`, `Mouse`, `Sons`, `Telas`, `Opcao`, `Resultado`) é erro de
  validação, com sugestão de chave diferente; embutidos têm precedência. Um
  símbolo local com o mesmo nome da chave é permitido: sem qualificador ele
  resolve para o local, e `Chave.simbolo` resolve sempre para o projeto.
- Um projeto isolado (sem `.programa`) continua funcionando exatamente como hoje.

### 3. Tipos de projeto e bibliotecas

- **(Usuário)** Nesta primeira entrega, o valor novo é `Biblioteca`. O
  validador aceita `Desktop` (padrão), `Jogo` da Fase 1 do ADR 0022 e
  `Biblioteca`. Um `.programa` aceita os três: jogos são executáveis de primeira
  classe, com `Entrada` e `<Janela>` preservados, e podem consumir bibliotecas de
  lógica e de recursos; jogos simples continuam como `.fer` avulsos.
- `ProjetoInicial` pode ser `Desktop` ou `Jogo`. Biblioteca não é elegível.
- Biblioteca exige `Finalidade`:
  - `Logica`: funções, registros, enuns e constantes em arquivos `.fer`; sem
    `inicio`, sem `JanelaInicial` e sem execução direta.
  - `Recursos`: inventário de arquivos em `<Recurso ... />`, com `.fer`
    opcional para funções auxiliares.
- Outros valores de `Finalidade` (`Audio`, `Dados`, `Telas`) ficam para depois;
  um valor desconhecido é erro, não é silenciosamente ignorado.
- Biblioteca de lógica não pode referenciar um projeto executável (`Desktop`
  ou `Jogo`). Biblioteca de recursos pode referenciar biblioteca de lógica.
- `ProjetoInicial` do tipo `Jogo` usa `Entrada` como fonte e `<Janela>` como
  configuração da janela 2D; as regras de referência e de recursos são iguais às
  do projeto Desktop.

### 4. Biblioteca de recursos e constantes tipadas

**(Usuário)** O aluno acessa recursos por constantes geradas, não por caminho
escrito à mão.

```xml
<Projeto Nome="Sprites do App" Tipo="Biblioteca" Finalidade="Recursos">
    <Recurso Nome="jogador" Arquivo="recursos/sprites/jogador.png" Tipo="Imagem" />
    <Recurso Nome="vitoria" Arquivo="recursos/sons/vitoria.wav" Tipo="Som" />
</Projeto>
```

- `Nome` vira uma constante no namespace da biblioteca: `Sprites.jogador` e
  `Sprites.vitoria`. O nome é verificável em tempo de análise e aparece no
  autocompletar, sem arquivo `.fer` gerado em disco.
- `Tipo` aceito na primeira versão: `Imagem` e `Som`; `Fonte` fica para depois.
- O arquivo precisa existir dentro da pasta do projeto, sem `..` e sem symlink.
- **(Decisão técnica)** A constante tem tipo `Recurso(Imagem)` ou `Recurso(Som)`
  na HIR (`Type::Resource`) e valor opaco `Value::Resource` na VM. Ela é passada
  diretamente a `Graficos.carregar_imagem` e `Sons.carregar_som`, que passam a
  aceitar tanto o valor tipado quanto a `cadeia` de caminho usada hoje. Não entra
  um novo modelo de desenho na linguagem.
- Na exportação, `Type::Resource` mapeia para `&'static str` no Rust gerado, pois
  os geradores atuais de `Graficos`/`Sons` recebem caminho. Cada constante vira
  uma constante Rust no crate da biblioteca, com o arquivo copiado para o pacote
  gerado e referenciado por caminho empacotado (`include_bytes!` para `Imagem`,
  cópia do arquivo para `Som`).
- Recurso sem referência declarada no projeto consumidor gera erro que aponta a
  `<Referencia>` faltante.

### 5. Análise, spans e VM

- A HIR passa a identificar a fonte de cada span (por exemplo `SourceId` ao lado
  do offset de bytes). Diagnósticos de projetos diferentes precisam dizer de
  qual arquivo e projeto vieram; a interface abre o arquivo correspondente ao
  clicar no diagnóstico.
- A análise de um projeto inclui as fontes das bibliotecas alcançáveis pelo
  grafo. Bibliotecas são lowering uma única vez por programa.
- Nomes qualificados (`Regras.calcular`, `Sprites.jogador`) são resolvidos pelo
  grafo. Não há palavra-chave nova na linguagem nesta entrega.
- A compilação para bytecode reúne os módulos em um único programa executável,
  mantendo o mapa de origem por arquivo para breakpoints e inspeção.
- **(Decisão técnica)** O projeto executável contribui com todos os `.fer` da
  sua pasta, recursivamente, exceto os dentro de `recursos/`. Pares
  `.design`/`.fer` continuam sendo ligados pelo nome como hoje. Símbolos
  duplicados entre arquivos do mesmo projeto são erro de análise.
- O depurador passa a identificar pontos de parada por `(arquivo, linha)`; o
  estado inspecionado continua o mesmo de hoje.

### 6. Execução

- **Programa Ferro:** Executar usa o `ProjetoInicial`. Se for `Desktop`, abre a
  `JanelaInicial`; se for `Jogo`, executa `Entrada` na VM com a janela 2D
  descrita por `<Janela>` (`RunOptions.game_window`, já usado em projeto
  isolado).
- **(Decisão técnica)** A execução de um `.programa` com bibliotecas é pela VM e
  pelo `ferro-executor`, sem exigir `rustc`. O comando **Executar como Rust**
  continua disponível como opção explícita quando a toolchain existe e o
  projeto de partida é Desktop: ele usa o workspace exportado (seção 7) e mantém
  o consentimento Cargo atual. Para `Jogo`, a opção aparece desabilitada com a
  mensagem de que a exportação Macroquad ainda não existe (ADR 0022, Fase 2).
- **Programa simples:** continua usando `principal.fer` e o roteamento atual de
  `.fer` (VM ou Rust gerado).
- **Biblioteca selecionada:** Executar mostra mensagem explicando que biblioteca
  não é ponto de entrada e oferece abrir o projeto inicial do programa.
- A raiz do `.programa` é o limite de `Arquivos.*`, do carregamento de recursos
  e da confirmação de Cargo. A cópia temporária feita para telas
  (`screen_app.rs:113-129`) passa a incluir as fontes e os recursos das
  bibliotecas referenciadas.
- A análise de um arquivo `.fer` dentro de um programa usa o grafo para resolver
  referências; arquivos fora de um programa mantêm o comportamento atual.

### 7. Exportação para Cargo

- A exportação de um programa gera um workspace:

  ```text
  Aventura/
    Cargo.toml            # [workspace] members = ["App", "Regras", "Sprites"]
    App/                  # binário: main.rs + recursos da tela
    Regras/               # lib.rs com funções e tipos
    Sprites/              # lib.rs com constantes e arquivos copiados
  ```

- Cada projeto vira um crate. Referências de projeto viram dependências `path`
  no `Cargo.toml` do consumidor, na ordem do grafo.
- O crate principal mantém o gerador existente: Slint para Desktop. Jogo entra
  no workspace como crate de biblioteca com as fontes e os recursos copiados,
  mas sem binário Macroquad nesta entrega; `ferro ajuda` e a IDE informam que a
  execução Rust de jogos depende da Fase 2 do ADR 0022. CLI elaborado fica para
  a issue #387.
- Bibliotecas de lógica usam o gerador de `ferro-rust` em modo biblioteca.
  Bibliotecas de recursos geram constantes tipadas e copiam os arquivos.
- O comando de execução Cargo já suporta workspaces e seleção de binário; a
  seleção continua associada à aba, agora com o projeto de partida como padrão.

### 8. Interface

- Novo tipo de arquivo e filtro: `.programa` (programa) e `.projeto` (projeto).
- O diálogo de criação ganha “Novo programa com projetos”; o modelo cria o
  `.programa`, um projeto inicial e, opcionalmente, bibliotecas de lógica e de
  recursos.
- O Explorador mostra o programa como raiz, os projetos como nós e, dentro de
  cada projeto, a árvore de arquivos atual (`groupScreens` continua valendo).
  Referências aparecem como subdivisão do nó do projeto, com comando para
  adicionar ou remover.
- A barra de execução mostra o projeto de partida e permite trocá-lo para a
  sessão sem editar o manifesto.
- Comandos de fechamento: “Fechar programa” fecha a raiz inteira; “Fechar
  projeto” remove da sessão as abas daquele projeto e esconde sua árvore, sem
  apagar arquivos nem alterar o `.programa` (remover do programa é ação
  separada, confirmada).
- A spec de autosave/fechamento ainda não commitada precisa ser atualizada:
  “Fechar solução” vira “Fechar programa” e “Fechar projeto” deixa de ser
  sinônimo da raiz única.
- Preferências por workspace (`preference_key`) continuam ligadas à raiz do
  programa; não são criadas chaves por projeto nesta entrega.

### 9. Linha de comando

- `ferro novo --programa <pasta>` cria `.programa` e o projeto inicial;
  `ferro novo --biblioteca <pasta>` cria um projeto biblioteca.
- `ferro validar <arquivo.programa>` valida manifestos, grafo, nomes, caminhos e
  inventário de recursos; `ferro validar <pasta>` continua valendo.
- `ferro executar <arquivo.programa> [--projeto <chave>]` roda o projeto de
  partida, com opção de escolher outro projeto executável.
- `ferro formatar` aceita `.programa` e `.projeto` além de `.fer`, `.design` e
  `.rs`.
- `ferro exportar-cargo <arquivo.programa> <pasta>` gera o workspace Cargo.

### 10. Segurança

- Todo caminho do grafo e do inventário é validado dentro da raiz do programa,
  sem `..`, sem absoluto e sem symlinks; a validação é repetida no backend antes
  de cada operação, como já feito para Cargo (ADR 0006).
- `Arquivos.*` recebe como raiz a pasta do programa, não a do projeto isolado.
- Bibliotecas não recebem permissões próprias: o projeto executável declara
  `Permissoes`, e o programa inteiro roda com esse conjunto. Uma biblioteca que
  usa serviço não declarado pelo consumidor gera erro com a mesma correção rápida
  de hoje.
- Cargo continua sem sandbox e com consentimento explícito; o aviso passa a
  citar o workspace gerado.

### 11. Documentação e compatibilidade

- Emendar ADR 0023: `.ferws` vira `.programa`; `.ferproj` vira `.projeto`; registrar
  a ressalva da extensão genérica e a ausência de janela de migração.
- Emendar ADR 0018 e ADR 0022: extensão `.projeto`, novos filhos `<Referencia>` e
  `<Recurso>`, `Tipo="Biblioteca"`, `Finalidade`. A ADR 0022 mantém o status
  `Aceita; Fase 1 implementada` e o `Tipo="Jogo"` com `<Janela>`; registrar que
  jogos agora participam de `.programa` por VM, e que a exportação Macroquad em
  workspace e a CLI elaborada ficam para a issue #387.
- Novo ADR para o modelo de programa multi-projeto, referenciando este desenho.
- Atualizar README, ARQUITETURA, FERRO-RUST, UX e textos de ajuda.
- Renomear extensão em constantes, filtros, mensagens, fixtures e testes
  (`MANIFEST_EXTENSION`, `workspace.rs`, `ferro-cli`, `ferro-executor`,
  `ferro-service`, `ferro-tela`, testes Rust e testes do frontend).
- Nenhuma leitura de `.ferproj` como alias antigo: a extensão nunca saiu numa
  versão publicada. Abrir `.ferproj` gera mensagem de renomeação.

## Ajuda e arquivos Ferro avulsos

**(Usuário)** Arquivos `.fer` avulsos continuam sendo a forma normal para coisas
simples — exercícios, testes rápidos, jogos com `Graficos` e scripts de console.
Abrir, criar, editar e executar um `.fer` fora de um `.programa` não muda e não
cria nenhum manifesto automaticamente. Um `.programa` é para projetos complexos:
nesta entrega, aplicativos Desktop; depois, jogos e CLI elaborados.

O modelo é explicado **dentro da ajuda da IDE**, não só em documentação externa.
A ajuda já é carregada sob demanda a partir de
`apps/desktop/src/help-assets/topicos/**` (`help.ts:17-23`) e tem mapeamento
contextual por palavra-chave em `help-navigation.ts`. A primeira entrega acrescenta
uma seção de projetos com artigos curtos, em português, um conceito por página:

- **Arquivo Ferro avulso (`.fer`):** quando usar, como executar e quando vale a
  pena criar um programa.
- **Programa (`.programa`):** o que é o todo executável, o que não é (não é um
  arquivo de código) e como abrir.
- **Projeto (`.projeto`):** pasta com manifesto; Desktop e Biblioteca; o que
  significa ser o projeto de partida.
- **Referência:** como um projeto usa outro, por que a ordem não importa e o que
  acontece quando a referência falta ou forma ciclo.
- **Biblioteca de lógica e de recursos:** diferença entre funções/tipos e
  inventário de sprites, sons e fontes.
- **Constante de recurso:** `Sprites.jogador` é gerada a partir do manifesto, não
  escrita como caminho; como usar com `Graficos` e `Sons`.
- **Jogos e CLI elaborados:** texto explícito de que `Tipo="Jogo"` funciona em
  projeto isolado e dentro de `.programa`, inclusive como projeto de partida,
  com bibliotecas de lógica e recursos; jogos simples continuam como `.fer`
  avulsos; a exportação Rust de jogos e a CLI elaborada ficam para a issue
  #387.

Cada artigo segue o padrão visual dos tópicos existentes e inclui um exemplo
pequeno verificável. Os textos também entram em `ferro ajuda` na CLI e são
linkados a partir das mensagens de erro relevantes (por exemplo, referência
ausente e chave que colide com namespace embutido). F1 sobre termos como
`Programa`, `Projeto`, `Referencia` e `Biblioteca` abre o artigo correspondente.

## Verificação

- Testes do parser/validador: `.programa` válido e inválido; `Caminho` com `..`,
  absoluto e symlink; chave duplicada; referência ausente; referência repetida;
  `ProjetoInicial` inexistente; biblioteca como projeto inicial.
- Testes do grafo: ordem topológica, referência transitiva, ciclo, projeto
  referenciado duas vezes carregado uma vez.
- Testes de diagnóstico com múltiplas fontes: erro em biblioteca aponta arquivo
  e projeto corretos; clique no diagnóstico abre o arquivo.
- Testes de VM: chamada a função de biblioteca, uso de `Sprites.jogador`,
  breakpoint em arquivo de biblioteca, erro de recurso sem referência, jogo como
  `ProjetoInicial` com `<Janela>` e sprite vindo de biblioteca.
- Testes de exportação: workspace Cargo com três crates, dependências `path`,
  constantes e arquivos copiados; execução do binário principal.
- Testes Tauri/frontend: abrir `.programa`, expandir projetos, adicionar
  referência, trocar projeto de partida, fechar projeto sem apagar arquivos.
- Testes de CLI: criar, validar, executar, formatar e exportar um programa.
- Testes da ajuda: cada artigo novo carrega, os exemplos compilam e executam, e
  F1 nos termos do modelo abre o tópico correto.
- Regressão: todos os fluxos atuais de programa simples, `.projeto` isolado,
  tela, jogo (`ferro novo --jogo`, manifesto com `<Janela>`, execução da janela
  2D) e Cargo continuam passando após a renomeação da extensão.

## Entregas sugeridas

1. Formatos e grafo: `.programa`, `.projeto`, validação, referências, ADRs e
   renomeação da extensão.
2. HIR/VM multi-fonte: `SourceId`, namespaces, resolução transitiva e
   diagnósticos com arquivo de origem.
3. Biblioteca de lógica: execução, depuração e CLI de ponta a ponta.
4. Biblioteca de recursos: inventário, constantes tipadas e carregamento na VM.
5. Exportação Cargo em workspace, incluindo empacotamento de recursos.
6. Interface: Explorador, criação, referências, projeto de partida e comandos de
   fechamento; atualização da spec de autosave.
7. Ajuda integrada: artigos de conceitos, exemplos verificáveis, F1 e textos de
   erro linkados; documentação e testes de regressão.

## Respostas à revisão de implementador

A revisão levantou seis pontos que mudariam o plano. Cinco foram decididos aqui:

1. **Execução:** VM/`ferro-executor` por padrão; “Executar como Rust” vira opção
   explícita sobre o workspace exportado (seção 6).
2. **Constante de recurso:** `Type::Resource` na HIR e `Value::Resource` na VM;
   `carregar_imagem` e `carregar_som` aceitam o valor tipado e a `cadeia`
   antiga; Rust gerado mapeia para `&'static str` (seção 4).
3. **Colisão de nomes:** chaves não podem ser namespaces embutidos; símbolo local
   pode ter o mesmo nome e o qualificador decide (seção 2).
4. **Fontes do projeto executável:** todos os `.fer` da pasta, exceto
   `recursos/` (seção 5).
5. **Vários `.programa` na mesma raiz:** erro de validação; uma raiz, um
   programa (seção 1).

6. **Tipo Jogo:** **(Usuário)** entra no `.programa` nesta entrega, inclusive
   como projeto de partida. A exclusão anterior do desenho veio apenas do fato
   de a implementação da Fase 1 do ADR 0022 ainda não estar mesclada; como já
   está, `Tipo="Jogo"`, `Entrada` e `<Janela>` são preservados e integrados ao
   grafo. A exportação Rust/Macroquad segue para a issue #387.

7. **Jogo como projeto de partida:** **(Usuário)** o executor usa a VM com a
   janela 2D e os limites de raiz do `.programa`; a opção “Executar como Rust”
   fica indisponível para jogos até existir o gerador Macroquad.

Não restam perguntas em aberto para o implementador.

## O que fica para o implementador

- A palavra-chave ou sintaxe de importação não entra nesta entrega; o nome
  qualificado é suficiente. Se uma entrega futura adicionar `use`, ela deve
  conversar com a ponte para Rust e com os nomes dos crates gerados.
- A representação exata de `SourceId`, a estrutura do `Programa` em Rust e os
  nomes dos módulos em `ferro-service` são escolhas de implementação.
- A forma de renderizar referências no Explorador (selo, nó filho ou painel) é
  escolha da interface, desde que a ação de adicionar referência continue
  acessível por teclado.
- O suporte a `Fonte`, `Audio` e `Dados` como finalidades ou tipos de recurso
  fica para uma entrega posterior, sem mudar o formato aqui definido.
