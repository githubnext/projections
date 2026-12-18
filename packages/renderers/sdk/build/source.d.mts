/** The JSON at `file`, relative to the working directory. */
export function readSourceFile(file: string): unknown
/** `path`, relative to `directory`, as an absolute path with `/` separators, as Vite takes module paths. */
export function packagePath(directory: string, path: string): string
