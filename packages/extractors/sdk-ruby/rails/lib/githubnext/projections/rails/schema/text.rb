# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # JSON as the extraction's IDs and keys write it, the same in every SDK: strings escaped as a JSON writer
        # escapes them, objects with their keys in UTF-16 code unit order, and parts of IDs percent-encoded.
        module Text
          # The bytes an ID's part keeps as they are; any other is percent-encoded.
          UNRESERVED = /[A-Za-z0-9\-_.!~*'()]/n

          # How JSON writes the control characters it names.
          CONTROLS = {"\b" => '\b', "\f" => '\f', "\n" => '\n', "\r" => '\r', "\t" => '\t', '"' => '\"',
                      "\\" => "\\\\"}.freeze

          module_function

          # `value` percent-encoded byte by byte, but for letters, digits and `-_.!~*'()`.
          def percent(value)
            value.b.gsub(/[^A-Za-z0-9\-_.!~*'()]/n) { |byte| format("%%%02X", byte.ord) }.force_encoding(Encoding::UTF_8)
          end

          # The ID `<kind>:<parts>`, each part percent-encoded and joined by `/`.
          def id(kind, parts)
            "#{kind}:#{parts.map { |part| percent(part) }.join('/')}"
          end

          # A string as JSON writes it.
          def string(value)
            escaped = value.gsub(/["\\\u0000-\u001f]/) do |character|
              CONTROLS[character] || format("\\u%04x", character.ord)
            end
            "\"#{escaped}\""
          end

          # `value` as compact JSON, its objects' keys in UTF-16 code unit order: the stable text an ID holds.
          def stable(value)
            case value
            when Hash
              keys = value.keys.sort_by { |key| key.encode(Encoding::UTF_16BE).b }
              "{#{keys.map { |key| "#{string(key)}:#{stable(value[key])}" }.join(',')}}"
            when Array then "[#{value.map { |item| stable(item) }.join(',')}]"
            else scalar(value)
            end
          end

          # A string, number, boolean or nil as JSON writes it; a float as its shortest decimal that reads back, as
          # Rust's writer writes one (`1500.0`, `1e20`, `1.5e-7`).
          def scalar(value)
            case value
            when String then string(value)
            when Integer then value.to_s
            when Float then float(value)
            when true, false then value.to_s
            when nil then "null"
            else raise TypeError, "Not a JSON value: #{value.class}"
            end
          end

          def float(value)
            raise ArgumentError, "A JSON number is finite" unless value.finite?
            return value.negative? || (1.0 / value).negative? ? "-0.0" : "0.0" if value.zero?

            sign = value.negative? ? "-" : ""
            digits, exponent = shortest(value.abs)
            point = digits.length + exponent
            body = if exponent >= 0 && point <= 16 then "#{digits}#{'0' * exponent}.0"
                   elsif point.positive? && point <= 16 then "#{digits[0...point]}.#{digits[point..]}"
                   elsif point > -5 && point <= 0 then "0.#{'0' * -point}#{digits}"
                   else scientific(digits, point - 1)
                   end
            "#{sign}#{body}"
          end

          # The shortest digits that read back as `value`, and the power of ten they are scaled by.
          def shortest(value)
            mantissa, exponent = value.to_s.split("e")
            whole, fraction = mantissa.split(".")
            fraction = "" if fraction == "0"
            digits = "#{whole}#{fraction}".sub(/\A0+/, "")
            exponent = exponent.to_i - fraction.length
            stripped = digits.sub(/0+\z/, "")
            [stripped, exponent + (digits.length - stripped.length)]
          end

          def scientific(digits, exponent)
            mantissa = digits.length == 1 ? digits : "#{digits[0]}.#{digits[1..]}"
            "#{mantissa}e#{exponent}"
          end
        end
      end
    end
  end
end
