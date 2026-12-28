# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Schema
        # Ruby literals as JSON values.
        module Values
          # The largest and smallest integers a JSON integer holds here, a 64-bit integer's.
          INTEGERS = (-(2**63)..((2**63) - 1))

          module_function

          # A number as written, as JSON: an integer, a finite float (not one written in hexadecimal, binary or octal),
          # or the text.
          def number(text)
            return text.to_i if integer?(text)

            float = Float(text, exception: false)
            return float if float&.finite? && !text.match?(/[xbo]/)

            text
          end

          # Whether `text` is a 64-bit integer, as written.
          def integer?(text)
            text.match?(/\A[+-]?\d+\z/) && INTEGERS.cover?(text.to_i)
          end

          # A literal expression as JSON: strings and symbols as strings, numbers, booleans, `nil`, arrays and hashes. A
          # lambda whose body is a string, such as a default's `-> { "now()" }`, is `{"sql" => "now()"}`. Anything else
          # is `{"ruby" => <source>}`, so its change is still seen.
          def json(expr)
            case expr.kind
            when :nil then nil
            when :bool then expr.value
            when :symbol then expr.value
            when :str then expr.interpolated ? {"ruby" => expr.text} : expr.value
            when :number then number(expr.value)
            when :array then expr.value.map { |item| json(item) }
            when :hash then expr.value.to_h { |key, value| [key.name || key.text, json(value)] }
            when :lambda then lambda_json(expr)
            else {"ruby" => expr.text}
            end
          end

          def lambda_json(expr)
            body = expr.value.body
            single = body.length == 1 && body.first.is_a?(Ruby::Expr) ? body.first.string : nil
            single ? {"sql" => single} : {"ruby" => expr.text}
          end
        end
      end
    end
  end
end
