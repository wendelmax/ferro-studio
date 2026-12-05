import type { DiagnosticInfo } from "../api/index.ts";
import type { ContextualHelpLevel } from "../help/contextual-guidance.ts";
import { diagnosticGuidance } from "../help/diagnostic-guidance.ts";
import { icon } from "../icons.ts";

type DiagnosticJump = (file: string | undefined, offset: number) => void;

export async function jumpToDiagnostic(
  file: string | undefined,
  offset: number,
  open: (file: string) => Promise<boolean>,
  goTo: (offset: number) => void,
) {
  if (!file || (await open(file))) goTo(offset);
}

function kind(diagnostic: DiagnosticInfo) {
  return diagnostic.severity === "error" ? "Erro" : "Aviso";
}

function location(diagnostic: DiagnosticInfo) {
  return `${diagnostic.file ? `${diagnostic.file} · ` : ""}Linha ${diagnostic.start.line}, coluna ${diagnostic.start.column}`;
}

function diagnosticTable(
  diagnostics: DiagnosticInfo[],
  jump: DiagnosticJump,
  helpLevel: ContextualHelpLevel,
  openHelp?: (topic: string) => void,
) {
  const table = document.querySelector<HTMLTableElement>("#diagnostic-table")!;
  document.querySelector<HTMLElement>("#no-diagnostics")!.hidden = diagnostics.length > 0;
  table.hidden = diagnostics.length === 0;
  table.tBodies[0].replaceChildren(
    ...diagnostics.map((diagnostic, index) => {
      const row = document.createElement("tr");
      row.className = diagnostic.severity;
      const severity = row.insertCell();
      const badge = icon(diagnostic.severity === "error" ? "alert-circle" : "alert-triangle");
      badge.title = kind(diagnostic);
      severity.append(badge);

      const line = row.insertCell();
      line.className = "diagnostic-line";
      line.title = location(diagnostic);
      line.textContent = diagnostic.file
        ? `${diagnostic.file}:${diagnostic.start.line}`
        : String(diagnostic.start.line);

      const message = row.insertCell();
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = diagnostic.message;
      button.setAttribute(
        "aria-label",
        `${kind(diagnostic)}. ${location(diagnostic)}. ${diagnostic.message}`,
      );
      button.onclick = (event) => {
        event.stopPropagation();
        jump(diagnostic.file, diagnostic.start.offset);
      };
      message.append(button);
      const guidance = diagnosticGuidance(diagnostic, helpLevel);
      if (guidance?.summary) {
        const explanation = document.createElement("span");
        explanation.className = "diagnostic-explanation";
        explanation.id = `diagnostic-guidance-${index}`;
        explanation.textContent =
          helpLevel === "complete"
            ? `O que significa: ${guidance.summary} Como corrigir: ${guidance.action}`
            : guidance.summary;
        button.setAttribute("aria-describedby", explanation.id);
        message.append(explanation);
      }
      if (diagnostic.help) {
        const help = document.createElement("span");
        help.className = "diagnostic-help";
        help.textContent = diagnostic.help;
        message.append(help);
      }
      const topic = guidance?.help_topic;
      if (topic && openHelp) {
        const helpButton = document.createElement("button");
        helpButton.type = "button";
        helpButton.className = "diagnostic-topic";
        helpButton.textContent = "Abrir ajuda";
        helpButton.onclick = (event) => {
          event.stopPropagation();
          openHelp(topic);
        };
        message.append(helpButton);
      }
      row.onclick = () => jump(diagnostic.file, diagnostic.start.offset);
      return row;
    }),
  );
}

function errorStrip(diagnostics: DiagnosticInfo[], lines: number, jump: DiagnosticJump) {
  const strip = document.querySelector("#error-strip")!;
  const groups = new Map<string, DiagnosticInfo[]>();
  for (const diagnostic of diagnostics) {
    const key = `${diagnostic.file ?? ""}:${diagnostic.start.line}`;
    const group = groups.get(key) ?? [];
    group.push(diagnostic);
    groups.set(key, group);
  }
  strip.replaceChildren(
    ...[...groups.values()].map((group) => {
      const diagnostic = group.find(({ severity }) => severity === "error") ?? group[0];
      const line = diagnostic.start.line;
      const marker = document.createElement("button");
      marker.className = `strip-marker ${diagnostic.severity}`;
      marker.title = group.map((d) => `${kind(d)}. ${location(d)}. ${d.message}`).join("\n");
      marker.setAttribute("aria-label", marker.title);
      marker.style.top = `${Math.max(0, Math.min(100, ((line - 1) / Math.max(1, lines - 1)) * 100))}%`;
      marker.onclick = () => jump(diagnostic.file, diagnostic.start.offset);
      return marker;
    }),
  );
}

export function renderDiagnostics(
  diagnostics: DiagnosticInfo[],
  lines: number,
  jump: DiagnosticJump,
  helpLevel: ContextualHelpLevel = "off",
  openHelp?: (topic: string) => void,
) {
  const errors = diagnostics.filter(({ severity }) => severity === "error").length;
  document.querySelector("#message-count")!.textContent = errors ? String(errors) : "";
  diagnosticTable(diagnostics, jump, helpLevel, openHelp);
  errorStrip(diagnostics, lines, jump);
}
