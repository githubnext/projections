package com.githubnext.projections.extractor;

import com.githubnext.projections.extractor.ScopeGlob.Kind;
import com.githubnext.projections.extractor.ScopeGlob.Span;
import com.githubnext.projections.extractor.ScopeGlob.Token;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;

/**
 * How deep the runner's matcher nests a scope glob's regular expression (packages/extractors/sdk/src/runner_globs.rs),
 * for ScopeGlobParser. regex-syntax, its parser, counts a level for each group, alternation, sequence of more than one
 * item, repetition and bracketed class, and for a class's union of more than one member.
 */
final class ScopeGlobNesting {
    /**
     * The deepest a glob's regular expression may nest: regex-syntax's limit, which globset's regex compiler keeps. A
     * sequence, class or star inside alternatives nests a level more, so a glob within the alternatives' limit can still
     * nest past it ({@code {a{a{…},b},b}} does at 84 groups).
     */
    private static final int MAX_NESTING = 250;

    /**
     * What the runner's matcher writes for a token in its regular expression: how many items it adds to the sequence
     * it's in, and how deep the deepest of them nests.
     */
    record Written(int items, int nesting) {}

    /**
     * What the runner's matcher writes for each token whose writing is fixed: {@code ?} is {@code [^/]}, {@code *} is
     * {@code [^/]*}, {@code **}{@code /} is {@code (?:/?|.*}{@code /)}, {@code /**}{@code /} is
     * {@code (?:/|/.*}{@code /)} and a trailing {@code /**} is {@code /} then {@code .*}.
     */
    private static final Map<Kind, Written> FIXED = Map.of(
            Kind.ANY, new Written(1, 1),
            Kind.ZERO_OR_MORE, new Written(1, 2),
            Kind.RECURSIVE_PREFIX, new Written(1, 4),
            Kind.RECURSIVE_ZERO_OR_MORE, new Written(1, 4),
            Kind.RECURSIVE_SUFFIX, new Written(2, 1));

    private ScopeGlobNesting() {}

    /** How many items the runner's matcher writes for {@code character}: its UTF-8 bytes, each one. */
    private static int bytes(String character) {
        return character.getBytes(StandardCharsets.UTF_8).length;
    }

    /**
     * What the runner's matcher writes for {@code token}: a literal is its bytes; a class is bracketed, and a union of
     * its members' bytes when more than one (a range writes its start's bytes and its end's, the last of one and the
     * first of the other a range); and alternatives are what their parser noted as it closed them.
     */
    private static Written written(Token token) {
        return switch (token.kind()) {
            case LITERAL -> new Written(bytes(token.character()), 0);
            case CLASS -> {
                int members = 0;
                for (Span span : token.ranges()) {
                    members += span.from().equals(span.to())
                            ? bytes(span.from())
                            : bytes(span.from()) + bytes(span.to()) - 1;
                }
                yield new Written(1, members == 1 ? 1 : 2);
            }
            case ALTERNATES -> token.written();
            default -> FIXED.get(token.kind());
        };
    }

    /**
     * How deep {@code tokens} nest as the runner's matcher writes them in a sequence, a level more when that holds more
     * than one item, or -1 when they write nothing.
     */
    private static int sequence(List<Token> tokens) {
        int items = 0;
        int nesting = 0;
        for (Token token : tokens) {
            Written each = written(token);
            items += each.items();
            nesting = Math.max(nesting, each.nesting());
        }
        if (items == 0) {
            return -1;
        } else if (items == 1) {
            return nesting;
        } else {
            return nesting + 1;
        }
    }

    /**
     * What the runner's matcher writes for alternatives of {@code branches}: nothing when no branch writes anything, else
     * a group, holding an alternation of those that do when more than one does.
     */
    static Written alternates(List<List<Token>> branches) {
        int parts = 0;
        int deepest = 0;
        for (List<Token> branch : branches) {
            int nesting = sequence(branch);
            if (nesting >= 0) {
                parts++;
                deepest = Math.max(deepest, nesting);
            }
        }
        if (parts == 0) {
            return new Written(0, 0);
        } else if (parts == 1) {
            return new Written(1, deepest + 1);
        } else {
            return new Written(1, deepest + 2);
        }
    }

    /**
     * Whether the runner's matcher's regular expression for {@code tokens}, the sequence {@code (?-u)^…$}, nests deeper
     * than its parser takes.
     */
    static boolean tooDeep(List<Token> tokens) {
        int deepest = 0;
        for (Token token : tokens) {
            deepest = Math.max(deepest, written(token).nesting());
        }
        return 1 + deepest > MAX_NESTING;
    }
}
