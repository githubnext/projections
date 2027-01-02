# frozen_string_literal: true

module GitHubNext
  module Projections
    # A double's text an exact number held that no `Float` writes (`1e+400`, or more digits than a double has), as
    # `Projections.read_written` and a replayed generated value give it: `to_f` is the nearest `Float`, and the
    # extraction's writer writes its text back unchanged.
    class HeldNumber
      # A double's text as an exact number writes it, the only text a held number holds.
      TEXT = /\A-?[1-9](?:\.[0-9]*[1-9])?e[+-](?:0|[1-9][0-9]*)\z/
      private_constant :TEXT

      # The number's text, as the exact number held it.
      attr_reader :text

      # The number `text` holds, a double's text in exponent form as an exact number writes it (`1e+400`); any other
      # text raises an `ArgumentError`, since JSON writes it as it is.
      def initialize(text)
        unless text.is_a?(String) && text.match?(TEXT)
          raise ArgumentError, "A held number's text is a double's in exponent form (1e+400), not #{Messages.quoted(text)}"
        end

        @text = text.dup.freeze
        freeze
      end

      # The nearest `Float`, infinite past a double's range.
      def to_f
        Float(@text)
      end

      # The number's text.
      def to_s
        @text
      end

      # The number, as JSON writes it: its text.
      def to_json(*)
        @text
      end

      # Whether `other` is a held number with the same text.
      def ==(other)
        other.is_a?(HeldNumber) && other.text == @text
      end
      alias eql? ==

      # A hash of the number's text, so held numbers with the same text are one hash key.
      def hash
        [HeldNumber, @text].hash
      end
    end

    # The extraction's writer for numbers past JavaScript's safe-integer range and the objects that look like the form
    # it writes them in ("Exact numbers" and "Reserved forms" in the extractions contract), and the reader that reads
    # them back.
    module ExactNumbers
      # The largest integer JavaScript holds exactly, `Number.MAX_SAFE_INTEGER`, as the Engine checks numbers against it.
      SAFE_INTEGER = (2**53) - 1
      # The reserved name of an exact number.
      EXACT_NUMBER = "exactNumber"
      # An integer's text as an exact number writes it.
      INTEGER_TEXT = /\A-?(?:0|[1-9][0-9]*)\z/
      # A double's text as an exact number writes it.
      EXPONENT_TEXT = /\A-?[1-9](?:\.[0-9]*[1-9])?e[+-](?:0|[1-9][0-9]*)\z/
      private_constant :SAFE_INTEGER, :EXACT_NUMBER, :INTEGER_TEXT, :EXPONENT_TEXT

      module_function

      # `document`, a finished extraction as a hash, as the Engine holds it: in its items' `data` and its `metadata`,
      # each one-key object whose key is `exactNumber` after any `~` escaped with one more `~`, whatever its value, then
      # each number past JavaScript's safe-integer range (an `Integer`, an integer-valued `Float` or a `HeldNumber`) as
      # an exact number, `{"exactNumber": "<text>"}`. A new document: `document` is unchanged.
      def written(document)
        free_form(document) { |value| written_value(value) }
      end

      # `document`, an extraction as a hash, read back as its extractor held it: in its items' `data` and its
      # `metadata`, each value `decoded`. A new document: `document` is unchanged.
      def read(document)
        free_form(document) { |value| decoded(value) }
      end

      # `value` as an extractor holds it, read back from what a writer wrote (a generated value the generation store
      # replays): each exact number as the number it is, an integer an `Integer` and a double a `Float` (or a
      # `HeldNumber` when no `Float` writes its text), and each escaped key with one `~` less. An `exactNumber` object
      # whose text isn't canonical (`"n/a"`, `"007"`, `"1E+20"`) holds no number: it is an ordinary object.
      def decoded(value)
        case value
        when Array then value.map { |item| decoded(item) }
        when Hash
          if value.size == 1
            key, inner = value.first
            return Integer(inner, 10) if key == EXACT_NUMBER && inner.is_a?(String) && inner.match?(INTEGER_TEXT)
            return float_or_held(inner) if key == EXACT_NUMBER && inner.is_a?(String) && inner.match?(EXPONENT_TEXT)
            return {key[1..] => decoded(inner)} if key.is_a?(String) && key.start_with?("~") && collides?(key)
          end
          value.to_h { |key, item| [key, decoded(item)] }
        else value
        end
      end

      # `document` with the block done to each value of its items' `data` and its `metadata`, never to the data or the
      # metadata itself: they aren't forms.
      def free_form(document, &each)
        fields = ->(given) { given.is_a?(Hash) ? given.to_h { |key, value| [key, each.call(value)] } : given }
        items = lambda do |listed|
          next listed unless listed.is_a?(Array)

          listed.map { |item| item.is_a?(Hash) && item["data"].is_a?(Hash) ? item.merge("data" => fields.call(item["data"])) : item }
        end
        output = document.dup
        %w[entities relationships].each { |name| output[name] = items.call(document[name]) if document.key?(name) }
        output["metadata"] = fields.call(document["metadata"]) if document["metadata"].is_a?(Hash)
        output
      end

      def written_value(value)
        text = value.is_a?(HeldNumber) ? value.text : exact_text(value)
        return {EXACT_NUMBER => text} unless text.nil?

        case value
        when Array then value.map { |item| written_value(item) }
        when Hash
          if value.size == 1
            key, inner = value.first
            return {"~#{key}" => written_value(inner)} if key.is_a?(String) && collides?(key)
          end
          value.to_h { |key, item| [key, written_value(item)] }
        else value
        end
      end

      # Whether `key` is `exactNumber` after any `~`.
      def collides?(key)
        key.sub(/\A~*/, "") == EXACT_NUMBER
      end

      # The canonical text of a number the Engine can't hold, nil for one it can: an `Integer` outside ±(2^53 − 1) as
      # its digits, and an integer-valued `Float` of that magnitude in exponent form, so it never shares a text with an
      # integer.
      def exact_text(value)
        case value
        when Integer then value.abs > SAFE_INTEGER ? value.to_s : nil
        when Float then value.finite? && value == value.floor && value.abs > SAFE_INTEGER ? exponential(value) : nil
        end
      end

      # A `Float` as ECMAScript's `Number#toExponential()` writes it: its shortest round-trip digits (`Float#to_s`), one
      # before the point, and a signed exponent (`1e+308`, `9.223372036854776e+18`).
      def exponential(value)
        mantissa, exponent = value.abs.to_s.split("e")
        whole, fraction = mantissa.split(".")
        digits = "#{whole}#{fraction}"
        significant = digits.sub(/\A0+/, "")
        power = whole.length - 1 + exponent.to_i - (digits.length - significant.length)
        significant = significant.sub(/0+\z/, "")
        significant = "0" if significant.empty?
        places = significant.length > 1 ? "#{significant[0]}.#{significant[1..]}" : significant
        "#{'-' if value.negative?}#{places}e#{power.negative? ? '-' : '+'}#{power.abs}"
      end

      # The `Float` whose exponent form is `text`, or a `HeldNumber` of `text` when no `Float` writes it.
      def float_or_held(text)
        value = Float(text)
        value.finite? && exponential(value) == text ? value : HeldNumber.new(text)
      end
    end
    private_constant :ExactNumbers

    # The extraction `written` holds, which `Request#write` or another SDK's writer wrote, as its extractor held it: in
    # its items' `data` and its `metadata`, each exact number is the number it is (an integer an `Integer`, a double a
    # `Float`, or a `HeldNumber` when no `Float` writes its text), and each object escaped with `~` loses one. An
    # extractor that replays an extraction reads it with this, so that `Request#write` writes it again as it was. Pass
    # the extraction's JSON as `Json.parse` gives it: of a saved document, its `extraction`; of an extractor's output,
    # all but its `warnings`. Its `correspondence`, which the runner writes and extractors don't, is left out. A new
    # hash: `written` is unchanged.
    def self.read_written(written)
      raise TypeError, "A written extraction is a Hash, not #{Messages.described(written)}" unless written.is_a?(Hash)

      ExactNumbers.read(written.except("correspondence"))
    end
  end
end
