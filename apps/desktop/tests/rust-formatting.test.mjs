import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ideSource } from "./support/ide-source.mjs";

const main = ideSource();
const formatter = readFileSync(new URL("../src/editor/format.ts", import.meta.url), "utf8");
const languageCapabilities = readFileSync(
  new URL("../src/state/language-capabilities.ts", import.meta.url),
  "utf8",
);
const toolchainStatus = readFileSync(
  new URL("../src/shell/toolchain-status.ts", import.meta.url),
  "utf8",
);

test("the IDE disables standalone .rs formatting", () => {
  assert.match(formatter, /Arquivos \.rs não são suportados pelo editor/);
  assert.match(main, /deriveLanguageControls\(\s*tab/);
  assert.match(
    languageCapabilities,
    /canFormatSource\(\s*tab\.language,\s*state\.rustfmtAvailable,?\s*\)/,
  );
  assert.match(main, /checkRustfmt: api\.rustfmtAvailable/);
  assert.match(toolchainStatus, /dependencies\.checkRustfmt\(\)/);
});
