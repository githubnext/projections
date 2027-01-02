using System.Text;
using System.Text.RegularExpressions;

namespace GitHubNext.Projections.Extractor;

public sealed partial class Request
{
    private readonly SortedSet<string> _missing = new(ByteOrder.Instance);
    private bool _checked;
    private bool _found;

    /// <summary>
    /// Whether <paramref name="path"/>, an anchor of what the projection describes (its subject: a workflow, a manifest,
    /// a schema file), is one of the revision's files or a folder holding some. It is a path the definition declares,
    /// in the project: its <c>.</c> and <c>..</c> steps are resolved by their text, so it may leave the project but
    /// never the repository, and one holding a <c>\</c> is refused, saying to use <c>/</c>. <see cref="Finish"/>
    /// reports the subject's <c>presence</c>: <c>absent</c> when no anchor checked exists (the extraction must then have
    /// no items, and names those anchors in <c>missingInputs</c>), else <c>present</c>, when anchors checked beside one
    /// that exists, such as a fallback location, aren't missing. Don't check inputs whose absence leaves the subject in
    /// place this way.
    /// </summary>
    public bool SubjectExists(string path)
    {
        var name = AnchorName(path, glob: false);
        // Resolved from its text as given: its name drops a leading `./`, which would leave `.//a.txt` rooted.
        var repositoryPath = AnchorPath(path, path);
        CheckAnchorScope(name, repositoryPath);
        var exists = name.Length == 0 || InRevision(repositoryPath);
        Record(name, exists);
        return exists;
    }

    /// <summary>
    /// <see cref="SubjectExists"/> for a glob anchor: whether <paramref name="pattern"/> (<c>*</c> within a folder,
    /// <c>**</c> across folders, <c>?</c> one character) matches one of the project's <see cref="Files"/>. Its <c>.</c>
    /// and <c>..</c> steps are resolved by their text, and one that climbs above the repository or holds a <c>\</c> is
    /// refused. One that matches none is a missing input when no anchor exists. A literal outside the declared scope
    /// raises the same error as <see cref="SubjectExists"/>. A pattern with a wildcard is matched within the listed
    /// scope: the runner expands the scope's own globs against each revision, so the scope can't tell a pattern whose
    /// files the revision lacks from one outside it.
    /// </summary>
    public bool SubjectMatches(string pattern)
    {
        var name = GlobAnchor(pattern);
        if (!name.Contains('*') && !name.Contains('?'))
        {
            CheckAnchorScope(name, AnchorPath(pattern, name));
        }

        var expression = Glob(name);
        var matches = Listing().Any(expression.IsMatch);
        Record(name, matches);
        return matches;
    }

    /// <summary>
    /// The glob anchor <paramref name="pattern"/> as the extraction names it (<see cref="AnchorName"/>), with its
    /// <c>.</c> and <c>..</c> steps resolved by their text, so it names what it matches; refused when it climbs above
    /// the repository.
    /// </summary>
    private string GlobAnchor(string pattern)
    {
        var name = AnchorName(pattern, glob: true);
        if (!pattern.Split('/').Any(step => step is "." or ".."))
        {
            return name;
        }

        // Checked as written, so a step that holds a NUL or (on Windows) a drive can't drop out before it is seen.
        _ = AnchorPath(pattern, pattern);
        var resolved = RepositoryPaths.Lexical(pattern);
        if (resolved.Length == 0)
        {
            throw new ArgumentException(Messages.Say(Messages.AnchorInvalid, ("anchor", Words.Quoted(pattern))));
        }

        return resolved;
    }

    /// <summary>
    /// The anchor <paramref name="name"/>, as <paramref name="anchor"/> gave it, as a repository-relative path: an error
    /// when it leaves the repository.
    /// </summary>
    private string AnchorPath(string anchor, string name)
    {
        try
        {
            return RepositoryPath(name);
        }
        catch (ExtractorInputException)
        {
            throw new ArgumentException(Messages.Say(Messages.AnchorOutsideProject, ("anchor", Words.Quoted(anchor))));
        }
    }

    /// <summary>
    /// Whether the repository-relative <paramref name="path"/> is the project, the repository's root, or one of the
    /// revision's files in the scope or a folder holding some.
    /// </summary>
    private bool InRevision(string path)
    {
        if (path.Length == 0 || path == Project)
        {
            return true;
        }

        var files = RevisionFiles();
        if (files.Contains(path) && InScope(path))
        {
            return true;
        }

        var inside = path + "/";
        return files.Any(file => file.StartsWith(inside, StringComparison.Ordinal) && InScope(file));
    }

    private void CheckAnchorScope(string name, string repositoryPath)
    {
        // An anchor outside a declared scope is an error, not absence: the revision's files there aren't listed.
        // It is in the scope when Scope or DeclaredScope holds it, the latter matched as the runner matches its globs, so
        // an anchor a glob declares is absent at a revision that lacks it.
        if (name.Length == 0 || Repository.Scope is not { } scope || InScope(repositoryPath)
            || (Repository.DeclaredScope is { } declared && ScopeGlob.WithinDeclared(declared, repositoryPath)))
        {
            return;
        }

        throw new ArgumentException(Messages.Say(
            Messages.AnchorOutsideScope,
            ("anchor", Words.Quoted(repositoryPath)),
            ("scope", string.Join(", ", Repository.DeclaredScope ?? scope))));
    }

    private void Record(string name, bool exists)
    {
        _checked = true;
        _found |= exists;
        if (!exists)
        {
            _missing.Add(name);
        }
    }

    /// <summary>
    /// An anchor as the extraction names it: without a leading <c>./</c> or a trailing <c>/</c>; <c>""</c> for the
    /// project itself, which only a path anchor may name. One holding a <c>\</c> or starting at <c>/</c> is refused.
    /// </summary>
    private static string AnchorName(string? anchor, bool glob)
    {
        if (string.IsNullOrWhiteSpace(anchor))
        {
            throw new ArgumentException(Messages.Say(Messages.AnchorInvalid, ("anchor", Words.Quoted(anchor))));
        }

        if (anchor.Contains('\\', StringComparison.Ordinal))
        {
            throw new ArgumentException(Messages.Say(Messages.PathBackslash, ("path", anchor)));
        }

        // An anchor may leave the project (`..`), which SubjectExists checks, but never start at the repository's root.
        if (anchor.StartsWith('/'))
        {
            throw new ArgumentException(Messages.Say(Messages.AnchorOutsideProject, ("anchor", Words.Quoted(anchor))));
        }

        var start = 0;
        while (anchor.AsSpan(start).StartsWith("./", StringComparison.Ordinal))
        {
            start += 2;
        }

        var end = anchor.Length;
        while (end > start && anchor[end - 1] == '/')
        {
            end--;
        }

        var name = anchor[start..end];
        if (name is not ("." or ""))
        {
            return name;
        }

        if (glob)
        {
            throw new ArgumentException(Messages.Say(Messages.AnchorInvalid, ("anchor", Words.Quoted(anchor))));
        }

        return "";
    }

    /// <summary><paramref name="pattern"/> in the shared glob grammar: <c>*</c> within a segment, <c>**</c> across them, <c>**/</c> any folders, <c>?</c> one character.</summary>
    private static Regex Glob(string pattern)
    {
        var source = new StringBuilder("^");
        for (var index = 0; index < pattern.Length; index++)
        {
            var character = pattern[index];
            if (character == '*' && index + 1 < pattern.Length && pattern[index + 1] == '*')
            {
                index++;
                var folders = index + 1 < pattern.Length && pattern[index + 1] == '/';
                index += folders ? 1 : 0;
                source.Append(folders ? "(?:.*/)?" : ".*");
            }
            else if (character == '*')
            {
                source.Append("[^/]*");
            }
            else if (character == '?')
            {
                // One character, not one UTF-16 code unit: a surrogate pair is one, never two halves, as the other SDKs count it.
                source.Append(@"(?:[\uD800-\uDBFF][\uDC00-\uDFFF]|[^/\uD800-\uDFFF])");
            }
            else
            {
                source.Append(Regex.Escape(character.ToString()));
            }
        }

        return new Regex(source.Append(@"\z").ToString(), RegexOptions.CultureInvariant);
    }
}
