package com.githubnext.projections.extractor;

import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonNumber;
import com.githubnext.projections.extractor.json.JsonObject;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;

/**
 * The Java SDK starts programs through one recorded place, so a run lists what that code started: this class. The tool
 * runner ({@link Request#run(ToolCommand)}, {@link ToolCommand#run()}) and the SDK's own Git start their programs
 * through {@link #start}, which records each ({@link #started()}). When the runner asks ({@link #REPORT_STARTED}) the
 * extractor reports the record beside its extraction or failure report as {@code started}
 * (docs/contracts/extractor-started.md), which the runner adds to its own. The record is an audit trail of that code,
 * not a guarantee: what those programs start, and what third-party libraries start internally, is invisible to it.
 *
 * <p>Run a tool with {@link Request#run(ToolCommand)}: it checks trust, gives the tool its environment and bounds its
 * output. Use {@link #start} itself only for what that can't run, such as a program the extractor speaks to while it
 * runs:
 *
 * <pre>{@code
 * Launch.Start server = Launch.start(new ProcessBuilder(program, "--stdio"), "Reading the schema from its server");
 * // ... speak to server.process() ...
 * server.exited(server.process().waitFor());
 * }</pre>
 */
public final class Launch {
    /**
     * The variable the runner sets, to {@code 1}, when it reads {@code started} beside the extraction or failure report:
     * without it, an extractor reports nothing, as a runner that doesn't read the name would reject it.
     */
    public static final String REPORT_STARTED = "PROJECTIONS_REPORT_STARTED";

    /** The most starts one extraction reports: the latest, as a run's log keeps the latest. */
    public static final int MAX_STARTED = 100;

    /** The most characters of a start's program, purpose, directory or reason reported, so a report stays small. */
    private static final int MAX_FIELD_CHARS = 512;

    /** The latest {@link #MAX_STARTED} starts, oldest first; guarded by itself. */
    private static final ArrayDeque<Kept> STARTS = new ArrayDeque<>();

    private Launch() {}

    /** How a start went, as far as the code that started it saw. */
    public enum Outcome {
        /** Started, and not seen to end. */
        RUNNING("running"),
        /**
         * Exited with its {@link Started#exitCode()}. The JDK reports a process a signal ended as having exited with 128
         * and the signal's number, so the Java SDK reports it so too, never as {@code ended}.
         */
        EXITED("exited"),
        /** Stopped by the code that started it (it wrote too much, or wasn't needed any more). */
        STOPPED("stopped"),
        /** Couldn't start, for its {@link Started#reason()}. */
        NOT_STARTED("not-started");

        private final String wire;

        Outcome(String wire) {
            this.wire = wire;
        }

        /**
         * The outcome as {@code started} writes it.
         *
         * @return {@code running}, {@code exited}, {@code stopped} or {@code not-started}
         */
        public String wire() {
            return wire;
        }
    }

    /**
     * One program started, as the protocol's {@code started} carries it.
     *
     * @param program the program as started: the file found for it, or the name as given when the system found it
     * @param purpose why it started, in the words of the code that started it; null for none
     * @param directory the absolute directory it ran in
     * @param outcome how it went
     * @param exitCode its exit code when it {@link Outcome#EXITED exited}; else null
     * @param reason why it {@link Outcome#NOT_STARTED didn't start}; else null
     */
    public record Started(
            String program, String purpose, String directory, Outcome outcome, Integer exitCode, String reason) {
        /**
         * Its JSON: {@code {"program", "purpose"?, "directory", "outcome", "exitCode"?, "reason"?}}.
         *
         * @return the object
         */
        public JsonObject toJson() {
            JsonObject json = new JsonObject().with("program", program);
            if (purpose != null) {
                json.with("purpose", purpose);
            }
            json.with("directory", directory).with("outcome", outcome.wire());
            if (exitCode != null) {
                json.put("exitCode", JsonNumber.of(exitCode));
            }
            if (reason != null) {
                json.with("reason", reason);
            }
            return json;
        }

        /** This start, gone as {@code ending} says. */
        private Started as(Outcome ending, Integer code, String why) {
            return new Started(program, purpose, directory, ending, code, why);
        }
    }

    /** A start in the record, whose outcome its {@link Start} may change; guarded by {@link #STARTS}. */
    private static final class Kept {
        private Started started;

        private Kept(Started started) {
            this.started = started;
        }
    }

    /** A program started through {@link #start}, whose end the code that started it says. */
    public static final class Start {
        private final Process process;
        private final Kept kept;

        private Start(Process process, Kept kept) {
            this.process = process;
            this.kept = kept;
        }

        /**
         * The running process.
         *
         * @return the process
         */
        public Process process() {
            return process;
        }

        /**
         * Records that it exited with {@code exitCode}, as {@link Process#waitFor()} answers it.
         *
         * @param exitCode its exit code
         */
        public void exited(int exitCode) {
            update(kept, Outcome.EXITED, exitCode, null);
        }

        /** Records that the code that started it stopped it (it wrote too much, or wasn't needed any more). */
        public void stopped() {
            update(kept, Outcome.STOPPED, null, null);
        }
    }

    /**
     * Starts {@code builder}'s command, as {@link ProcessBuilder#start()} does, for {@code purpose}, recorded as started:
     * its program as the command names it (find it first where it must be found some way of your own), and its
     * directory, this process's when the builder names none. A command that doesn't start is recorded with why, and
     * its error thrown.
     *
     * @param builder the command, configured
     * @param purpose why it starts, in a few words (as {@link ToolCommand#purpose(String)} takes them); null or blank
     *     for none
     * @return the start, to say how it ended
     * @throws IOException it didn't start
     */
    public static Start start(ProcessBuilder builder, String purpose) throws IOException {
        List<String> command = builder.command();
        String program = command.isEmpty() ? "" : command.get(0);
        Path directory = builder.directory() == null ? Path.of("") : builder.directory().toPath();
        Process process;
        try {
            process = builder.start();
        } catch (IOException | RuntimeException notStarted) {
            notStarted(program, purpose, directory, String.valueOf(notStarted.getMessage()));
            throw notStarted;
        }
        return new Start(process, keep(record(program, purpose, directory, Outcome.RUNNING, null)));
    }

    /**
     * Records that {@code program}, for {@code purpose} in {@code directory}, couldn't start, for {@code reason}: refused
     * by a lookup of the SDK's own before it reached {@link #start}.
     */
    static void notStarted(String program, String purpose, Path directory, String reason) {
        keep(record(program, purpose, directory, Outcome.NOT_STARTED, cut(reason)));
    }

    /**
     * The programs this process started, oldest first, as {@code started} carries them: at most {@link #MAX_STARTED},
     * the latest.
     *
     * @return the starts
     */
    public static List<Started> started() {
        synchronized (STARTS) {
            List<Started> starts = new ArrayList<>(STARTS.size());
            STARTS.forEach(kept -> starts.add(kept.started));
            return starts;
        }
    }

    /**
     * Whether the runner asked for {@code started}: {@link #REPORT_STARTED} is {@code 1}.
     *
     * @return whether it did
     */
    public static boolean reporting() {
        return "1".equals(System.getenv(REPORT_STARTED));
    }

    /**
     * Adds {@code started} to {@code document}, an extraction or a failure report, when the runner asks for it and there
     * is any; otherwise leaves it as it is, as a runner that doesn't ask would reject the name.
     */
    static void report(JsonObject document) {
        List<Started> starts = started();
        if (!reporting() || starts.isEmpty()) {
            return;
        }
        JsonArray reported = new JsonArray();
        starts.forEach(start -> reported.add(start.toJson()));
        document.put("started", Output.wellFormed(reported));
    }

    private static Started record(String program, String purpose, Path directory, Outcome outcome, String reason) {
        String spoken = purpose == null ? "" : purpose.strip();
        String absolute;
        try {
            absolute = directory.toAbsolutePath().toString();
        } catch (UncheckedIOException | SecurityException unknown) {
            absolute = directory.toString();
        }
        return new Started(cut(program), spoken.isEmpty() ? null : cut(spoken), cut(absolute), outcome, null, reason);
    }

    private static Kept keep(Started started) {
        Kept kept = new Kept(started);
        synchronized (STARTS) {
            STARTS.addLast(kept);
            while (STARTS.size() > MAX_STARTED) {
                STARTS.removeFirst();
            }
        }
        return kept;
    }

    private static void update(Kept kept, Outcome outcome, Integer exitCode, String reason) {
        synchronized (STARTS) {
            kept.started = kept.started.as(outcome, exitCode, reason);
        }
    }

    /** {@code text}, cut to {@link #MAX_FIELD_CHARS} characters (code points) with an ellipsis. */
    private static String cut(String text) {
        if (text.codePointCount(0, text.length()) <= MAX_FIELD_CHARS) {
            return text;
        }
        return text.substring(0, text.offsetByCodePoints(0, MAX_FIELD_CHARS)) + "\u2026";
    }
}
