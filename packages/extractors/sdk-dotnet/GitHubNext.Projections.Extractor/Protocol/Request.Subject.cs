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
    /// a schema file), is one of the project's <see cref="Files"/> or a folder holding some. <see cref="Finish"/>
    /// reports the subject's <c>presence</c>: <c>absent</c> when no anchor checked exists (the extraction must then have
    /// no items, and names those anchors in <c>missingInputs</c>), else <c>present</c>, when anchors checked beside one
    /// that exists, such as a fallback location, aren't missing. Don't check inputs whose absence leaves the subject in
    /// place this way.
    /// </summary>
    public bool SubjectExists(string path)
    {
        var name = AnchorName(path, glob: false);
        CheckAnchorScope(name);
        var exists = name.Length == 0 || Listing().Any(file => file == name || file.StartsWith(name + "/", StringComparison.Ordinal));
        Record(name, exists);
        return exists;
    }

    /// <summary>
    /// <see cref="SubjectExists"/> for a glob anchor: whether <paramref name="pattern"/> (<c>*</c> within a folder,
    /// <c>**</c> across folders, <c>?</c> one character) matches one of the project's <see cref="Files"/>. One that
    /// matches none is a missing input when no anchor exists. A literal outside the declared scope raises the same
    /// error as <see cref="SubjectExists"/>. A pattern with a wildcard is matched within the listed scope: the runner
    /// expands the scope's own globs against each revision, so the scope can't tell a pattern whose files the revision
    /// lacks from one outside it.
    /// </summary>
    public bool SubjectMatches(string pattern)
    {
        var name = AnchorName(pattern, glob: true);
        if (!name.Contains('*') && !name.Contains('?'))
        {
            CheckAnchorScope(name);
        }

        var expression = Glob(name);
        var matches = Listing().Any(expression.IsMatch);
        Record(name, matches);
        return matches;
    }

    private void CheckAnchorScope(string name)
    {
        // An anchor outside a declared scope is an error, not absence: the revision's files there aren't listed.
        // It is in the scope when Scope or DeclaredScope holds it, the latter matched as the runner matches its globs, so
        // an anchor a glob declares is absent at a revision that lacks it.
        var repositoryPath = Project.Length == 0 ? name : $"{Project}/{name}";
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
    /// project itself, which only a path anchor may name.
    /// </summary>
    private static string AnchorName(string? anchor, bool glob)
    {
        if (string.IsNullOrWhiteSpace(anchor))
        {
            throw new ArgumentException(Messages.Say(Messages.AnchorInvalid, ("anchor", Words.Quoted(anchor))));
        }

        if (anchor.StartsWith('/') || anchor.Split('/').Contains(".."))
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
