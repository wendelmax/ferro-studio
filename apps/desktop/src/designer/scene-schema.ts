import type { DesignAttributeInfo, DesignElementInfo, DesignSchema } from "../api.ts";

function attribute(
  name: string,
  type: DesignAttributeInfo["type"],
  description: string,
  options: Partial<DesignAttributeInfo> = {},
): DesignAttributeInfo {
  return {
    name,
    type,
    description,
    min: null,
    max: null,
    choices: [],
    required: false,
    binding: "none",
    placement: "any",
    ...options,
  };
}

function element(
  name: string,
  label: string,
  category: DesignElementInfo["category"],
  attributes: DesignAttributeInfo[],
  defaultWidth = 0,
  defaultHeight = 0,
): DesignElementInfo {
  return {
    name,
    label,
    description: label,
    category,
    layout: "none",
    defaultEvent: null,
    defaultWidth,
    defaultHeight,
    attributes,
  };
}

const sceneAttributes = [
  attribute("Nome", "name", "Identificador da cena", { required: true }),
  attribute("Largura", "integer", "Largura do palco", { required: true, min: 1 }),
  attribute("Altura", "integer", "Altura do palco", { required: true, min: 1 }),
  attribute("Formato", "integer", "Versão do formato"),
];

export const SCENE_DESIGN_SCHEMA: DesignSchema = {
  window: element("Cena", "Cena 2D", "container", sceneAttributes, 800, 600),
  elements: [
    element(
      "Objeto",
      "Objeto da cena",
      "control",
      [
        attribute("Nome", "name", "Nome usado pelo código Ferro", { required: true }),
        attribute("Tipo", "choice", "Forma visual", {
          required: true,
          choices: ["Imagem", "Retangulo", "Elipse", "Texto"],
        }),
        attribute("Recurso", "text", "Imagem da biblioteca de recursos"),
        attribute("Texto", "text", "Texto mostrado pelo objeto"),
        attribute("X", "integer", "Posição horizontal"),
        attribute("Y", "integer", "Posição vertical"),
        attribute("Largura", "integer", "Largura do objeto"),
        attribute("Altura", "integer", "Altura do objeto"),
        attribute("Rotacao", "text", "Ângulo em graus"),
        attribute("Opacidade", "text", "Opacidade entre 0 e 1"),
        attribute("Camada", "integer", "Ordem de desenho"),
        attribute("Visivel", "bool", "Mostra ou oculta o objeto"),
      ],
      48,
      48,
    ),
    element("Propriedade", "Propriedade do jogo", "control", [
      attribute("Nome", "name", "Nome do campo", { required: true }),
      attribute("Tipo", "choice", "Tipo do valor", {
        required: true,
        choices: ["inteiro", "real", "logico", "cadeia"],
      }),
      attribute("Valor", "text", "Valor inicial", { required: true }),
    ]),
  ],
};
