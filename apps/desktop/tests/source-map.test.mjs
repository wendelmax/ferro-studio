import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  activeGeneratedMappings,
  mappedPreviewSegments,
  sourceDiagnostic,
  sourceMapLinks,
} from "../src/language/source-map-ui.ts";
import { apiSource, ideSource } from "./support/ide-source.mjs";

const api = apiSource();
const main = ideSource();
const ui = readFileSync(new URL("../src/language/source-map-ui.ts", import.meta.url), "utf8");
const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");

test("Rust export API exposes generated and source editor ranges", () => {
  assert.match(
    api,
    /interface SourceMapInfo[\s\S]*generatedStart: Position[\s\S]*generatedEnd: Position[\s\S]*sourceStart: Position \| null[\s\S]*sourceEnd: Position \| null[\s\S]*quality: "exact" \| "approximate" \| "generated_only"/,
  );
  assert.match(api, /interface RustExport[\s\S]*sourceMap: SourceMapInfo\[\]/);
});

test("FERRO run API distinguishes execution, compiler diagnostics, limits and cancellation", () => {
  assert.match(
    api,
    /status: "executed"[\s\S]*status: "compile_error"[\s\S]*diagnostics: FerroRustCompileDiagnostic\[\][\s\S]*status: "compile_limit"[\s\S]*status: "runtime_limit"[\s\S]*reason: "time" \| "output" \| "string_memory"[\s\S]*status: "cancelled"/,
  );
  assert.match(
    api,
    /runFerroRust = \(\s*id: number,\s*source: string,\s*workspaceId\?: string,\s*relativeSource\?: string,?\s*\)[\s\S]*"run_ferro_rs",\s*\{\s*id,\s*source,\s*workspaceId,\s*relativeSource,?\s*\}/,
  );
});

test("FERRO execution uses the shared registered cancellation token", () => {
  const tauri = readFileSync(new URL("../src-tauri/src/lib.rs", import.meta.url), "utf8");
  const ferroExecution = readFileSync(
    new URL("../src/run/ferro-execution.ts", import.meta.url),
    "utf8",
  );
  assert.match(
    tauri,
    /async fn run_ferro_rs\([\s\S]*id: u32,[\s\S]*run_ferro_rs_with_io[\s\S]*remove\(&id\)/,
  );
  assert.match(main, /registerRun: api\.registerFerroRustRun/);
  assert.match(
    ferroExecution,
    /registeredId = await dependencies\.registerRun\(\)[\s\S]*dependencies\.setRunId\(registeredId\)[\s\S]*dependencies\.runGeneratedRust\(\s*registeredId,\s*source\b/,
  );
  assert.match(
    ferroExecution,
    /result\.status === "cancelled"[\s\S]*Execução Ferro cancelada durante/,
  );
});

test("mapped diagnostics and preview segments require source mappings and label approximate locations", () => {
  assert.match(ui, /if \(!diagnostic\.sourceStart \|\| !diagnostic\.sourceEnd\) return null/);
  assert.match(ui, /localização aproximada/);
  assert.match(ui, /mappedPreviewSegments/);
});

test("compile diagnostics navigate mapped locations and leave generated-only errors unmapped", () => {
  const sourceStart = { offset: 8, line: 2, column: 3 };
  const sourceEnd = { offset: 13, line: 2, column: 8 };
  const diagnostic = {
    severity: "error",
    code: "E0308",
    message: "tipos incompatíveis",
    rendered: "error E0308",
    generatedStart: { offset: 20, line: 2, column: 1 },
    generatedEnd: { offset: 25, line: 2, column: 6 },
    sourceStart,
    sourceEnd,
    quality: "approximate",
  };
  assert.equal(sourceDiagnostic(diagnostic).start, sourceStart);
  assert.match(sourceDiagnostic(diagnostic).message, /aproximada/);
  assert.equal(
    sourceDiagnostic({
      ...diagnostic,
      sourceStart: null,
      sourceEnd: null,
      quality: "generated_only",
    }),
    null,
  );
});

test("Rust preview mappings use UTF-16 generated offsets and retain explicit source targets", () => {
  const segments = mappedPreviewSegments("fn 😀() {}", [
    {
      generatedStart: { offset: 3, line: 1, column: 4 },
      generatedEnd: { offset: 7, line: 1, column: 8 },
      sourceStart: { offset: 4, line: 2, column: 1 },
      sourceEnd: { offset: 8, line: 2, column: 5 },
      quality: "exact",
    },
  ]);
  assert.deepEqual(segments, [
    {
      from: 3,
      to: 7,
      sourceOffset: 4,
      sourceEnd: 8,
      sourceLine: 2,
      generatedLine: 1,
      quality: "exact",
    },
  ]);
});

test("moving the source cursor marks only the mapped generated segment", () => {
  const mappings = [
    {
      from: 0,
      to: 5,
      sourceOffset: 10,
      sourceEnd: 15,
      sourceLine: 2,
      generatedLine: 1,
      quality: "exact",
    },
    {
      from: 8,
      to: 12,
      sourceOffset: 30,
      sourceEnd: 34,
      sourceLine: 4,
      generatedLine: 3,
      quality: "approximate",
    },
  ];

  assert.deepEqual(activeGeneratedMappings(mappings, 12), [
    { ...mappings[0], active: true },
    { ...mappings[1], active: false },
  ]);
});

test("overlapping preview mappings prefer the narrowest source segment", () => {
  const position = (offset) => ({ offset, line: 1, column: offset + 1 });
  const segments = mappedPreviewSegments("0123456789", [
    {
      generatedStart: position(1),
      generatedEnd: position(9),
      sourceStart: position(10),
      sourceEnd: position(20),
      quality: "approximate",
    },
    {
      generatedStart: position(3),
      generatedEnd: position(6),
      sourceStart: position(30),
      sourceEnd: position(33),
      quality: "exact",
    },
  ]);
  assert.deepEqual(segments, [
    {
      from: 3,
      to: 6,
      sourceOffset: 30,
      sourceEnd: 33,
      sourceLine: 1,
      generatedLine: 1,
      quality: "exact",
    },
  ]);
});

test("generated-only source maps never create preview navigation even if they contain source spans", () => {
  const position = (offset, line) => ({ offset, line, column: 1 });
  assert.deepEqual(
    mappedPreviewSegments("generated", [
      {
        generatedStart: position(0, 1),
        generatedEnd: position(9, 1),
        sourceStart: position(0, 1),
        sourceEnd: position(9, 1),
        quality: "generated_only",
      },
    ]),
    [],
  );
});

test("source mapping gutter derives unique exact and approximate line links", () => {
  const position = (offset, line) => ({ offset, line, column: 1 });
  const links = sourceMapLinks([
    {
      generatedStart: position(10, 4),
      generatedEnd: position(15, 4),
      sourceStart: position(2, 2),
      sourceEnd: position(5, 2),
      quality: "approximate",
    },
    {
      generatedStart: position(11, 4),
      generatedEnd: position(14, 4),
      sourceStart: position(3, 2),
      sourceEnd: position(4, 2),
      quality: "exact",
    },
    {
      generatedStart: position(20, 8),
      generatedEnd: position(25, 8),
      sourceStart: position(8, 3),
      sourceEnd: position(9, 3),
      quality: "exact",
    },
    {
      generatedStart: position(40, 12),
      generatedEnd: position(45, 12),
      sourceStart: position(12, 4),
      sourceEnd: position(16, 4),
      quality: "approximate",
    },
    {
      generatedStart: position(30, 9),
      generatedEnd: position(35, 9),
      sourceStart: null,
      sourceEnd: null,
      quality: "generated_only",
    },
  ]);
  assert.deepEqual(links, [
    { sourceLine: 2, generatedLine: 4, sourceOffset: 3, generatedOffset: 11, quality: "exact" },
    { sourceLine: 3, generatedLine: 8, sourceOffset: 8, generatedOffset: 20, quality: "exact" },
    {
      sourceLine: 4,
      generatedLine: 12,
      sourceOffset: 12,
      generatedOffset: 40,
      quality: "approximate",
    },
  ]);
});

test("IDE não exibe comparação Rust", () => {
  assert.doesNotMatch(html, /id="btn-rust"/);
  assert.doesNotMatch(html, /id="rust-preview"/);
});

test("FERRO run response is discarded when its tab or document revision changes", () => {
  const ferroExecution = readFileSync(
    new URL("../src/run/ferro-execution.ts", import.meta.url),
    "utf8",
  );
  assert.match(ferroExecution, /dependencies\.isCurrent\(tab, document\)/);
  assert.match(ferroExecution, /result\.status === "executed"/);
  assert.match(ferroExecution, /result\.status === "runtime_limit"/);
  assert.match(ferroExecution, /tempo máximo de 3 segundos/);
  assert.match(ferroExecution, /limite de saída de 1 MiB/);
  assert.match(ferroExecution, /limite de memória para cadeias de 16 MiB/);
  assert.match(ferroExecution, /result\.diagnostics\s*\.map\(dependencies\.sourceDiagnostic\)/);
});
