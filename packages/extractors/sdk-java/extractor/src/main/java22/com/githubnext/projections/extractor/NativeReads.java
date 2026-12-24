package com.githubnext.projections.extractor;

import java.io.IOException;
import java.nio.file.Path;
import java.util.List;
import java.util.Locale;

/**
 * Java 22's reads through the operating system's no-follow calls, made with the foreign function API: on Linux and
 * macOS each directory is opened relative to the one before it with {@code openat} and {@code O_NOFOLLOW}
 * ({@link PosixReads}), and on Windows each directory is opened, refusing a reparse point, and held open without
 * delete sharing so it can't be swapped while the file below it opens ({@link WindowsReads}).
 */
final class NativeReads {
    /** This platform's calls, or null where there are none. */
    private static final PosixReads.Flags POSIX = PosixReads.Flags.current();

    private NativeReads() {}

    /** Whether this Java, on this platform, reads through the operating system's no-follow calls. */
    static boolean available() {
        return POSIX != null || windows();
    }

    /** The bytes of the regular file {@code segments} names under {@code root}, at most {@code maxBytes}. */
    static byte[] read(Path root, List<String> segments, Path shown, int maxBytes) throws IOException {
        if (POSIX != null) {
            return PosixReads.read(POSIX, root, segments, shown, maxBytes);
        } else if (windows()) {
            return WindowsReads.read(root, segments, shown, maxBytes);
        } else {
            throw new IOException(NoFollow.unavailable());
        }
    }

    /** Whether this is 64-bit Windows, on x64 or Arm. */
    private static boolean windows() {
        String arch = System.getProperty("os.arch", "");
        return System.getProperty("os.name", "").toLowerCase(Locale.ROOT).startsWith("windows")
                && (arch.equals("amd64") || arch.equals("aarch64"));
    }
}
