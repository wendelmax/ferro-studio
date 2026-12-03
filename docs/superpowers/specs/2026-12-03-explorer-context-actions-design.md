# Menus contextuais do Explorador

## Intento

Dar acesso por botão direito às ações relevantes do item selecionado no Explorador e remover o menu genérico de navegação do navegador na IDE.

## Objetivos e limites

- Criar menus específicos para arquivos, pastas, projetos, telas e referências.
- Reutilizar fluxos atuais de abrir, criar, renomear, excluir, fechar e referenciar.
- Mostrar menu customizado somente em itens com ações relevantes.
- Preservar o menu nativo de edição em campos de texto, seletores e áreas editáveis.
- Manter botões visíveis existentes e ativação por teclado.
- Não adicionar ações destrutivas sem os diálogos atuais de confirmação.

## Abordagens

- Menu único genérico para todos os itens: simples, mas oferece ações inválidas e não explica a diferença entre tipos. Rejeitada.
- Menu contextual especializado por tipo: reutiliza ações específicas e mantém os itens relevantes. **Escolhida**.
- Preservar o menu genérico do navegador em toda a IDE: rejeitada porque expõe avançar, voltar e recarregar, que não fazem sentido no app desktop.

## Restrições e decisão

O Explorer já implementa diálogos e operações de arquivo, tela, projeto e referência. As entradas do menu chamarão esses mesmos fluxos. O menu genérico do navegador será suprimido globalmente, exceto em alvos editáveis, cujas opções de copiar/colar continuam úteis. O menu customizado será instalado apenas nos itens da árvore que tenham ações.
