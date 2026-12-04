package projections.spring;

import java.io.File;
import java.io.IOException;
import java.net.URI;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * Names the files on the runtime classpath without where the build or the user's caches put them, because that
 * differs between machines and runs. A file in a classpath directory is named relative to it
 * ({@code file [/repo/target/classes/messages.properties]} is {@code file [messages.properties]}) and a jar by its file
 * name ({@code URL [jar:file:/home/me/.m2/repository/…/common.jar!/messages.properties]} is
 * {@code URL [jar:common.jar!/messages.properties]}).
 */
final class ClasspathNames {
    /** Each way a message can spell a classpath entry, longest first so a nested entry is replaced whole, and its replacement. */
    private final Map<String, String> replacements;

    private ClasspathNames(Map<String, String> replacements) {
        this.replacements = replacements;
    }

    /** The entries of this JVM's runtime classpath: the application's class and resource directories, its modules and its dependencies. */
    static ClasspathNames ofRuntime() {
        List<Path> entries = new ArrayList<>();
        for (String entry : System.getProperty("java.class.path", "").split(File.pathSeparator)) {
            try {
                if (!entry.isEmpty()) entries.add(Path.of(entry));
            } catch (RuntimeException ignored) {
                // An entry that is not a path names no file.
            }
        }
        return of(entries);
    }

    /**
     * Each directory and file is spelled as given and as resolved, with native and URL separators, and as a URL path
     * (percent-encoded, as the class loader's resource URLs are); a jar also inside a {@code jar:file:} URL.
     */
    static ClasspathNames of(List<Path> entries) {
        Map<String, String> replacements = new TreeMap<>(Comparator.comparingInt(String::length).reversed().thenComparing(Comparator.naturalOrder()));
        for (Path entry : entries) {
            boolean directory = Files.isDirectory(entry);
            if (!directory && !Files.isRegularFile(entry)) continue;
            String name = directory ? "" : entry.getFileName().toString();
            for (Path spelling : spellings(entry)) {
                // The filesystem root is a prefix of every path, not where the build put anything.
                if (spelling.getParent() == null) continue;
                String text = spelling.toString();
                if (directory) {
                    replacements.put(text + File.separator, "");
                    replacements.put(text.replace(File.separatorChar, '/') + "/", "");
                    for (String url : urlPaths(spelling)) replacements.put(url.endsWith("/") ? url : url + "/", "");
                } else {
                    replacements.put(text, name);
                    replacements.put(text.replace(File.separatorChar, '/'), name);
                    for (String url : urlPaths(spelling)) {
                        replacements.put(url, name);
                        replacements.put("jar:file:" + url + "!/", "jar:" + name + "!/");
                        replacements.put("jar:file://" + url + "!/", "jar:" + name + "!/");
                    }
                }
            }
        }
        return new ClasspathNames(replacements);
    }

    String apply(String message) {
        String result = message;
        for (Map.Entry<String, String> replacement : replacements.entrySet()) {
            result = result.replace(replacement.getKey(), replacement.getValue());
        }
        return result;
    }

    /** The entry as given (made absolute) and as resolved, which differ through a symbolic link such as macOS's /tmp. */
    private static List<Path> spellings(Path entry) {
        Set<Path> spellings = new LinkedHashSet<>(List.of(entry.toAbsolutePath().normalize()));
        try {
            spellings.add(entry.toRealPath());
        } catch (IOException | RuntimeException ignored) {
            // An entry that cannot be resolved is only spelled as given.
        }
        return List.copyOf(spellings);
    }

    /**
     * The path as a {@code file:} URL spells it: as {@link File#toURI()} encodes it (the class loader's resource URLs
     * do), also with non-ASCII characters encoded, and as {@link Path#toUri()} does. Each starts with {@code /}, also
     * on Windows ({@code /C:/…}).
     */
    private static Set<String> urlPaths(Path path) {
        Set<String> paths = new LinkedHashSet<>();
        try {
            URI file = path.toFile().toURI();
            paths.add(file.getRawPath());
            paths.add(URI.create(file.toASCIIString()).getRawPath());
            paths.add(path.toUri().getRawPath());
        } catch (RuntimeException ignored) {
            // A path without a URL spelling is only spelled natively.
        }
        paths.removeIf(spelling -> spelling == null || spelling.isEmpty() || "/".equals(spelling));
        return paths;
    }
}
