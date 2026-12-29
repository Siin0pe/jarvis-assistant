// A file named by its path, as the screens show it.

/** The file's name alone, for a path a picker gave on either system. */
export function fileName(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? path;
  return name === "" ? path : name;
}
