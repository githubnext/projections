package com.githubnext.projections.extractor;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.SecureDirectoryStream;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.BasicFileAttributeView;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * Paths in the examined revision: repository-relative paths that never leave the repository, files read without
 * traversing a symlink, and the file names Windows can't create. A request's {@link Request#repositoryPath},
 * {@link Request#readBytes} and {@link Request#readText} use them for its revision.
 */
public final class RepositoryPaths {
    /** The most a file read as text ({@link Request#readText}) may hold: 32 MiB. */
    public static final int MAX_READ_BYTES = 32 * 1024 * 1024;

    /** How much of a file one read takes. */
    private static final int READ_CHUNK_BYTES = 64 * 1024;

    private RepositoryPaths() {}

    /**
     * {@code relative}, a repository-relative path, as a {@code /}-separated one: {@code .} and empty segments drop, and
     * the repository's root is empty. {@code \} separates segments only on Windows; elsewhere it is a character of a
     * file's name, as Git and the file system treat it.
     *
     * @param relative the path
     * @return the normalized path
     * @throws ExtractorInputException the path is rooted, holds a NUL or has a {@code ..} segment
     */
    public static String normalize(String relative) throws ExtractorInputException {
        return String.join("/", segments(relative));
    }

    /**
     * {@code relative}, a path in the project {@code project} (repository-relative, empty for the repository's root), as
     * a repository-relative {@code /}-separated path, joined lexically: {@code .} and empty segments drop, and each
     * {@code ..} climbs one directory, out of the project if it must, but never out of the repository.
     *
     * @param project the project, repository-relative
     * @param relative the path in it
     * @return the repository-relative path
     * @throws ExtractorInputException the path is rooted, holds a NUL or climbs out of the repository
     */
    public static String join(String project, String relative) throws ExtractorInputException {
        if (leavesAtOnce(project) || leavesAtOnce(relative)) {
            throw outsideRepository(relative);
        }
        List<String> parts = new ArrayList<>();
        List<String> given = new ArrayList<>(split(project));
        given.addAll(split(relative));
        for (String part : given) {
            if (part.equals("..")) {
                if (parts.isEmpty()) {
                    throw outsideRepository(relative);
                }
                parts.remove(parts.size() - 1);
            } else if (!part.isEmpty() && !part.equals(".")) {
                parts.add(part);
            }
        }
        return String.join("/", parts);
    }

    /**
     * The file or directory {@code relative} (repository-relative) names under {@code root}, checked segment by segment:
     * every parent is a directory, none is a symlink, and the path itself exists and isn't a symlink, unless
     * {@code allowFinalSymlink} or {@code allowMissing} allow it.
     *
     * @param root the repository's root directory
     * @param relative the repository-relative path
     * @param allowFinalSymlink whether the path itself may be a symlink (never one of its parents)
     * @param allowMissing whether the path (or a parent of it) may not exist
     * @return the path under {@code root}
     * @throws ExtractorInputException the path is refused, saying why
     */
    public static Path resolve(Path root, String relative, boolean allowFinalSymlink, boolean allowMissing)
            throws ExtractorInputException {
        List<String> segments = segments(relative);
        Path cursor = root;
        for (int index = 0; index < segments.size(); index++) {
            cursor = cursor.resolve(segments.get(index));
            boolean last = index + 1 == segments.size();
            BasicFileAttributes entry = entry(cursor, relative, allowMissing);
            if (entry == null) {
                continue;
            }
            if (entry.isSymbolicLink() && !(allowFinalSymlink && last)) {
                throw new ExtractorInputException("Extractor input may not traverse symlinks: " + relative, relative);
            }
            if (!last && !entry.isDirectory()) {
                throw new ExtractorInputException("Extractor input parent must be a directory: " + relative, relative);
            }
        }
        return cursor;
    }

    /**
     * Why Windows can't create {@code fileName} (a {@code /}-separated path), or null when it can: a character it
     * doesn't allow in file names, a trailing dot or space it would drop, or a reserved device name. It answers the same
     * on every platform.
     *
     * @param fileName the path
     * @return why, or null
     */
    public static String windowsReason(String fileName) {
        return WindowsNames.reason(fileName);
    }

    /**
     * The bytes of the regular file {@code relative} under {@code root}, at most {@code maxBytes}, never through a
     * symlink at any component below {@code root}: on Linux and macOS each directory is opened relative to the one
     * before it without following a symlink, so one swapped in after the path was checked isn't followed either.
     */
    static byte[] readBeneath(Path root, String relative, int maxBytes) throws IOException {
        List<String> segments = segments(relative);
        if (segments.isEmpty()) {
            throw new IOException("Not a regular file: " + root);
        }
        try (DirectoryStream<Path> top = Files.newDirectoryStream(root)) {
            if (top instanceof SecureDirectoryStream<Path> secure) {
                return readSecurely(secure, segments, root.resolve(relative), maxBytes);
            }
        }
        // Where the platform opens no directory relative to another (Windows), the path was checked segment by segment.
        Path path = resolve(root, relative, false, false);
        try (SeekableByteChannel channel = Files.newByteChannel(path, Set.of(StandardOpenOption.READ, LinkOption.NOFOLLOW_LINKS))) {
            return read(channel, path, maxBytes);
        }
    }

    private static byte[] readSecurely(SecureDirectoryStream<Path> top, List<String> segments, Path path, int maxBytes)
            throws IOException {
        List<SecureDirectoryStream<Path>> opened = new ArrayList<>();
        try {
            SecureDirectoryStream<Path> directory = top;
            for (String segment : segments.subList(0, segments.size() - 1)) {
                directory = directory.newDirectoryStream(Path.of(segment), LinkOption.NOFOLLOW_LINKS);
                opened.add(directory);
            }
            Path name = Path.of(segments.get(segments.size() - 1));
            BasicFileAttributes attributes = directory
                    .getFileAttributeView(name, BasicFileAttributeView.class, LinkOption.NOFOLLOW_LINKS)
                    .readAttributes();
            if (!attributes.isRegularFile()) {
                throw new IOException("Not a regular file: " + path);
            }
            try (SeekableByteChannel channel =
                    directory.newByteChannel(name, Set.of(StandardOpenOption.READ, LinkOption.NOFOLLOW_LINKS))) {
                return read(channel, path, maxBytes);
            }
        } finally {
            for (SecureDirectoryStream<Path> directory : opened) {
                directory.close();
            }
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

    /** The segments of the repository-relative {@code relative}, refusing one that leaves it. */
    private static List<String> segments(String relative) throws ExtractorInputException {
        List<String> segments = new ArrayList<>();
        for (String segment : split(relative)) {
            if (!segment.isEmpty() && !segment.equals(".")) {
                segments.add(segment);
            }
        }
        if (leavesAtOnce(relative) || segments.contains("..")) {
            throw outsideRepository(relative);
        }
        return segments;
    }

    /** {@code path}'s segments: split at {@code /}, and on Windows at {@code \} too. */
    private static List<String> split(String path) {
        return List.of(path.split(ToolPath.windows() ? "[/\\\\]" : "/", -1));
    }

    /** Whether {@code path} holds a NUL or starts at a root or (on Windows) a drive. */
    private static boolean leavesAtOnce(String path) {
        boolean rooted = !path.isEmpty() && (path.charAt(0) == '/' || (ToolPath.windows() && path.charAt(0) == '\\'));
        boolean drive = ToolPath.windows() && path.length() > 1 && path.charAt(1) == ':';
        return path.indexOf('\0') >= 0 || rooted || drive;
    }

    private static ExtractorInputException outsideRepository(String relative) {
        return new ExtractorInputException("Path must stay within the repository: " + relative, relative);
    }

    /** What is at {@code path}, not following a symlink, or null when nothing is and {@code allowMissing} allows that. */
    private static BasicFileAttributes entry(Path path, String relative, boolean allowMissing) throws ExtractorInputException {
        try {
            return Files.readAttributes(path, BasicFileAttributes.class, LinkOption.NOFOLLOW_LINKS);
        } catch (NoSuchFileException missing) {
            if (allowMissing) {
                return null;
            }
            throw new ExtractorInputException("Cannot access extractor input " + relative, relative, missing);
        } catch (IOException | SecurityException unreadable) {
            throw new ExtractorInputException("Cannot access extractor input " + relative, relative, unreadable);
        }
    }
}
