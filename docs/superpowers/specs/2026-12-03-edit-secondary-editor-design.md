# Editar nos dois painéis do editor

## Intento

Permitir que a pessoa edite qualquer uma das abas em uma divisão lado a lado ou empilhada, sem trocar qual aba está ativa no editor principal.

## Objetivos e limites

- Tornar o painel secundário editável.
- Persistir alterações no estado canônico da aba secundária e agendar o autosave pelo ID dessa aba.
- Preservar extensões do estado original, seleção, abas e estado sujo.
- Respeitar bloqueios de edição de arquivos protegidos.
- Manter o painel secundário focado em edição: diagnósticos, execução, designer e comandos globais continuam ligados à aba ativa principal.

## Abordagens

- Substituir `tab.state` pelo estado do editor secundário: simples, mas descartaria extensões do editor principal ao reativar a aba. Rejeitada.
- Aplicar mudanças e seleção do painel secundário ao estado canônico existente da aba: mantém extensões, autosave e estado sujo. **Escolhida**.
- Ativar a aba secundária ao começar a digitar: mantém um editor principal por vez, mas interrompe a edição lado a lado. Rejeitada.

## Restrições e decisão

O editor principal já oferece o pipeline completo da IDE. Para evitar comportamento divergente, o painel secundário oferece edição de texto e gravação, enquanto diagnósticos, execução, designer e estado ativo permanecem no painel principal. Um filtro de transação por aba impede edições em arquivos bloqueados.
