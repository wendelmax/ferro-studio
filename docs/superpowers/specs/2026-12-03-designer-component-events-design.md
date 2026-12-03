# Criar eventos de componentes pelo menu contextual

## Intento

Dar acesso rápido aos eventos suportados por cada controle visual, permitindo ao aluno criar o handler correspondente sem sair da árvore Estrutura.

## Objetivos e limites

- Exibir uma ação por evento declarado no esquema do componente ou da janela.
- Reutilizar o fluxo existente que liga o atributo, abre ou cria o code-behind e posiciona o cursor.
- Manter a ação do evento padrão e o duplo clique atuais.
- Não inventar eventos nem alterar a assinatura definida pelo compilador.

## Abordagens

- Listar eventos do componente diretamente no menu: ações explícitas e imediatas; menus podem ficar maiores em componentes com muitos eventos. **Escolhida** porque o menu já é contextual e não tem suporte a submenus.
- Abrir a aba Eventos: menu curto, mas exige outro passo e não cria o handler atualmente.
- Manter só o evento padrão: simples, mas impede descoberta e criação rápida dos demais eventos existentes.

## Restrições e decisão

Os nomes vêm dos atributos `type: event` no esquema. O shell aceita um nome de evento opcional em `createHandler`; sem nome explícito, continua usando `defaultEvent`, preservando o duplo clique. Eventos sem valor definido recebem o nome sugerido pelo fluxo atual.
