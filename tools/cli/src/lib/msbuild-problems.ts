// MSBuild's diagnostics (the C# compiler's, NuGet's and dotnet format's too) as problems, for the `dotnet` gate.
import type {Problem} from './problems.ts'

/**
 * A diagnostic of MSBuild, the C# compiler, NuGet or dotnet format, which ends with the project in brackets: located
 * (`/repo/x/A.cs(12,5): error CS0246: message [/repo/x/A.csproj]`) or a project's own, without a line
 * (`/repo/x/A.csproj : error NU1004: message`). Its file is as MSBuild writes it.
 */
export function msbuildProblem(line: string): Problem | undefined {
  const located = /^\s*(\S.*?\.(?:cs|csproj|props|targets|slnx))\((\d+),\d+\): (?:error|warning) ([A-Z]\w*: .+?)(?: \[[^\]]+\])?$/u.exec(
    line,
  )
  if (located?.[1] !== undefined && located[3] !== undefined) {
    return {file: located[1], line: Number(located[2]), message: located[3]}
  }
  const project = /^\s*(\S.*?\.(?:csproj|props|targets|slnx)) : (?:error|warning) ([A-Z]\w*: .+?)(?: \[[^\]]+\])?$/u.exec(line)
  if (project?.[1] !== undefined && project[2] !== undefined) {
    return {file: project[1], line: undefined, message: project[2]}
  }
  return undefined
}
