// The Go, Java and C# entries of `processes/chokepoint` (../check-processes.mjs): the Go, Java and .NET SDKs start
// programs through one recorded place each (their `Launch`), and these find a start anywhere else in their sources.

/** `text` blanked from `from` to `to`, line breaks kept, so findings keep their line numbers. */
export function blanked(characters, from, to) {
  for (let index = from; index < to; index++) if (characters[index] !== '\n') characters[index] = ' '
}

/** Whether `path` is a Go file of tests alone, or of the conformance driver, which starts the extractor it tests. */
export function goTestFile(path) {
  return path.endsWith('_test.go') || /(?:^|\/)(?:testdata|internal\/conformance)\//u.test(path)
}

/** Whether `path` is Go source of the Go SDK module: the SDK and the built-ins' libraries and programs written with it. */
function goSource(path) {
  return path.startsWith('packages/extractors/sdk-go/') && path.endsWith('.go')
}

/** Whether `path` is a Java file of tests alone, the conformance driver, which starts the extractor it tests, or the build script. */
export function javaTestFile(path) {
  return /(?:^|\/)(?:src\/test|tests|conformance)\//u.test(path) || path === 'packages/extractors/sdk-java/Build.java'
}

/** Whether `path` is Java source of the Java SDK: the SDK and the built-ins' libraries and programs written with it. */
function javaSource(path) {
  return path.startsWith('packages/extractors/sdk-java/') && path.endsWith('.java')
}

/** Whether `path` is a C# file of tests alone, or of the conformance driver, which starts the extractor it tests. */
export function csharpTestFile(path) {
  return /Tests?\.cs$/u.test(path) || /(?:^|\/)(?:test|tests|conformance)\//u.test(path)
}

/** Whether `path` is C# source of the .NET SDK: the SDK and the built-ins' libraries and programs written with it. */
function csharpSource(path) {
  return path.startsWith('packages/extractors/sdk-dotnet/') && path.endsWith('.cs')
}

/** The openings of a string or character literal in C-family code, longest first: text blocks before strings. */
const OPENINGS = ['"""', '@"', '"', "'", '`']

/** The end of Go's raw string that opens at `index`: after its closing backtick, with no escapes, over lines. */
function rawEnd(text, index) {
  const end = text.indexOf('`', index + 1)
  return end === -1 ? text.length : end + 1
}

/** The end of C#'s verbatim string that opens at `index`: after its closing quote, a doubled quote being a quote. */
function verbatimEnd(text, index) {
  let end = index + 2
  while (end < text.length && !(text[end] === '"' && text[end + 1] !== '"')) end += text[end] === '"' ? 2 : 1
  return end + 1
}

/** The end of a string, text block or character literal `quote` opens at `index`, with escapes: after its closing quote. */
function escapedEnd(text, index, quote) {
  let end = index + quote.length
  while (end < text.length && !text.startsWith(quote, end) && (quote.length === 3 || text[end] !== '\n')) {
    end += text[end] === '\\' ? 2 : 1
  }
  return end + quote.length
}

/** Where C-family code at `index` goes on from: past the literal that opens there, or the next character. */
function pastLiteral(text, index) {
  const quote = OPENINGS.find(opening => text.startsWith(opening, index))
  if (quote === undefined) return index + 1
  else if (quote === '`') return rawEnd(text, index)
  else if (quote === '@"') return verbatimEnd(text, index)
  else return escapedEnd(text, index, quote)
}

/**
 * `text`, Go, Java or C#, with its comments blanked and its strings kept (Go names a package in one): strings, text
 * blocks, raw and verbatim strings and character literals are read past, so a `//` in one isn't taken for a comment.
 */
export function cFamilyCode(text) {
  const out = [...text]
  let index = 0
  while (index < text.length) {
    if (text.startsWith('//', index)) {
      const end = text.indexOf('\n', index)
      blanked(out, index, end === -1 ? text.length : end)
      index = end === -1 ? text.length : end
    } else if (text.startsWith('/*', index)) {
      const end = text.indexOf('*/', index + 2)
      const stop = end === -1 ? text.length : end + 2
      blanked(out, index, stop)
      index = stop
    } else index = pastLiteral(text, index)
  }
  return out.join('')
}

/** The Go, Java and C# entries of the languages checked, as ../check-processes.mjs describes them. */
export const cFamilyLanguages = [
  {
    name: 'Go',
    chokepoints: ['packages/extractors/sdk-go/extractor/launch.go'],
    read: path => goSource(path) && !goTestFile(path),
    // os/exec's commands (a Cmd literal too, not a function returning one), os's and syscall's (or x/sys/unix's) own starts, and os/exec imported under another name.
    starts:
      /\bexec\s*\.\s*(?:Command|CommandContext)\s*\(|\bexec\s*\.\s*Cmd\s*\{(?=\s*(?:\}|\w+\s*:(?!=)))|\bos\s*\.\s*StartProcess\s*\(|\b(?:syscall|unix)\s*\.\s*(?:Exec|ForkExec|StartProcess)\s*\(|(?:^|[\s(])(?!import\b)[\w.]+[ \t]+"os\/exec"/gmu,
    code: cFamilyCode,
    advice:
      "Start a process with request.Run in an extractor, or with the SDK's extractor.NewLaunch (packages/extractors/sdk-go/extractor/launch.go) for what it can't run, which records it for --verbose and the run's log",
  },
  {
    name: 'Java',
    chokepoints: ['packages/extractors/sdk-java/extractor/src/main/java/com/githubnext/projections/extractor/Launch.java'],
    read: path => javaSource(path) && !javaTestFile(path),
    // Runtime.exec, a pipeline of builders, or a builder's own start(): a ProcessBuilder only configures one, which
    // Launch.start starts. A start() on a line that names a thread before it starts none.
    starts:
      /\bRuntime\s*\.\s*getRuntime\s*\(\s*\)\s*\.\s*exec\s*\(|\bProcessBuilder\s*\.\s*startPipeline\s*\(|(?<![Tt]hread\b[^;\n]*)\.\s*start\s*\(\s*\)/gu,
    code: cFamilyCode,
    advice:
      "Start a process with request.run in an extractor, or with the SDK's Launch.start (packages/extractors/sdk-java/extractor/src/main/java/com/githubnext/projections/extractor/Launch.java) for what it can't run, which records it for --verbose and the run's log",
  },
  {
    name: 'C#',
    chokepoints: ['packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/Processes/Launch.cs'],
    read: path => csharpSource(path) && !csharpTestFile(path),
    // Process.Start, or a Process made to start one. A ProcessStartInfo only configures one, which Launch.Start starts.
    starts: /\bProcess\s*\.\s*Start\s*\(|\bnew\s+(?:System\s*\.\s*Diagnostics\s*\.\s*)?Process\s*[({]/gu,
    code: cFamilyCode,
    advice:
      "Start a process with request.Run in an extractor, or with the SDK's Launch.Start (packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractor/Processes/Launch.cs) for what it can't run, which records it for --verbose and the run's log",
  },
]
