package com.githubnext.projections.extractors.jpa;

import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonNull;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;

/**
 * The checks a definition's input values get, in the words the SDKs' value helpers use, so an input given by hand is
 * checked as its input is. Each throws an {@link IllegalArgumentException} saying what the value must be.
 */
final class InputValues {
    private InputValues() {}

    /** {@code value}, text that isn't blank and has no NUL, or fails naming it {@code label}. */
    static String text(JsonValue value, String label) {
        if (!(value instanceof JsonString string)) {
            throw new IllegalArgumentException(label + " must be a nonempty string");
        } else if (Text.blank(string.value()) || string.value().indexOf('\0') >= 0) {
            throw new IllegalArgumentException(label + " must be a nonempty string without NULs");
        } else {
            return string.value();
        }
    }

    /** {@code value}, an array of {@link #text} each named {@code label}. */
    static List<String> strings(JsonValue value, String label) {
        if (!(value instanceof JsonArray array)) {
            throw new IllegalArgumentException(label + " must be an array");
        }
        List<String> strings = new ArrayList<>();
        for (JsonValue item : array) {
            strings.add(text(item, label));
        }
        return strings;
    }

    /** {@code value}, an object, or fails naming it {@code label}. */
    static JsonObject object(JsonValue value, String label) {
        if (value instanceof JsonObject object) {
            return object;
        }
        throw new IllegalArgumentException(label + " must be an object");
    }

    /** The input {@code name} of {@code inputs}, as {@link #text}: {@code fallback} when it is absent or null. */
    static String input(JsonObject inputs, String name, String fallback) {
        JsonValue value = inputs.get(name);
        if (value != null && value != JsonNull.NULL) {
            return text(value, "inputs." + name);
        } else if (fallback == null) {
            throw new IllegalArgumentException("inputs." + name + " must be a nonempty string");
        } else {
            return fallback;
        }
    }

    /**
     * {@code pattern} in the Rust SDK's glob grammar: {@code **}{@code /} any folders (none included), {@code **} any
     * characters, {@code *} any but {@code /}, {@code ?} one but {@code /}, everything else itself, matched whole. As
     * in
     * Rust's {@code regex}, {@code .} doesn't match a line feed.
     */
    static Pattern glob(String pattern) {
        StringBuilder source = new StringBuilder();
        int[] chars = pattern.codePoints().toArray();
        for (int at = 0; at < chars.length; at++) {
            int c = chars[at];
            if (c == '*' && at + 1 < chars.length && chars[at + 1] == '*') {
                at++;
                if (at + 1 < chars.length && chars[at + 1] == '/') {
                    at++;
                    source.append("(?:.*/)?");
                } else {
                    source.append(".*");
                }
            } else if (c == '*') {
                source.append("[^/]*");
            } else if (c == '?') {
                source.append("[^/]");
            } else {
                source.append(Pattern.quote(Character.toString(c)));
            }
        }
        return Pattern.compile(source.toString(), Pattern.UNIX_LINES);
    }
}
