const IMAGE_EXTENSIONS = new Set(["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"]);

/** Extensões de imagem suportadas pelo seletor de recursos do designer. */
export function isImageResourcePath(path: string): boolean {
  const parts = path.split("/");
  const name = parts[parts.length - 1];
  const nameParts = name?.split(".") ?? [];
  const extension = nameParts[nameParts.length - 1]?.toLowerCase();
  return Boolean(extension && IMAGE_EXTENSIONS.has(extension));
}

export function imageResourcePaths(paths: readonly string[]): string[] {
  return paths.filter(isImageResourcePath).sort((a, b) => a.localeCompare(b, "pt-BR"));
}

/** Converte um arquivo escolhido no diálogo em caminho relativo seguro ao workspace. */
export function workspaceRelativeImagePath(root: string, selected: string): string | null {
  const normalizedRoot = root.replaceAll("\\", "/").replace(/\/+$/, "") || "/";
  const normalizedSelected = selected.replaceAll("\\", "/");
  const windows = /^[a-z]:\//i.test(normalizedRoot);
  const compareRoot = windows ? normalizedRoot.toLowerCase() : normalizedRoot;
  const compareSelected = windows ? normalizedSelected.toLowerCase() : normalizedSelected;
  const prefix = compareRoot.endsWith("/") ? compareRoot : `${compareRoot}/`;
  if (!compareSelected.startsWith(prefix)) return null;
  const relative = normalizedSelected.slice(prefix.length);
  if (!relative || relative.split("/").some((part) => !part || part === "." || part === ".."))
    return null;
  return isImageResourcePath(relative) ? relative : null;
}

/** Aplicar escolha só quando o diálogo devolve um caminho (cancelar é um no-op). */
export async function chooseImageResource(
  pick: () => Promise<string | null>,
  apply: (path: string) => void,
): Promise<string | null> {
  const selected = await pick();
  if (selected !== null) apply(selected);
  return selected;
}

/** Mantém o valor ausente/externo visível no seletor até a pessoa substituí-lo. */
export function imageChoiceOptions(current: string, available: readonly string[]): string[] {
  const options = imageResourcePaths(available);
  return current && !options.includes(current) ? [current, ...options] : options;
}
