package com.githubnext.projections.extractor;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.Executor;

/**
 * Runs tools as children of the extractor process, without a shell. The runner supervises the extractor's whole process
 * tree and bounds it by the definition's {@code execution.timeoutMs}; a child stays in that tree, so the runner's
 * timeout and cancellation stop it with the extractor.
 */
final class ToolRunner {
    /** How much of a pipe one read takes. */
    private static final int CHUNK_BYTES = 8 * 1024;

    /** Each pipe's own thread: they block on reads and writes, which a shared pool's threads mustn't. */
    private static final Executor THREAD = task -> {
        Thread thread = new Thread(task, "projections-tool-pipe");
        thread.setDaemon(true);
        thread.start();
    };

    private ToolRunner() {}

    /** What {@code pipe} wrote: the bytes kept, and how many it wrote. */
    private record Written(byte[] bytes, long count) {}

    /**
     * Runs {@code tool} with {@code arguments} in {@code directory} with exactly {@code environment}, writing
     * {@code stdin} to it. Stdout is bounded to {@code limit} bytes (at most {@link Contract#MAX_STDOUT}): a tool that
     * writes more fails, saying how much it wrote, counted up to {@link Contract#MAX_STDOUT}, and that its command's own
     * limit was {@code limit} when {@code extractionLimit} is set. Only the last {@link Contract#MAX_STDERR} bytes of
     * stderr are kept.
     */
    static ToolOutput run(
            String tool,
            List<String> arguments,
            Path directory,
            byte[] stdin,
            Map<String, String> environment,
            int limit,
            Integer extractionLimit) {
        int bounded = Math.max(0, Math.min(limit, Contract.MAX_STDOUT));
        if (tool.isEmpty() || tool.indexOf('\0') >= 0 || arguments.stream().anyMatch(argument -> argument.indexOf('\0') >= 0)) {
            throw new IllegalArgumentException("Extractor command must be a nonempty argv without NULs");
        }
        // A name without a path is the tool's own PATH's to find, as every SDK finds it, never this process's.
        String program = ToolPath.resolved(tool, environment);
        if (program == null) {
            throw new ToolNotStartedException(tool, null);
        }
        List<String> command = new ArrayList<>();
        command.add(program);
        // Windows passes one command line, which the JDK writes without escaping a quote: each argument is escaped here.
        command.addAll(ToolPath.windows() ? WindowsArguments.escaped(program, arguments) : arguments);
        ProcessBuilder builder = new ProcessBuilder(command).directory(directory.toFile());
        builder.environment().clear();
        builder.environment().putAll(environment);
        Process process;
        try {
            process = builder.start();
        } catch (IOException | RuntimeException notStarted) {
            throw new ToolNotStartedException(tool, notStarted);
        }
        CompletableFuture<Void> writer = CompletableFuture.runAsync(() -> write(process.getOutputStream(), stdin), THREAD);
        CompletableFuture<Written> stdout =
                CompletableFuture.supplyAsync(() -> bounded(process.getInputStream(), bounded), THREAD);
        CompletableFuture<byte[]> stderr =
                CompletableFuture.supplyAsync(() -> tail(process.getErrorStream(), Contract.MAX_STDERR), THREAD);
        Written output = stdout.join();
        if (output.count() > Contract.MAX_STDOUT) {
            // The reader stopped early; stop the tool rather than wait on a full pipe.
            process.descendants().forEach(ProcessHandle::destroyForcibly);
            process.destroyForcibly();
        }
        byte[] diagnostic = stderr.join();
        int exit = exitOf(process);
        try {
            writer.join();
        } catch (CompletionException ignored) {
            // The tool stopped reading its stdin, which it needs no more of.
        }
        if (output.count() > bounded) {
            Long written = output.count() <= Contract.MAX_STDOUT ? output.count() : null;
            throw new ToolOutputTooLargeException(tool, bounded, written, extractionLimit);
        }
        if (exit != 0) {
            throw new ToolFailedException(tool, exit, output.bytes(), diagnostic);
        }
        String text;
        try {
            text = StandardCharsets.UTF_8
                    .newDecoder()
                    .onMalformedInput(CodingErrorAction.REPORT)
                    .onUnmappableCharacter(CodingErrorAction.REPORT)
                    .decode(ByteBuffer.wrap(output.bytes()))
                    .toString();
        } catch (CharacterCodingException notUtf8) {
            throw new ToolException("Extractor tool stdout is not UTF-8", tool, notUtf8);
        }
        return new ToolOutput(text, new String(diagnostic, StandardCharsets.UTF_8));
    }

    /** The process's exit code, once it has exited. */
    private static int exitOf(Process process) {
        while (true) {
            try {
                return process.waitFor();
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
                process.destroyForcibly();
            }
        }
    }

    /**
     * The last {@code maximum} UTF-8 bytes of {@code text}, from the start of a line, after {@link Limits#OMITTED} when
     * anything was left out: a line the cut falls inside is left out whole, since its end alone can hold what its start
     * would have marked, such as a URL's password without its {@code ://}. A character is never cut.
     */
    static String end(String text, int maximum) {
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        if (bytes.length <= maximum) {
            return text;
        }
        int start = bytes.length - maximum;
        while (start < bytes.length && continuation(bytes[start])) {
            start++;
        }
        int from = start;
        if (bytes[start - 1] != '\n') {
            from = bytes.length;
            for (int at = start; at < bytes.length; at++) {
                if (bytes[at] == '\n') {
                    from = at + 1;
                    break;
                }
            }
        }
        return Limits.OMITTED + new String(bytes, from, bytes.length - from, StandardCharsets.UTF_8);
    }

    /** {@code bytes} for people: {@code 64 MiB}, {@code 1.5 MiB}, {@code 812 KiB}, {@code 96 bytes}. */
    static String size(long bytes) {
        if (bytes >= Limits.MEBIBYTE && bytes % Limits.MEBIBYTE == 0) {
            return bytes / Limits.MEBIBYTE + " MiB";
        } else if (bytes >= Limits.MEBIBYTE) {
            return String.format(Locale.ROOT, "%.1f MiB", bytes / (double) Limits.MEBIBYTE);
        } else if (bytes >= Limits.KIBIBYTE) {
            return bytes / Limits.KIBIBYTE + " KiB";
        } else {
            return bytes + " bytes";
        }
    }

    private static boolean continuation(byte value) {
        return (value & 0b1100_0000) == 0b1000_0000;
    }

    /** Writes {@code input} to the tool and closes its stdin; a tool that stopped reading is fine. */
    private static void write(OutputStream pipe, byte[] input) {
        try (pipe) {
            pipe.write(input);
        } catch (IOException ignored) {
            // The tool closed its stdin (a broken pipe): it needs no more of it.
        }
    }

    /**
     * What {@code pipe} writes, kept up to {@code limit} bytes, and how much it wrote: counted past the limit, until it
     * closes or passes {@link Contract#MAX_STDOUT}.
     */
    private static Written bounded(InputStream pipe, int limit) {
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        byte[] buffer = new byte[CHUNK_BYTES];
        long written = 0;
        while (true) {
            int count = read(pipe, buffer);
            if (count <= 0) {
                return new Written(output.toByteArray(), written);
            }
            written += count;
            if (written > Contract.MAX_STDOUT) {
                return new Written(output.toByteArray(), written);
            }
            if (written <= limit) {
                output.write(buffer, 0, count);
            }
        }
    }

    /**
     * Everything {@code pipe} writes until it closes, keeping only its last {@code maximum} bytes, after
     * {@link Limits#OMITTED} when it wrote more, from the start of a line: a line the cut falls inside is left out
     * whole. A line that starts right at the cut is kept.
     */
    static byte[] tail(InputStream pipe, int maximum) {
        // One byte more than it keeps, to tell whether the cut falls between lines.
        byte[] kept = new byte[maximum + 1 + CHUNK_BYTES];
        int length = 0;
        byte[] buffer = new byte[CHUNK_BYTES];
        while (true) {
            int count = read(pipe, buffer);
            if (count <= 0) {
                break;
            }
            if (length + count > kept.length) {
                int keep = Math.min(length, maximum + 1);
                System.arraycopy(kept, length - keep, kept, 0, keep);
                length = keep;
            }
            System.arraycopy(buffer, 0, kept, length, count);
            length += count;
        }
        if (length <= maximum) {
            return Arrays.copyOf(kept, length);
        }
        int from = length - maximum;
        if (kept[from - 1] != '\n') {
            int newline = -1;
            for (int at = from; at < length; at++) {
                if (kept[at] == '\n') {
                    newline = at;
                    break;
                }
            }
            from = newline < 0 ? length : newline + 1;
        }
        byte[] omitted = Limits.OMITTED.getBytes(StandardCharsets.UTF_8);
        byte[] end = new byte[omitted.length + length - from];
        System.arraycopy(omitted, 0, end, 0, omitted.length);
        System.arraycopy(kept, from, end, omitted.length, length - from);
        return end;
    }

    /** One read of {@code pipe}; 0 when it closed or broke. */
    private static int read(InputStream pipe, byte[] buffer) {
        try {
            return pipe.read(buffer);
        } catch (IOException closed) {
            return 0;
        }
    }
}
