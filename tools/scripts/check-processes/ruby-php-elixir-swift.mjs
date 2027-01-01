// The Ruby, PHP, Elixir and Swift entries of `processes/chokepoint` (../check-processes.mjs): the Ruby, PHP, Elixir and
// Swift SDKs start programs through one recorded place each (their `Launch`), and these find a start anywhere else in
// their sources and the built-ins' written with them.
import {elixirCode, swiftCode} from './elixir-swift-code.mjs'
import {phpCode, rubyCode} from './ruby-php-code.mjs'

/** Whether `path` is a file of tests alone, fixtures or the conformance driver (which starts the extractor it tests). */
function testOrDriver(path) {
  return /(?:^|\/)(?:test|tests|Tests|spec|fixtures|testdata|conformance|Conformance)\//u.test(path)
}

/** Whether `path` is a Ruby file of tests alone, or of the conformance driver. */
export function rubyTestFile(path) {
  return testOrDriver(path) || /_(?:test|spec)\.rb$/u.test(path)
}

/** Whether `path` is a PHP file of tests alone, of the conformance driver, or of the SDK's scripts (its lint), which don't ship. */
export function phpTestFile(path) {
  return testOrDriver(path) || /Test\.php$/u.test(path) || /(?:^|\/)scripts\//u.test(path)
}

/** Whether `path` is an Elixir file of tests alone, or of the conformance driver. */
export function elixirTestFile(path) {
  return testOrDriver(path) || /_test\.exs$/u.test(path)
}

/** Whether `path` is a Swift file of tests alone, of the conformance driver, or a package's manifest, which builds it. */
export function swiftTestFile(path) {
  return testOrDriver(path) || /Tests?\.swift$/u.test(path) || /(?:^|\/)Package\.swift$/u.test(path)
}

/** Whether `path`, with one of `extensions`, is in the extractors: an SDK, or a built-in's library or program written with it. */
const extractorSource = (path, extensions) => path.startsWith('packages/extractors/') && extensions.test(path)

/** The Ruby, PHP, Elixir and Swift entries of the languages checked, as ../check-processes.mjs describes them. */
export const rubyPhpElixirSwiftLanguages = [
  {
    name: 'Ruby',
    chokepoints: ['packages/extractors/sdk-ruby/lib/githubnext/projections/launch.rb'],
    read: path => extractorSource(path, /\.rb$/u) && !rubyTestFile(path),
    // Open3's and PTY's, Kernel's and Process's own (called bare or on them), IO.popen, a backtick command and %x.
    starts:
      /\b(?:Open3|PTY)\s*\.\s*\w+|\b(?:Kernel|Process)\s*\.\s*(?:system|spawn|exec)\b|\bIO\s*\.\s*popen\b|(?<![\w.:@$]|\bdef\s+)(?:system|spawn|exec)(?=\s*\(|[ \t]+[\w"'%[:@$])|\x60[^\x60]*\x60?|%x[^\w\s]/gu,
    code: rubyCode,
    advice:
      "Start a process with request.run in an extractor; the SDK itself starts one through its Launch (packages/extractors/sdk-ruby/lib/githubnext/projections/launch.rb), which records it for --verbose and the run's log",
  },
  {
    name: 'PHP',
    chokepoints: ['packages/extractors/sdk-php/src/Launch.php'],
    read: path => extractorSource(path, /\.php$/u) && !phpTestFile(path),
    // Each of PHP's functions that starts one, called (a method of the same name, `->exec(`, starts none), and a backtick command.
    starts: /(?<![\w$>:]|\bfunction\s+)(?:proc_open|exec|shell_exec|passthru|system|popen|pcntl_exec)\s*\(|\x60[^\x60]*\x60?/gu,
    code: phpCode,
    advice:
      "Start a process with $request->run in an extractor, or with the SDK's Launch (packages/extractors/sdk-php/src/Launch.php) for what it can't run, which records it for --verbose and the run's log",
  },
  {
    name: 'Elixir',
    chokepoints: ['packages/extractors/sdk-elixir/lib/projections/launch.ex'],
    read: path => extractorSource(path, /\.exs?$/u) && !elixirTestFile(path),
    // System's and Port's, and Erlang's own (:os.cmd, :erlang.open_port).
    starts: /\bSystem\s*\.\s*(?:cmd|shell)\b|\bPort\s*\.\s*open\b|:os\s*\.\s*cmd\b|:erlang\s*\.\s*open_port\b/gu,
    code: elixirCode,
    advice:
      "Start a process with request's run in an extractor, or with the SDK's Projections.Launch (packages/extractors/sdk-elixir/lib/projections/launch.ex) for what it can't run, which records it for --verbose and the run's log",
  },
  {
    name: 'Swift',
    chokepoints: ['packages/extractors/sdk-swift/Sources/ProjectionsExtractor/Platform/Launch.swift'],
    read: path => extractorSource(path, /\.swift$/u) && !swiftTestFile(path),
    // A Process made (Foundation's, which starts one) or run by its class, NSTask, and the C library's own.
    starts:
      /\b(?:Foundation\s*\.\s*)?Process\s*\(|\bProcess\s*\.\s*(?:run|launchedProcess)\s*\(|\bNSTask\b|\b(?:posix_spawnp?|exec[lv]p?e?|popen|system)\s*\(/gu,
    code: swiftCode,
    advice:
      "Start a process with request.run in an extractor, or with the SDK's Launch (packages/extractors/sdk-swift/Sources/ProjectionsExtractor/Platform/Launch.swift) for what it can't run, which records it for --verbose and the run's log",
  },
]
