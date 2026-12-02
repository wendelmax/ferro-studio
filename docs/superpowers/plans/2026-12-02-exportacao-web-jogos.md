# Plano: exportação Web de jogos Ferro

**Issue:** #401
**Plano:** aprovado pelo usuário em 2026-12-02
**Design aprovado:** `docs/superpowers/specs/2026-12-02-exportacao-web-jogos-design.md`

## Objetivo

Adicionar exportação de jogos Ferro para WebAssembly, mantendo o caminho nativo atual e executando o ciclo `iniciar` / `atualizar` / `desenhar` em runtime cooperativo de navegador.

## Etapa 1 — Mapear os limites atuais e preparar testes de contrato

1. Inspecionar APIs públicas de exportação do projeto/programa, resolução de recursos, codegen de funções e registro de comandos CLI/Tauri.
2. Criar testes para validação do ciclo: ausente, incompatibilidade de nome/visibilidade/quantidade/tipos/retorno, estado inconsistente e assinatura válida.
3. Definir diagnósticos estáveis em português e o ponto de validação reutilizado por CLI e IDE.

**Aceite:** testes de contrato falham antes da implementação e identificam claramente assinatura esperada e encontrada.

## Etapa 2 — Gerar código cooperativo Web

1. Adicionar uma estratégia de codegen específica do alvo Web para funções Ferro `async`, preservando o codegen síncrono existente.
2. Garantir propagação de `.await` entre chamadas Ferro e adaptar operações bloqueantes suportadas (`Util.aguarde`, teclado e mouse) para futuras cooperativas.
3. Criar runtime Web separado, sem thread, canal síncrono, `Mutex` ou `Condvar`; manter e redesenhar o último quadro enquanto uma operação cooperativa aguarda.
4. Ligar o runtime ao ciclo validado; converter/ajustar utilitários de áudio e desenho necessários para o Coletor.

**Aceite:** testes unitários cobrem yield de quadro para espera e entrada, e verificam preservação do último quadro; testes garantem que o módulo Web não depende do runtime nativo baseado em threads.

## Etapa 3 — Exportador e empacotamento

1. Implementar exportação de uma pasta de programa para um projeto Cargo Web, resolvendo código e recursos a partir da raiz do `.programa`.
2. Gerar `index.html`, loader Miniquad fixado/local, Rust gerado, recursos estáticos por `include_bytes!`, script `construir-web.sh` e `dist/`.
3. Adicionar `ferro exportar-web <pasta-raiz-do-programa> <destino>` com erros de uso, validação e IO claros.
4. Testar arquivos gerados, paths com espaços, recursos ausentes e limpeza/atualização do destino conforme convenções atuais dos exportadores.

**Aceite:** teste de integração gera estrutura compilável e inclui recursos sem depender de arquivos do projeto em runtime.

## Etapa 4 — Projetos de exemplo e IDE

1. Atualizar o modelo Jogo 2D para declarar o contrato de ciclo com estado explícito.
2. Migrar o Coletor para `iniciar`, `atualizar(estado, delta)` e `desenhar(estado)`; manter `inicio()` nativo chamando o mesmo trio e aguardando aproximadamente 16 ms.
3. Expor a operação de exportação no serviço e comando Tauri; adicionar ação “Exportar Web” para raiz `.programa` compatível.
4. Adicionar testes de serviço/UI para habilitação, seleção de destino, erros e invocação do comando.

**Aceite:** exportação pela IDE usa o mesmo validador/exportador da CLI e não altera a execução nativa dos jogos.

## Etapa 5 — Ajuda, ADR e CI de navegador

1. Documentar ciclo, requisito de target WASM, build e execução servida por HTTP, limitações e troubleshooting na ajuda CLI/IDE.
2. Atualizar ADR 0022, marcando a Fase 4 entregue e registrando a decisão de runtime cooperativo.
3. Estender CI com target `wasm32-unknown-unknown`, build dos projetos exemplo e servidor HTTP local.
4. Rodar os exemplos no navegador headless disponível/configurado pelo CI e verificar canvas e evidência de desenho; registrar comandos de reprodução local.

**Aceite:** CI valida compilação WASM e execução no navegador do modelo e do Coletor; ajuda e ADR descrevem o fluxo real.

## Revisão final

- Rodar `cargo fmt --all --check`, testes focados, `cargo clippy` nos crates alterados, testes/build da IDE afetada e os comandos de build WASM/browser.
- Revisar o diff para garantir que Rust gerado só muda comportamento no alvo Web e que nenhum artefato gerado depende de caminhos locais do aluno.
- Fazer revisão técnica do diff, corrigir achados, criar PR separado para #401 com `Closes #401` e aguardar CI/revisão antes de considerar a issue concluída.

## Riscos e pontos de controle

- A conversão async do codegen é a maior etapa; manter estratégia isolada por alvo e cobrir chamadas aninhadas antes de ampliar o runtime.
- WebAudio pode exigir gesto do usuário; verificar comportamento dos sons do Coletor nos navegadores de CI e documentar restrições concretas.
- O loader precisa corresponder à versão Macroquad fixada e permanecer local/pinado no pacote exportado.
- Playwright pode não estar disponível no pipeline Rust atual; confirmar o mecanismo de navegador headless durante a implementação e adicionar dependência explícita ao job, sem acoplar a IDE inteira ao exportador.
