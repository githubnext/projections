package projections.spring;

import java.util.regex.Pattern;

/** What the helper shares with the extractor that runs it. */
final class Constants {
    private Constants() {}

    /**
     * The stderr line that precedes the helper's diagnosis of its failure, the last thing it writes. The extractor
     * ({@code FAILURE_MARKER} in {@code src/constants.rs}) reports the line after it as its own error, so neither the
     * application's logging and stack traces before it nor the build's warnings can stand in for it.
     */
    static final String FAILURE_MARKER = "Projections.Spring failure:";

    /** A line break and the spaces around it, which the diagnosis replaces with one space to stay on one line. */
    static final Pattern LINE_BREAK = Pattern.compile("\\s*\\R\\s*");
}
