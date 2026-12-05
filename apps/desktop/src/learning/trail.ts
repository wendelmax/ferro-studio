export interface LearningTrailExercise {
  id: string;
  title: string;
}

export interface LearningTrailProjectExample {
  id: string;
  name: string;
  kind: "janelas" | "jogo";
}

export interface LearningTrailStage {
  id: string;
  title: string;
  description: string;
  examplePaths: string[];
  projectExamples?: LearningTrailProjectExample[];
  exercises: LearningTrailExercise[];
}

export interface LearningTrailStageProgress {
  stage: LearningTrailStage;
  completed: boolean;
  completedExercises: number;
  nextExercise: LearningTrailExercise | null;
}

export interface LearningTrailProgress {
  status: "empty" | "not-started" | "in-progress" | "completed";
  completedStages: number;
  totalStages: number;
  stages: LearningTrailStageProgress[];
  suggestedExercise: LearningTrailExercise | null;
  message: string;
}

/** Versão do roteiro didático; mantenha-a alinhada aos catálogos .fer do serviço. */
export const LEARNING_TRAIL_VERSION = 2;

/** Catálogo de etapas e vínculos para exemplos e exercícios .fer incluídos no projeto. */
export const LEARNING_TRAIL: LearningTrailStage[] = [
  {
    id: "logica",
    title: "Lógica e decisões",
    description: "Comece com entradas, variáveis e condições.",
    examplePaths: ["01-ola-variaveis.fer", "02-condicionais.fer"],
    exercises: [
      { id: "ferro-12-saudacao-cadeia", title: "Saudação com cadeia" },
      { id: "ferro-01-dobro", title: "Dobro de um número" },
      { id: "ferro-11-par-ou-impar", title: "Par ou ímpar" },
      { id: "ferro-02-maior-de-dois", title: "Maior de dois inteiros" },
    ],
  },
  {
    id: "tipos-funcoes",
    title: "Tipos e funções",
    description: "Organize o algoritmo em funções e trabalhe com tipos explícitos.",
    examplePaths: ["04-funcoes-recursao.fer", "07-entrada-tipada.fer"],
    exercises: [
      { id: "ferro-04-funcao-fatorial", title: "Fatorial com função" },
      { id: "ferro-08-dias-do-mes", title: "Validar ano/mês com Tipos e Calendario" },
    ],
  },
  {
    id: "estruturas",
    title: "Estruturas e coleções",
    description: "Repita operações e processe sequências de valores.",
    examplePaths: ["03-lacos.fer", "05-vetores.fer", "10-vetores-dinamicos.fer"],
    exercises: [
      { id: "ferro-03-soma-ate-n", title: "Soma de 1 até N" },
      { id: "ferro-17-contagem-enquanto", title: "Contagem regressiva com enquanto" },
      { id: "ferro-06-filtrar-positivos", title: "Filtrar positivos em vetor dinâmico" },
      { id: "ferro-18-vetor-buscar-indice", title: "Fila com adicionar e obter" },
      { id: "ferro-07-normalizar-csv", title: "Normalizar lista CSV com Texto" },
    ],
  },
  {
    id: "opcao-resultado",
    title: "Erros com Opcao e Resultado",
    description: "Represente resultados ausentes ou inválidos sem esconder falhas.",
    examplePaths: [
      "09-opcao-resultado.fer",
      "11-matematica-texto-tipos.fer",
      "14-arquivos-notas.fer",
    ],
    exercises: [
      { id: "ferro-05-divisao-segura", title: "Divisão segura com Resultado" },
      { id: "ferro-09-resumo-json", title: "Extrair e atualizar JSON" },
      { id: "ferro-20-arquivos-nota-rapida", title: "Salvar e ler nota com Arquivos" },
    ],
  },
  {
    id: "ownership",
    title: "Valores e dados compostos",
    description: "Aplique valores, registros, enums e coleções em programas Ferro.",
    examplePaths: ["06-registros-enums.fer", "10-vetores-dinamicos.fer"],
    exercises: [
      { id: "ferro-16-copiar-cadeia", title: "Copiar uma cadeia sem perder o valor original" },
      { id: "ferro-13-registro-ponto", title: "Área com registro Retangulo" },
      { id: "ferro-14-enum-semaforo", title: "Semáforo com enum e escolha" },
      { id: "ferro-19-registro-enum-pedido", title: "Status de pedido com registro e enum" },
      { id: "ferro-10-somar-lista-json", title: "Somar lista de inteiros em JSON" },
    ],
  },
  {
    id: "contratos",
    title: "Contratos e tipos diferentes",
    description:
      "Descreva um comportamento compartilhado e use a mesma função genérica com tipos que o implementam.",
    examplePaths: ["15-contratos-generics.fer"],
    exercises: [
      { id: "ferro-15-contrato-generico", title: "Calcular com tipos diferentes" },
      { id: "ferro-21-contrato-formatavel", title: "Formatar itens com contrato" },
    ],
  },
  {
    id: "telas-desktop",
    title: "Telas Desktop",
    description: "Construa interfaces visuais com janelas, componentes, eventos e dados de tela.",
    examplePaths: [],
    projectExamples: [
      { id: "contador", name: "Contador", kind: "janelas" },
      { id: "editar-perfil", name: "Editar perfil", kind: "janelas" },
      { id: "estudos", name: "Diário de Estudos", kind: "janelas" },
    ],
    exercises: [],
  },
  {
    id: "jogos-2d",
    title: "Jogos 2D",
    description: "Desenvolva jogos com laço de atualização, colisões, sprites e áudio.",
    examplePaths: ["bola_saltitante.fer", "nave_nas_setas.fer"],
    projectExamples: [
      { id: "chuva-de-meteoros", name: "Chuva de Meteoros", kind: "jogo" },
      { id: "minhoca", name: "Minhoca", kind: "jogo" },
      { id: "quebra-tijolos", name: "Quebra-tijolos", kind: "jogo" },
      { id: "coletor-de-estrelas", name: "Coletor de Estrelas", kind: "jogo" },
    ],
    exercises: [],
  },
];

export function learningTrailProgress(
  stages: LearningTrailStage[],
  hasPassed: (identity: string) => boolean,
): LearningTrailProgress {
  const stageProgress = stages.map((stage) => {
    const exercises = stage.exercises.map((exercise) => ({
      exercise,
      completed: hasPassed(`ferro:${exercise.id}`),
    }));
    const completedExercises = exercises.filter(({ completed }) => completed).length;
    return {
      stage,
      completed: exercises.length > 0 && completedExercises === exercises.length,
      completedExercises,
      nextExercise: exercises.find(({ completed }) => !completed)?.exercise ?? null,
    };
  });
  const completedStages = stageProgress.filter(({ completed }) => completed).length;
  const totalExercises = stages.reduce((count, stage) => count + stage.exercises.length, 0);
  const exerciseStages = stageProgress.filter(({ stage }) => stage.exercises.length > 0);
  const allCompleted = totalExercises > 0 && exerciseStages.every(({ completed }) => completed);
  const suggestedExercise =
    stageProgress.find(({ nextExercise }) => nextExercise)?.nextExercise ?? null;
  const hasProgress = stageProgress.some(({ completedExercises }) => completedExercises > 0);
  const status =
    totalExercises === 0
      ? "empty"
      : allCompleted
        ? "completed"
        : hasProgress
          ? "in-progress"
          : "not-started";

  const message =
    status === "empty"
      ? "A trilha ainda não tem exercícios disponíveis."
      : status === "completed"
        ? "Trilha concluída! Você resolveu todos os exercícios."
        : status === "not-started"
          ? `Comece pela etapa “${stageProgress[0].stage.title}”: resolva ${suggestedExercise!.title}.`
          : `Resolver: ${suggestedExercise!.title}`;

  return {
    status,
    completedStages,
    totalStages: stages.length,
    stages: stageProgress,
    suggestedExercise,
    message,
  };
}
