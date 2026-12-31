# frozen_string_literal: true

module GitHubNext
  module Projections
    # A failure's summary as messages of the extractor SDKs' English catalog
    # (.decisions/0119-producer-words-are-a-catalog-beside-it.md): each an ID of packages/extractors/sdk/messages/en.json
    # and its arguments, which every SDK emits alike for the same failure, beside the summary's English, which this SDK
    # writes as it always has: it formats no catalog (.decisions/0111-extractor-sdks-language-alone-and-idiomatic.md).
    module Words
      # An extractor that ended with an error the SDK has no other words for, and with the error's class (`type`).
      EXTRACTOR_FAILED = "sdk.extractor-failed"
      EXTRACTOR_FAILED_WITH_TYPE = "sdk.extractor-failed-with-type"
      # What the extractor was doing when a tool `Request#run` ran failed, in its author's words (`purpose`).
      PURPOSE_FAILED = "sdk.purpose-failed"
      # A stage of a pipeline that failed (`stage`, its name quoted as the summary quotes it), and with the error's class.
      STAGE_FAILED = "sdk.stage-failed"
      STAGE_FAILED_WITH_TYPE = "sdk.stage-failed-with-type"
      # A tool `Request#run` ran that didn't start, exited with an exit code other than 0, or that a signal stopped (`by`
      # says whether by its name or its number).
      TOOL_NOT_STARTED = "sdk.tool-not-started"
      TOOL_EXITED = "sdk.tool-exited"
      TOOL_STOPPED = "sdk.tool-stopped"
      # A tool whose stdout isn't UTF-8.
      TOOL_STDOUT_NOT_UTF8 = "sdk.tool-stdout-not-utf8"
      # A tool that wrote more to stdout than it was allowed: `over` says which limit, and `setting` which setting raises
      # it.
      TOOL_OUTPUT_TOO_LARGE = "sdk.tool-output-too-large"
      # A command `Kernel#system` ran that exited with an exit code other than 0, or that a signal stopped; and a failed
      # tool whose words can't be had.
      COMMAND_EXITED = "sdk.command-exited"
      COMMAND_STOPPED = "sdk.command-stopped"
      COMMAND_FAILED = "sdk.command-failed"

      # The most messages a failure's words have, as the schemas allow one `words` list (`maxWordsMessages`).
      MAX_WORDS = 4
      # The setting of a run that bounds its stdout below the extraction's limit, as this SDK names it (`Request#run`'s
      # `max_stdout:`).
      OUTPUT_SETTING = "max_stdout"

      # Each message whose summary also says the error's class, by the message without it.
      WITH_TYPE = {EXTRACTOR_FAILED => EXTRACTOR_FAILED_WITH_TYPE, STAGE_FAILED => STAGE_FAILED_WITH_TYPE}.freeze
      # What a value is, read through its own class, never a method its class or singleton redefines.
      CLASS = Kernel.instance_method(:class)
      private_constant :WITH_TYPE, :CLASS

      module_function

      # The message `id` with `args`, each text (a `String`, a frozen copy) or a whole number (an `Integer`, such as an
      # exit code or a byte count), never text a number is written in.
      def message(id, **args)
        held = args.to_h { |name, arg| [name.to_s, String === arg ? arg.dup.freeze : arg] }
        {"id" => id, "args" => held.freeze}.freeze
      end

      # Whether `value` is a message as `message` makes one: an `id` and arguments of text or whole numbers.
      def message?(value)
        return false unless CLASS.bind_call(value) == Hash

        args = value["args"]
        return false unless CLASS.bind_call(value["id"]) == String && CLASS.bind_call(args) == Hash

        args.all? { |name, arg| CLASS.bind_call(name) == String && [String, Integer].include?(CLASS.bind_call(arg)) }
      end

      # `parts` as a failure's words, each text argument bounded as a summary is (`FailureSummary.bounded`): nil for no
      # parts, more than `MAX_WORDS`, or a part that isn't a message, as a summary partly in other words has none.
      def of(parts)
        return nil if parts.empty? || parts.length > MAX_WORDS || !parts.all? { |part| message?(part) }

        parts.map do |part|
          args = part["args"].transform_values { |arg| String === arg ? FailureSummary.bounded(arg) : arg }
          {"id" => part["id"], "args" => args}
        end
      end

      # `words`, of a summary whose whole text is `text`: nil when `FailureSummary.bounded` cuts it, as they'd no longer
      # say it.
      def fitting(text, words)
        text.length > FailureSummary::MAX_SUMMARY_CHARS ? nil : words
      end

      # `said`, which ends a summary, also saying the error's class `kind` when there is one; nil when it can't.
      def with_type(said, kind)
        return said if kind.nil?

        typed = WITH_TYPE[said["id"]]
        typed && message(typed, **said["args"].transform_keys(&:to_sym), type: kind)
      end

      # How the signal `number` stopped a process, as `sdk.tool-stopped` and `sdk.command-stopped` take it, as
      # `Tools.stopped_by` says it: by its name when there is one, else by its number.
      def stopped(number)
        name = Tools.signal_name(number)
        name ? {by: "name", signal: name} : {by: "number", signal: number}
      end

      # What `Tools.over_words` says, as the SDKs' message: which limit `tool` wrote past (`over`), and which setting
      # raises it.
      def too_large(tool, limit, written, extraction_limit)
        args = {tool:, setting: OUTPUT_SETTING, most: MAX_STDOUT}
        return message(TOOL_OUTPUT_TOO_LARGE, **args, over: "most") if written.nil?
        return message(TOOL_OUTPUT_TOO_LARGE, **args, over: "extraction", written:, limit:) if extraction_limit.nil?

        over = written <= extraction_limit ? "command" : "command-and-extraction"
        message(TOOL_OUTPUT_TOO_LARGE, **args, over:, written:, limit:, extraction: extraction_limit)
      end
    end
  end
end
