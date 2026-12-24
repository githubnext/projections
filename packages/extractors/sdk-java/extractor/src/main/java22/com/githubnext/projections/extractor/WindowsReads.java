package com.githubnext.projections.extractor;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;
import static java.lang.foreign.ValueLayout.JAVA_INT;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.StructLayout;
import java.lang.foreign.SymbolLookup;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.VarHandle;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileSystemException;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * Reading a file below a directory on Windows as the .NET SDK does: the root and each directory below it are opened in
 * turn, refusing a reparse point (a symlink or a junction), and held open without delete sharing, so none can be
 * renamed or replaced while the next one, and at last the file, opens; the file is opened without following a reparse
 * point and read only if it is a regular file on disk.
 */
@SuppressWarnings("restricted")
final class WindowsReads {
    /** {@code GENERIC_READ}. */
    private static final int GENERIC_READ = 0x80000000;
    /** {@code FILE_READ_ATTRIBUTES}, all a directory held open needs. */
    private static final int FILE_READ_ATTRIBUTES = 0x80;
    /** {@code FILE_SHARE_READ | FILE_SHARE_WRITE}: never {@code FILE_SHARE_DELETE}, so a held directory can't move. */
    private static final int SHARE_ALL_BUT_DELETE = 0x1 | 0x2;
    /** {@code OPEN_EXISTING}. */
    private static final int OPEN_EXISTING = 3;
    /** {@code FILE_FLAG_BACKUP_SEMANTICS}, which opening a directory needs. */
    private static final int BACKUP_SEMANTICS = 0x02000000;
    /** {@code FILE_FLAG_OPEN_REPARSE_POINT}: open a symlink or junction itself, never what it points to. */
    private static final int OPEN_REPARSE_POINT = 0x00200000;
    /** {@code FILE_ATTRIBUTE_DIRECTORY}. */
    private static final int ATTRIBUTE_DIRECTORY = 0x10;
    /** {@code FILE_ATTRIBUTE_REPARSE_POINT}: a symlink, a junction or another reparse point. */
    private static final int ATTRIBUTE_REPARSE_POINT = 0x400;
    /** {@code FILE_TYPE_DISK}: a file on disk, not a pipe or a device. */
    private static final int FILE_TYPE_DISK = 1;
    /** {@code ERROR_FILE_NOT_FOUND} and {@code ERROR_PATH_NOT_FOUND}. */
    private static final List<Integer> NOT_FOUND = List.of(2, 3);
    /** The size of {@code BY_HANDLE_FILE_INFORMATION}, whose first field is the attributes. */
    private static final int FILE_INFORMATION_BYTES = 52;
    /** How much of a file one read takes. */
    private static final int READ_CHUNK_BYTES = 64 * 1024;

    private static final Linker LINKER = Linker.nativeLinker();
    private static final SymbolLookup KERNEL32 = SymbolLookup.libraryLookup("kernel32", Arena.global());
    private static final StructLayout CALL_STATE = Linker.Option.captureStateLayout();
    private static final VarHandle LAST_ERROR = CALL_STATE.varHandle(MemoryLayout.PathElement.groupElement("GetLastError"));
    private static final MethodHandle CREATE_FILE = downcall(
            "CreateFileW",
            FunctionDescriptor.of(ADDRESS, ADDRESS, JAVA_INT, JAVA_INT, ADDRESS, JAVA_INT, JAVA_INT, ADDRESS),
            Linker.Option.captureCallState("GetLastError"));
    private static final MethodHandle FILE_INFORMATION =
            downcall("GetFileInformationByHandle", FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS));
    private static final MethodHandle FILE_TYPE = downcall("GetFileType", FunctionDescriptor.of(JAVA_INT, ADDRESS));
    private static final MethodHandle READ_FILE = downcall(
            "ReadFile",
            FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS, JAVA_INT, ADDRESS, ADDRESS),
            Linker.Option.captureCallState("GetLastError"));
    private static final MethodHandle CLOSE_HANDLE = downcall("CloseHandle", FunctionDescriptor.of(JAVA_INT, ADDRESS));

    private WindowsReads() {}

    private static MethodHandle downcall(String name, FunctionDescriptor descriptor, Linker.Option... options) {
        return LINKER.downcallHandle(KERNEL32.find(name).orElseThrow(), descriptor, options);
    }

    /** The bytes of the regular file {@code segments} names under {@code root}, at most {@code maxBytes}. */
    static byte[] read(Path root, List<String> segments, Path shown, int maxBytes) throws IOException {
        List<MemorySegment> held = new ArrayList<>();
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment state = arena.allocate(CALL_STATE);
            MemorySegment information = arena.allocate(FILE_INFORMATION_BYTES);
            // The root itself may be a link, as the request gives it; nothing below it may be.
            String path = longPath(root.toAbsolutePath().normalize().toString());
            held.add(open(arena, state, path, FILE_READ_ATTRIBUTES, BACKUP_SEMANTICS, shown));
            for (String segment : segments.subList(0, segments.size() - 1)) {
                path = path + "\\" + segment;
                MemorySegment directory =
                        open(arena, state, path, FILE_READ_ATTRIBUTES, BACKUP_SEMANTICS | OPEN_REPARSE_POINT, shown);
                held.add(directory);
                int attributes = attributes(directory, information, shown);
                if ((attributes & ATTRIBUTE_REPARSE_POINT) != 0) {
                    throw new FileSystemException(shown.toString(), null, "a symlink or junction, which reads never follow");
                } else if ((attributes & ATTRIBUTE_DIRECTORY) == 0) {
                    // As the SecureDirectoryStream walk says of a FIFO or another file where a directory should be.
                    throw new IOException("Not a regular file or directory: " + shown + ": a parent isn't a directory");
                }
            }
            path = path + "\\" + segments.get(segments.size() - 1);
            MemorySegment file = open(arena, state, path, GENERIC_READ, OPEN_REPARSE_POINT, shown);
            held.add(file);
            int attributes = attributes(file, information, shown);
            if ((attributes & ATTRIBUTE_REPARSE_POINT) != 0) {
                throw new FileSystemException(shown.toString(), null, "a symlink or junction, which reads never follow");
            } else if ((attributes & ATTRIBUTE_DIRECTORY) != 0 || (int) call(FILE_TYPE, file) != FILE_TYPE_DISK) {
                throw new IOException("Not a regular file: " + shown);
            }
            return readAll(arena, state, file, shown, maxBytes);
        } finally {
            for (MemorySegment handle : held.reversed()) {
                call(CLOSE_HANDLE, handle);
            }
        }
    }

    /** {@code path} as Windows reads a path of any length: {@code \\?\C:\...}, or {@code \\?\UNC\server\...}. */
    static String longPath(String path) {
        if (path.startsWith("\\\\?\\")) {
            return path;
        } else if (path.startsWith("\\\\")) {
            return "\\\\?\\UNC\\" + path.substring(2);
        } else {
            return "\\\\?\\" + path;
        }
    }

    /** Opens {@code path}, sharing all but deletion, saying why it can't. */
    private static MemorySegment open(Arena arena, MemorySegment state, String path, int access, int flags, Path shown)
            throws IOException {
        MemorySegment handle;
        try {
            handle = (MemorySegment) CREATE_FILE.invokeExact(state, arena.allocateFrom(path, StandardCharsets.UTF_16LE),
                    access, SHARE_ALL_BUT_DELETE, MemorySegment.NULL, OPEN_EXISTING, flags, MemorySegment.NULL);
        } catch (Throwable unexpected) {
            throw new IOException("Cannot open " + shown, unexpected);
        }
        if (handle.address() != -1L) {
            return handle;
        }
        int error = (int) LAST_ERROR.get(state, 0L);
        if (NOT_FOUND.contains(error)) {
            throw new NoSuchFileException(shown.toString());
        }
        throw new IOException("Cannot open " + shown + " (Windows error " + error + ")");
    }

    /** The attributes of the file or directory {@code handle} has open. */
    private static int attributes(MemorySegment handle, MemorySegment information, Path shown) throws IOException {
        if ((int) call(FILE_INFORMATION, handle, information) == 0) {
            throw new IOException("Cannot read the attributes of " + shown);
        }
        return information.get(JAVA_INT, 0);
    }

    /** All of the file {@code handle}, failing past {@code maxBytes}: the file may grow while it is read. */
    private static byte[] readAll(Arena arena, MemorySegment state, MemorySegment handle, Path shown, int maxBytes)
            throws IOException {
        MemorySegment buffer = arena.allocate(READ_CHUNK_BYTES);
        MemorySegment count = arena.allocate(JAVA_INT);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        while (true) {
            int read;
            try {
                read = (int) READ_FILE.invokeExact(state, handle, buffer, READ_CHUNK_BYTES, count, MemorySegment.NULL);
            } catch (Throwable unexpected) {
                throw new IOException("Cannot read " + shown, unexpected);
            }
            if (read == 0) {
                throw new IOException("Cannot read " + shown + " (Windows error " + (int) LAST_ERROR.get(state, 0L) + ")");
            }
            int got = count.get(JAVA_INT, 0);
            if (got == 0) {
                return bytes.toByteArray();
            }
            bytes.write(buffer.asSlice(0, got).toArray(JAVA_BYTE));
            if (bytes.size() > maxBytes) {
                throw new IOException(shown + " exceeded " + maxBytes + " bytes while reading");
            }
        }
    }

    /** Calls a function that sets no error this reads, failing only on a bug. */
    private static Object call(MethodHandle function, Object... arguments) {
        try {
            return function.invokeWithArguments(arguments);
        } catch (Throwable unexpected) {
            throw new IllegalStateException(unexpected);
        }
    }
}
