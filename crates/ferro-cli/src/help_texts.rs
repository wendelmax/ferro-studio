/// Resumos dos artigos da ajuda integrada sobre projetos e programas.
pub fn topic(id: &str) -> Option<&'static str> {
    Some(match id.strip_prefix("ferro:").unwrap_or(id) {
        "arquivo-ferro-avulso" => {
            "Um .fer avulso tem funcao inicio() e dispensa manifesto. Use ferro executar <arquivo.fer> ou ferro validar <pasta> para validar fontes como principal.fer."
        }
        "programa" => {
            "Um .programa lista projetos .projeto por caminho relativo na mesma raiz e define ProjetoInicial. Projetos de partida: Desktop (telas), Jogo (janela 2D) ou Console (terminal, sem multimídia). Use ferro novo --programa <pasta> [--jogo | --console], ferro validar <arquivo.programa> ou ferro executar <arquivo.programa> [--projeto <chave>]."
        }
        "projeto" => {
            "O manifesto .projeto descreve um projeto Desktop, Jogo, Console ou Biblioteca. Desktop indica JanelaInicial; Jogo indica Entrada e <Janela>; Console indica Entrada (terminal); Biblioteca não tem ponto de partida."
        }
        "referencia" => {
            "Use <Referencia Projeto=\"Chave\" /> no .projeto para declarar uma dependência pelo nome que o .programa atribui ao projeto. As referências são transitivas, não podem formar ciclos e ficam na mesma raiz."
        }
        "bibliotecas" => {
            "Tipo=\"Biblioteca\" exige Finalidade=\"Logica\", \"Recursos\" ou \"Jogo\". Bibliotecas não têm funcao inicio(); use a chave do projeto, como Regras.calcular(), para chamar funções."
        }
        "constante-recurso" => {
            "Numa biblioteca de recursos, <Recurso Nome=\"jogador\" Tipo=\"Imagem\" Arquivo=\"recursos/jogador.png\" /> gera uma constante tipada. Use Chave.jogador em Graficos.carregar_imagem; sons usam Tipo=\"Som\"."
        }
        "jogos-e-cli" => {
            "Um Jogo usa <Janela> e roda pela VM isoladamente ou como partida de um .programa. Para exportar um jogo nativo com Macroquad, passe o arquivo .programa ou a pasta raiz do programa com ProjetoInicial Jogo a ferro exportar-cargo. Para gerar uma versão WebAssembly estática, use ferro exportar-web com a pasta raiz do programa. A CLI também exporta .fer avulso que usa multimídia. Quando ProjetoInicial é Desktop ou Console, ferro exportar-cargo gera o workspace Cargo completo."
        }
        _ => return None,
    })
}
