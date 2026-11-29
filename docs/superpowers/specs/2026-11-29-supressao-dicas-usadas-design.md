# Design: adaptação após uso de uma orientação

## Sinal

O clique em “Ver exercícios” no painel Testes é prova direta de que a ação já foi
descoberta. Persistir esse sinal localmente, separado da preferência de nível e
da dispensa manual das outras dicas.

## Regra

- No estado vazio e em Complete, mostrar o CTA até que ele seja usado.
- Após o clique, registrar o uso, ocultar o CTA e abrir a lista de exercícios.
- Manter a explicação sobre os casos das lições `.licao`.
- Reduced e Off continuam respeitando seus níveis sem depender do sinal.
- Não inferir proficiência de execuções sem erro, atalhos ou tempo de uso; isso
  poderia ocultar ajuda necessária. Nunca suprimir diagnósticos ou erros.
- “Restaurar dicas e adaptações” limpa dispensa manual e sinais locais.

## Persistência

O sinal fica no armazenamento local do app, sem vínculo com arquivo ou projeto.
Falha de armazenamento afeta apenas a persistência entre sessões.
