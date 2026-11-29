# Design: ajuda contextual adaptativa na IDE

## Intenção

Reduzir a carga cognitiva de quem começa a programar sem tornar a IDE ruidosa
para quem já conhece a ferramenta. A orientação aparece junto da tarefa, pode
ser dispensada, e não muda o programa, a linguagem, os comandos nem o layout
essencial.

## Objetivos

- Manter editor e ações essenciais disponíveis em todos os níveis de ajuda.
- Oferecer orientação **Completa**, **Reduzida** ou **Desativada** e permitir
  dispensar e restaurar dicas específicas.
- Evoluir depois para empty states acionáveis, tours opcionais e diagnósticos
  didáticos com detalhe técnico expansível.
- Usar sinais de familiaridade por recurso, sem inferir uma habilidade global.

## Fora de escopo

- Um modo rígido Iniciante/Pro que altere recursos ou arquivos.
- Ocultar erros, avisos importantes ou informações técnicas necessárias.
- Telemetria, perfil de habilidade, sincronização na nuvem ou preferências
  gravadas no `.trabalho`.
- Alterar agora os comandos, a estrutura dos painéis ou a aparência geral da IDE.

## Abordagens consideradas

1. **Tour modal obrigatório na primeira execução.** É simples de implementar,
   mas interrompe o primeiro uso e tende a ensinar uma sequência que pode não
   corresponder à tarefa do usuário.
2. **Modo Iniciante/Pro com layouts e recursos diferentes.** Dá uma troca
   rápida, mas mistura nível de ajuda com capacidades da IDE e pode esconder
   controles que a pessoa já espera encontrar.
3. **Revelação progressiva com nível de ajuda e dicas locais dispensáveis.**
   Mantém a mesma IDE, permite ao usuário controlar o ruído e dá suporte perto
   da ação. **Escolhida**, conforme a direção pedida: é previsível, reversível
   e não presume competência.

## Decisões de produto

- A configuração global local terá três níveis: **Completa**, **Reduzida** e
  **Desativada**. Completa é o padrão.
- O nível controla explicações contextuais; não desliga recursos, atalhos,
  diagnósticos ou conteúdo da linguagem.
- Cada dica pode ser dispensada. Configurações terá **Restaurar dicas**.
- Preferência e dispensas ficam no armazenamento local do app, não em arquivos
  do projeto.
- A primeira fatia cobre o estado vazio do Explorador. Ele sempre informa
  **Nenhum projeto aberto** e mantém **Abrir pasta** disponível. Completa mostra
  explicação e atalho; Reduzida mostra uma frase curta; Desativada esconde a
  dica. Dispensar esconde apenas a explicação contextual.
- Nenhum erro ou aviso será automaticamente suprimido. Em uma etapa posterior,
  a explicação simples ficará acima do diagnóstico original, que continuará
  acessível.

## Evolução proposta

1. Preferência de ajuda e primeira dica local no Explorador.
2. Empty states acionáveis e tour opcional na aba inicial.
3. Diagnósticos em linguagem simples, com causa, ação sugerida e detalhe
   técnico recolhível.
4. Supressão automática por recurso: primeira experiência, uso repetido e
   sucesso podem retirar dicas daquele recurso; dispensar e configurações
   prevalecem. Erros continuam visíveis.
5. Revisão de acessibilidade, teclado, leitores de tela, temas e responsividade.

## Critério de sucesso

Uma pessoa iniciante encontra a ação seguinte sem tour obrigatório; uma pessoa
experiente reduz ou desliga explicações sem perder comandos; e qualquer pessoa
consegue restaurar dicas. Os erros permanecem claros e tecnicamente
inspecionáveis.
