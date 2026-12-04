# Configurar o projeto de partida pelo projeto

## Intento

Tirar do painel do Explorador os controles gerais de execução. A execução do programa continua no botão global “Executar”; a escolha de qual projeto inicia passa a ser uma ação do próprio projeto na árvore.

## Abordagens

- Manter o seletor do projeto de partida no Explorador e remover apenas os botões de execução. É a menor mudança, mas deixa a configuração no lugar que o usuário já apontou como inadequado.
- Adicionar “Definir como projeto de partida” ao menu contextual de projetos elegíveis e remover o seletor e os botões de execução dali. Escolhida: mantém a ação junto ao projeto e o botão global como único comando de execução.
- Criar uma página de propriedades de programa. Isso é mais amplo e não existe uma página correspondente hoje.

## Objetivos e limites

- Projetos executáveis não iniciais podem ser definidos como projeto de partida pelo botão direito no item.
- Bibliotecas e o projeto já inicial não exibem a ação.
- O botão global “Executar” continua iniciando o projeto de partida salvo no manifesto.
- A lista “Mostrar projeto fechado” continua acessível no Explorador.
- Este recorte não altera execução Cargo/Rust fora dos controles do Explorador nem remove o suporte interno ao manifesto.

## Restrições

- Usar o menu contextual existente e `api.setProgramaInitial`.
- Não adicionar dependências nem mudar o formato do manifesto.
- Preservar as regras de menu contextual apenas onde há uma ação útil.
