# Plano entregue: ajuda contextual adaptativa

## Entregas

- **Preferências e Explorador — issue #343, PR #344:** níveis Complete,
  Reduced e Off; estado essencial separado da orientação; dispensa restaurável.
- **Estados vazios — issue #346, PR #350, e issue #358, PR #359:** orientação
  adaptada nos painéis Testes e Depuração. Começar e Aprender já fazem parte da
  aba inicial, então não foi adicionado um walkthrough redundante.
- **Diagnósticos didáticos — issue #351, PR #352:** explicações por código
  conhecido da Ferro, mantendo mensagem técnica e navegação à origem.
- **Supressão após uso — issue #354, PR #355:** o CTA “Ver exercícios” deixa de
  aparecer depois de usado; a explicação continua disponível e Configurações
  restaura o CTA.
- **Acessibilidade e telas estreitas — issue #356, PR #357:** `hidden` respeitado
  no estado vazio de Testes, explicações associadas por `aria-describedby`,
  foco visível, contraste no foco/hover e quebra de mensagens longas.

## Regras adaptativas

- A preferência manual Complete/Reduced/Off continua prevalecendo.
- O único sinal automático persistido é o uso explícito do CTA de exercícios.
- Sucesso de execução, atalhos e tempo de uso não são usados como proxy de
  proficiência. Erros, avisos e explicações de diagnóstico não são suprimidos.
- Preferências e sinais ficam no dispositivo e podem ser restaurados em
  Configurações.

## Limitações registradas

- Diagnósticos de `rustc` permanecem técnicos; o catálogo atual cobre códigos
  conhecidos da linguagem Ferro.
- A revisão de acessibilidade foi estática. Não houve sessão manual com leitor
  de tela nem captura manual da IDE em 360 px; essas limitações permanecem
  explícitas para uma validação de produto dedicada.

## Verificação

- `npm ci && npm run build` passou nos PRs de implementação.
- Os PRs foram integrados por squash após o CI multiplataforma ficar verde.
- Testes automatizados foram executados pelo CI; não foram adicionados ou
  executados testes manualmente nesta sessão.
