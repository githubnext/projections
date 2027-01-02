package com.githubnext.projections.extractor;

import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import com.githubnext.projections.extractor.schema.Presence;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;

/**
 * What the extractor found of its subject: the anchors {@link Request#subjectExists} and {@link Request#subjectMatches}
 * checked, and what {@link Request#finish} reports of them, its {@code missingInputs} and {@code presence}.
 */
final class Subject {
    private final TreeSet<String> missing = new TreeSet<>(ByteOrder.COMPARATOR);
    private boolean checked;
    private boolean found;

    /** Whether a repository-relative {@code path} is within {@code scope}, when it declares one. */
    static boolean inScope(List<String> scope, String path) {
        return scope == null || scope.stream().anyMatch(entry -> path.equals(entry) || path.startsWith(entry + "/"));
    }

    /**
     * Fails unless {@code path}, an anchor's repository-relative path, is within the declared scope. An anchor outside
     * a declared scope is an error, not absence: the revision's files there aren't listed. It is in the scope when
     * {@code scope} or {@code declared} holds it, the latter matched as the runner matches its globs, so an anchor a glob
     * declares is absent at a revision that lacks it.
     */
    static void requireInScope(String path, List<String> scope, List<String> declared) {
        if (inScope(scope, path) || (declared != null && ScopeGlob.withinDeclared(declared, path))) {
            return;
        }
        throw new IllegalArgumentException(Words.say(
                Messages.ANCHOR_OUTSIDE_SCOPE,
                "anchor",
                Words.quoted(path),
                "scope",
                String.join(", ", declared != null ? declared : scope)));
    }

    void record(String name, boolean exists) {
        checked = true;
        found |= exists;
        if (!exists) {
            missing.add(name);
        }
    }

    /**
     * The glob anchor {@code pattern} as the extraction names it ({@link #anchorName}), with its {@code .} and
     * {@code ..} steps resolved by their text, so it names what it matches; refused when it climbs above the repository
     * from {@code project}.
     */
    static String globAnchor(String pattern, String project) {
        String name = anchorName(pattern, true);
        List<String> steps = List.of(pattern.split("/", -1));
        if (!steps.contains(".") && !steps.contains("..")) {
            return name;
        }
        // Checked as written, so a step that holds a NUL or (on Windows) a drive can't drop out before it is seen.
        anchorPath(pattern, pattern, project);
        String resolved = RepositoryPaths.lexical(pattern);
        if (resolved.isEmpty()) {
            throw new IllegalArgumentException(Words.say(Messages.ANCHOR_INVALID, "anchor", Words.quoted(pattern)));
        }
        return resolved;
    }

    /**
     * The anchor {@code name}, as {@code anchor} gave it, as a repository-relative path from {@code project}: an error
     * when it leaves the repository.
     */
    static String anchorPath(String anchor, String name, String project) {
        try {
            return RepositoryPaths.join(project, name);
        } catch (ExtractorInputException outside) {
            // The anchor's own words alone: the path rule's would repeat them.
            throw new IllegalArgumentException(Words.say(Messages.ANCHOR_OUTSIDE_PROJECT, "anchor", Words.quoted(anchor)));
        }
    }

    /**
     * Whether the repository-relative {@code path} is the project {@code project}, the repository's root, or one of the
     * revision's {@code files} in {@code scope} or a folder holding some.
     */
    static boolean inRevision(String path, String project, Set<String> files, List<String> scope) {
        if (path.isEmpty() || path.equals(project)) {
            return true;
        } else if (files.contains(path) && inScope(scope, path)) {
            return true;
        }
        String inside = path + "/";
        return files.stream().anyMatch(file -> file.startsWith(inside) && inScope(scope, file));
    }

    /**
     * An anchor as the extraction names it: without a leading {@code ./} or a trailing {@code /}; {@code ""} for the
     * project itself, which only a path anchor may name. One holding a {@code \} or starting at {@code /} is refused.
     */
    static String anchorName(String anchor, boolean glob) {
        if (anchor == null || anchor.isBlank()) {
            throw new IllegalArgumentException(Words.say(Messages.ANCHOR_INVALID, "anchor", Words.quoted(anchor)));
        }
        if (anchor.indexOf('\\') >= 0) {
            throw new IllegalArgumentException(Words.say(Messages.PATH_BACKSLASH, "path", anchor));
        }
        // An anchor may leave the project ({@code ..}), which the request checks against the repository, but never start
        // at the repository's root.
        if (anchor.startsWith("/")) {
            throw new IllegalArgumentException(Words.say(Messages.ANCHOR_OUTSIDE_PROJECT, "anchor", Words.quoted(anchor)));
        }
        int start = 0;
        while (anchor.startsWith("./", start)) {
            start += 2;
        }
        int end = anchor.length();
        while (end > start && anchor.charAt(end - 1) == '/') {
            end--;
        }
        String name = anchor.substring(start, end);
        if (!name.equals(".") && !name.isEmpty()) {
            return name;
        } else if (glob) {
            throw new IllegalArgumentException(Words.say(Messages.ANCHOR_INVALID, "anchor", Words.quoted(anchor)));
        } else {
            return "";
        }
    }

    /** {@code pattern} in the shared glob grammar: {@code *} within a folder, {@code **} across them, {@code ?} one character. */
    static AnchorGlob glob(String pattern) {
        return AnchorGlob.of(pattern);
    }

    /**
     * Adds to {@code extraction}, normalized, the anchors it lacks, to its {@code missingInputs}, when none of those
     * checked exists or the extraction reports itself {@code absent}: once one exists, those checked beside it (a
     * fallback location, say) aren't missing. And, when the extractor checked any and the extraction doesn't report its
     * {@code presence}, its presence.
     */
    void report(JsonObject extraction) {
        boolean reportedAbsent =
                extraction.get("presence") instanceof JsonString given && given.value().equals(Presence.ABSENT);
        if (!missing.isEmpty() && (!found || reportedAbsent)) {
            JsonValue given = extraction.get("missingInputs");
            // A missingInputs that isn't an array of strings is left as given, for Projections to report.
            boolean strings = given instanceof JsonArray array && array.stream().allMatch(name -> name instanceof JsonString);
            if (given == null || strings) {
                Set<String> names = new TreeSet<>(ByteOrder.COMPARATOR);
                names.addAll(missing);
                if (given instanceof JsonArray array) {
                    array.forEach(name -> names.add(((JsonString) name).value()));
                }
                extraction.put("missingInputs", JsonArray.ofStrings(names));
            }
        }
        if (checked && !extraction.containsKey("presence")) {
            boolean items = !extraction.array("entities").isEmpty() || !extraction.array("relationships").isEmpty();
            if (!found && items) {
                throw new IllegalStateException(
                        Words.say(Messages.SUBJECT_ABSENT_WITH_ITEMS, "missing", String.join(", ", missing)));
            }
            extraction.put("presence", JsonString.of(found ? Presence.PRESENT : Presence.ABSENT));
        }
    }
}
