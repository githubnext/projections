package com.githubnext.projections.extractor;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.SecureDirectoryStream;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.BasicFileAttributeView;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/**
 * Reading a file below a directory without following a symlink at any component, even one swapped in after its path
 * was checked, as the other SDKs do with {@code openat} and {@code O_NOFOLLOW}: each directory is opened relative to
 * the one before it, refusing a link, through {@link SecureDirectoryStream}, which the JDK offers on Linux and, from
 * Java 24, on macOS. Where it doesn't (Windows, macOS before Java 24), a read is refused rather than made by checking
 * each component and then opening the path, which a component swapped for a link in between would escape.
 */
final class NoFollow {
    /**
     * How long opening a directory or file may take: one swapped for a FIFO would wait for a writer forever, and Java
     * opens nothing without blocking.
     */
    static final long OPEN_SECONDS = 30;

    /** How much of a file one read takes. */
    private static final int READ_CHUNK_BYTES = 64 * 1024;

    /** Each open's own thread, which a FIFO may keep waiting; a daemon, so it never keeps the extractor alive. */
    private static final java.util.concurrent.Executor THREAD = task -> {
        Thread thread = new Thread(task, "projections-open");
        thread.setDaemon(true);
        thread.start();
    };

    private NoFollow() {}

    /** Something to open that may throw. */
    @FunctionalInterface
    interface Opening<T> {
        T open() throws IOException;
    }

    /**
     * Whether a path whose attributes (read without following it) are {@code attributes} is a link to refuse: a symlink,
     * or, on Windows, a junction or another reparse point, which the JDK reports as a directory that is also "other".
     */
    static boolean linkLike(BasicFileAttributes attributes) {
        return attributes.isSymbolicLink() || (attributes.isDirectory() && attributes.isOther());
    }

    /** Whether this JDK, on this platform, opens a directory relative to another without following a link. */
    static boolean available(Path directory) throws IOException {
        try (DirectoryStream<Path> stream = Files.newDirectoryStream(directory)) {
            return stream instanceof SecureDirectoryStream;
        }
    }

    /** The bytes of the regular file {@code segments} names under {@code root}, at most {@code maxBytes}. */
    static byte[] readBeneath(Path root, List<String> segments, Path shown, int maxBytes) throws IOException {
        try (DirectoryStream<Path> top = Files.newDirectoryStream(root)) {
            if (!(top instanceof SecureDirectoryStream<Path> secure)) {
                throw new IOException(unavailable());
            }
            return read(secure, segments, shown, maxBytes);
        }
    }

    /** Why a read is refused where the JDK offers no {@link SecureDirectoryStream}. */
    static String unavailable() {
        return "Reading the examined revision's files without following a symlink needs a directory walk the JDK offers on "
                + "Linux, and on macOS from Java 24 (SecureDirectoryStream); this is Java " + Runtime.version().feature()
                + " on " + System.getProperty("os.name") + ", so the SDK refuses to read rather than risk reading outside "
                + "the revision";
    }

    private static byte[] read(SecureDirectoryStream<Path> top, List<String> segments, Path shown, int maxBytes)
            throws IOException {
        List<SecureDirectoryStream<Path>> opened = new ArrayList<>();
        try {
            SecureDirectoryStream<Path> directory = top;
            for (String segment : segments.subList(0, segments.size() - 1)) {
                SecureDirectoryStream<Path> parent = directory;
                directory = bounded(() -> parent.newDirectoryStream(Path.of(segment), LinkOption.NOFOLLOW_LINKS), shown);
                opened.add(directory);
            }
            Path name = Path.of(segments.get(segments.size() - 1));
            SecureDirectoryStream<Path> parent = directory;
            BasicFileAttributes attributes = parent
                    .getFileAttributeView(name, BasicFileAttributeView.class, LinkOption.NOFOLLOW_LINKS)
                    .readAttributes();
            if (!attributes.isRegularFile()) {
                throw new IOException("Not a regular file: " + shown);
            }
            try (SeekableByteChannel channel = bounded(
                    () -> parent.newByteChannel(name, Set.of(StandardOpenOption.READ, LinkOption.NOFOLLOW_LINKS)), shown)) {
                return read(channel, shown, maxBytes);
            }
        } finally {
            for (SecureDirectoryStream<Path> directory : opened) {
                directory.close();
            }
        }
    }

    /** What {@code opening} opens, unless it takes longer than {@link #OPEN_SECONDS}, as a FIFO waiting for a writer does. */
    static <T> T bounded(Opening<T> opening, Path shown) throws IOException {
        return bounded(opening, shown, OPEN_SECONDS);
    }

    /** What {@code opening} opens, unless it takes longer than {@code seconds}. */
    static <T> T bounded(Opening<T> opening, Path shown, long seconds) throws IOException {
        CompletableFuture<T> opened = CompletableFuture.supplyAsync(() -> {
            try {
                return opening.open();
            } catch (IOException failed) {
                throw new java.io.UncheckedIOException(failed);
            }
        }, THREAD);
        try {
            return opened.get(seconds, TimeUnit.SECONDS);
        } catch (TimeoutException waiting) {
            throw new IOException("Not a regular file or directory: " + shown + " didn't open in " + seconds
                    + " seconds, as a FIFO waiting for a writer doesn't", waiting);
        } catch (ExecutionException failed) {
            Throwable cause = failed.getCause();
            if (cause instanceof java.io.UncheckedIOException unchecked) {
                throw unchecked.getCause();
            }
            throw new IOException("Cannot open " + shown, cause);
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            throw new IOException("Interrupted opening " + shown, interrupted);
        }
    }

    /** All of {@code channel}, failing past {@code maxBytes}: the file may grow while it is read. */
    private static byte[] read(SeekableByteChannel channel, Path path, int maxBytes) throws IOException {
        if (channel.size() > maxBytes) {
            throw new IOException(path + " exceeds " + maxBytes + " bytes");
        }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream((int) channel.size());
        ByteBuffer chunk = ByteBuffer.allocate(READ_CHUNK_BYTES);
        while (channel.read(chunk) > 0) {
            bytes.write(chunk.array(), 0, chunk.position());
            chunk.clear();
            if (bytes.size() > maxBytes) {
                throw new IOException(path + " exceeded " + maxBytes + " bytes while reading");
            }
        }
        return bytes.toByteArray();
    }
}
