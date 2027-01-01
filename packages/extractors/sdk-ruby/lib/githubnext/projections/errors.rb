# frozen_string_literal: true

module GitHubNext
  module Projections
    # What the SDK raises: every error of its own is one.
    class Error < StandardError; end

    # The extractor failed for a reason it says in its own words, which its failure report shares: its `summary`, and
    # the `first` error it found (a `Diagnostic`) when it has one. `Projections.fail` raises it.
    class ExtractorFailedError < Error
      # Why it failed, in the extractor's own words.
      attr_reader :summary
      # The first error it found, a `Diagnostic`, or nil.
      attr_reader :first

      # A failure for `summary`, a nonempty string in the extractor's own words, its first error `first` (a message, a
      # hash or a `Diagnostic`, as `Diagnostic.from` reads it).
      def initialize(summary, first = nil)
        unless summary.is_a?(String) && !summary.strip.empty?
          raise TypeError, Messages.say(:fail_needs_summary, function: "Projections.fail", summary: Messages.quoted(summary))
        end

        @summary = summary
        @first = first.nil? ? nil : Diagnostic.from(first, "The first error")
        super(first_said)
      end

      # Its failure as the report holds it: its summary, and its first error.
      def as_json
        {"summary" => summary, "first" => first&.as_json}.compact
      end

      private

      # The summary, then its first error, as stderr says them.
      def first_said
        return summary unless first

        stop = summary.end_with?(".", "!", "?", ":") ? "" : "."
        "#{summary}#{stop} First: #{first}"
      end
    end

    # Never raised, as every run is trusted. Deprecated, and removed in 0.19.0.
    #
    # @deprecated Never raised: every run is trusted, as Projections runs a repository's projections as a test runner
    #   runs its tests; removed in 0.19.0 (deprecations: ruby-sdk-trust)
    class TrustRequiredError < Error; end
  end
end
