/** The last part of a path: the file or folder name. */
export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}
