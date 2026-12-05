// Copia os módulos da tela em execução compartilhados (apps/shared/designer) para
// o playground como JavaScript: só tira as anotações de tipo (o código já é
// TypeScript apagável) e troca as importações `.ts` por `.mjs`. Assim o
// playground desenha a tela com o mesmo layout da IDE, sem bundler.
// Uso: node scripts/strip-designer-modules.mjs [pasta de saída]
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const MODULES = ["canvas-model", "live-tree", "live-dom", "timers"];
const defaultOut = fileURLToPath(new URL("../apps/web-playground/designer", import.meta.url));
const out = process.argv[2] || defaultOut;
mkdirSync(out, { recursive: true });
const source = new URL("../apps/shared/designer/", import.meta.url);
for (const name of MODULES) {
  const ts = readFileSync(new URL(`${name}.ts`, source), "utf8");
  const js = stripTypeScriptTypes(ts, { mode: "strip" })
    .replace(/from "\.\/([a-z-]+)\.ts"/g, 'from "./$1.mjs"');
  if (/from "\.\.\//.test(js)) {
    throw new Error(`${name}.ts importa algo de fora de designer/ em tempo de execução`);
  }
  writeFileSync(join(out, `${name}.mjs`), `// Gerado de apps/shared/designer/${name}.ts.\n${js}`);
}
console.log(`Módulos da tela em ${out}`);
