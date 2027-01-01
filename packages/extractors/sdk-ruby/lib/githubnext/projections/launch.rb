# frozen_string_literal: true

require "open3"

module GitHubNext
  module Projections
    # The Ruby SDK starts programs through one recorded place, so a run lists what that code started: this module. The
    # tool runner (`Request#run`) and the SDK's own Git start theirs through `Launch.spawn`, `Launch.capture3` and
    # `Launch.popen2`, which record each (`Projections.started`). When the runner asks (`REPORT_STARTED`) the extractor
    # reports the record beside its extraction or failure report as `started` (docs/contracts/extractor-started.md),
    # which the runner adds to its own. The record is an audit trail of that code, not a guarantee: what those programs
    # start, and what third-party libraries start internally, is invisible to it. Run a tool with `Request#run`; use
    # `Launch` only for what that can't run, such as a program the extractor speaks to while it runs.
    module Launch
      # The variable the runner sets, to `1`, when it reads `started` beside the extraction or failure report: without
      # it, an extractor reports nothing, as a runner that doesn't read the name would reject it.
      REPORT_STARTED = "PROJECTIONS_REPORT_STARTED"
      # The most programs one extraction reports it started (`Projections.started`): the latest, as a run's log keeps
      # the latest.
      MAX_STARTED = 100
      # The most characters of a start's program, purpose, directory or reason reported, so a report stays small.
      MAX_FIELD_CHARS = 512

      # A program `Launch` started, as the record holds it, for the code that started it to say how it ended: `running`
      # until then. `pid` is its process ID, when `Launch.spawn` started it.
      class Start
        # Its process ID, when `Launch.spawn` started it; else nil.
        attr_reader :pid

        # The start the record's `entry` holds, of the process `pid`; `Launch` makes each.
        def initialize(entry, pid = nil)
          @entry = entry
          @pid = pid
        end

        # Whether nothing has said how it ended yet.
        def running?
          Starts.synchronize { @entry["outcome"] == "running" }
        end

        # Waits for the program `Launch.spawn` started to end, as `Process.wait2` does, and answers its
        # `Process::Status`, which the record says unless the code that started it stopped it.
        def wait
          _, status = Process.wait2(@pid)
          ended(status)
          status
        end

        # Stops the program `Launch.spawn` started with `signal`, as `Process.kill` does: the code that started it
        # stopped it (it wrote too much, or wasn't needed any more). Wait for it still.
        def stop(signal = :KILL)
          Process.kill(signal, @pid)
          stopped
        end

        # It ended as `status`, a `Process::Status`, says: exited with its exit code, or ended by a signal. A start its
        # code stopped stays stopped.
        def ended(status)
          if status.exitstatus
            set("exited", {"exitCode" => status.exitstatus}, only_running: true)
          elsif status.termsig
            set("ended", {"reason" => "ended by signal #{status.termsig}"}, only_running: true)
          else
            set("ended", {"reason" => status.inspect}, only_running: true)
          end
        end

        # The code that started it stopped it.
        def stopped
          set("stopped")
        end

        # It couldn't start, for `reason`: the error's message.
        def not_started(reason)
          set("not-started", {"reason" => reason})
        end

        private

        def set(outcome, fields = {}, only_running: false)
          Starts.synchronize do
            next if only_running && @entry["outcome"] != "running"

            @entry.delete("exitCode")
            @entry.delete("reason")
            @entry["outcome"] = outcome
            fields.each { |name, value| @entry[name] = value.is_a?(String) ? Starts.cut(value) : value }
          end
          self
        end
      end

      module_function

      # Starts `command` as `Process.spawn` does (an environment first, when given, then the program and its
      # arguments, with `options`), for `purpose` (said in the record; nil or blank for none): answers its `Start`,
      # whose `wait` and `stop` the record says. A program that can't start is recorded as not started, with why, and
      # raises as `Process.spawn` raises.
      def spawn(*command, purpose: nil, **options)
        entry = Starts.record(Starts.program(command), purpose, options[:chdir])
        begin
          pid = Process.spawn(*command, **options)
        rescue SystemCallError, ArgumentError => error
          Start.new(entry).not_started(error.message)
          raise
        end
        Start.new(entry, pid)
      end

      # Runs `command` to its end as `Open3.capture3` does, with `options`, for `purpose`: its stdout, its stderr and
      # its `Process::Status`, recorded with how it ended.
      def capture3(*command, purpose: nil, **options)
        start = Start.new(Starts.record(Starts.program(command), purpose, options[:chdir]))
        begin
          stdout, stderr, status = Open3.capture3(*command, **options)
        rescue SystemCallError, ArgumentError => error
          start.not_started(error.message)
          raise
        end
        start.ended(status)
        [stdout, stderr, status]
      end

      # Starts `command` as `Open3.popen2` does, without a block, with `options`, for `purpose`: its stdin, its stdout,
      # the thread that waits for it and its `Start`, for the code to say how it ended (`ended` with the thread's
      # value, or `stopped`).
      def popen2(*command, purpose: nil, **options)
        start = Start.new(Starts.record(Starts.program(command), purpose, options[:chdir]))
        begin
          input, output, thread = Open3.popen2(*command, **options)
        rescue SystemCallError, ArgumentError => error
          start.not_started(error.message)
          raise
        end
        [input, output, thread, start]
      end
    end

    # The record of the programs `Launch` started, the latest `Launch::MAX_STARTED`, oldest first, each as `started`
    # carries it.
    module Starts
      # Held while the record is read or changed, from any thread.
      LOCK = Mutex.new
      # The starts, oldest first.
      ENTRIES = []

      module_function

      def synchronize(&)
        LOCK.synchronize(&)
      end

      # The program `command` (as `Process.spawn` takes it) starts: its first word, after an environment.
      def program(command)
        first = command.first.is_a?(Hash) ? command[1] : command.first
        first.is_a?(Array) ? first.first : first
      end

      # Records a start of `program` for `purpose` in `directory` (this process's when nil, and relative to it when
      # relative), running until a `Launch::Start` says otherwise: its entry.
      def record(program, purpose, directory)
        entry = {"program" => cut(program)}
        spoken = purpose.to_s.strip
        entry["purpose"] = cut(spoken) unless spoken.empty?
        entry["directory"] = cut(File.expand_path(directory.nil? ? Dir.pwd : directory.to_s))
        entry["outcome"] = "running"
        synchronize do
          ENTRIES << entry
          ENTRIES.shift(ENTRIES.length - Launch::MAX_STARTED) if ENTRIES.length > Launch::MAX_STARTED
        end
        entry
      end

      # Records that `program` couldn't start for `purpose` in `directory`, for `reason`: one the SDK found no program
      # for.
      def not_started(program, purpose, directory, reason)
        Launch::Start.new(record(program, purpose, directory)).not_started(reason)
      end

      # `text` as well formed UTF-8, cut to `Launch::MAX_FIELD_CHARS` characters with an ellipsis.
      def cut(text)
        text = text.to_s
        text = if text.encoding == Encoding::UTF_8 || text.encoding == Encoding::BINARY
                 text.dup.force_encoding(Encoding::UTF_8).scrub
               else
                 text.encode(Encoding::UTF_8, invalid: :replace, undef: :replace)
               end
        text.length <= Launch::MAX_FIELD_CHARS ? text : "#{text[0, Launch::MAX_FIELD_CHARS]}\u2026"
      end

      # The programs started, oldest first, as `started` carries them.
      def all
        synchronize { ENTRIES.map(&:dup) }
      end

      # `document` (an extraction or a failure report, a hash) with `started` when the runner asks for it
      # (`Launch::REPORT_STARTED`) and there is any; otherwise as it is, as a runner that doesn't ask would reject the
      # name.
      def reported(document)
        started = all
        return document unless ENV.fetch(Launch::REPORT_STARTED, nil) == "1" && !started.empty?

        document.merge("started" => started)
      end
    end

    # The programs this process started through `Launch` (the tool runner's tools and the SDK's own Git among them),
    # oldest first, as `started` carries them: at most `Launch::MAX_STARTED`, the latest. Each is a hash: the
    # `program` as started, the `purpose` its code gave (absent when it gave none), the `directory` it ran in and its
    # `outcome`: `running` (not seen to end), `exited` with its `exitCode`, `ended` without one (a signal) or
    # `not-started`, each with a `reason`, or `stopped` by the code that started it.
    def self.started
      Starts.all
    end
  end
end
