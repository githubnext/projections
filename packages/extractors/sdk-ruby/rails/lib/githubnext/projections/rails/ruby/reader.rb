# frozen_string_literal: true

require "prism"

module GitHubNext
  module Projections
    module Rails
      module Ruby
        # An expression the reader doesn't model as one, which makes the statement holding it an `Other`.
        class Unmodeled < StandardError; end
        private_constant :Unmodeled

        # Reads source into `Expr`, `Conditional` and `Other` statements from the tree Prism parses, never running it.
        # Each expression's text is its source as written; strings, symbols and numbers keep their values as the
        # reader has always read them (`#{...}` kept as text, `_` separators dropped).
        class Reader
          # Keywords that open a block, whose statements are kept as text.
          OPENERS = [
            Prism::DefNode, Prism::ClassNode, Prism::ModuleNode, Prism::SingletonClassNode, Prism::BeginNode,
            Prism::CaseNode, Prism::ForNode, Prism::WhileNode, Prism::UntilNode
          ].freeze

          # The statements kept as text: those opening a block, a modifier `rescue` and a multiple assignment.
          STATEMENTS = [*OPENERS, Prism::RescueModifierNode, Prism::MultiWriteNode].freeze

          # The calls that are operators, written without a receiver's dot: an expression of its own (`:other`).
          OPERATORS = %w[
            + - * / % ** == != < > <= >= <=> === =~ !~ << >> & | ^ ! ~ -@ +@ [] []=
          ].freeze

          # Names of calls that take a block as a lambda's body: `lambda { ... }`, `proc { ... }`.
          LAMBDAS = %w[lambda proc].freeze

          # The escapes a double-quoted string decodes; any other escaped character is itself.
          ESCAPES = {"n" => "\n", "t" => "\t", "s" => " ", "r" => "\r", "0" => "\0", "e" => "\e"}.freeze

          # The delimiters that close each opening one of a `%` literal.
          CLOSING = {"(" => ")", "[" => "]", "{" => "}", "<" => ">"}.freeze

          def initialize(source)
            @source = source
          end

          # The statements of a program node.
          def program(node)
            statements(node.statements)
          end

          private

          # The statements of a `StatementsNode`, or none.
          def statements(node)
            return [] if node.nil?
            raise Unmodeled unless node.is_a?(Prism::StatementsNode)

            node.body.map { |statement| statement(statement) }
          end

          # One statement: a conditional, an expression, or text it doesn't model.
          def statement(node)
            return conditional(node) if keyword_conditional?(node)
            return other(node) if STATEMENTS.any? { |kind| node.is_a?(kind) }

            expression(node)
          rescue Unmodeled
            other(node)
          end

          def other(node)
            Other.new(line: node.location.start_line, text: node.location.slice)
          end

          # Whether `node` is `if`/`unless` with its keyword, not a ternary.
          def keyword_conditional?(node)
            (node.is_a?(Prism::IfNode) && node.if_keyword_loc) || node.is_a?(Prism::UnlessNode)
          end

          def conditional(node)
            keyword = node.is_a?(Prism::IfNode) ? node.if_keyword_loc : node.keyword_loc
            Conditional.new(
              condition: condition(node.predicate.location.slice), negated: node.is_a?(Prism::UnlessNode),
              line: keyword.start_line, then_body: statements(node.statements), else_body: otherwise(node)
            )
          end

          # The statements of a conditional's `else`, or its `elsif` as a conditional of its own.
          def otherwise(node)
            branch = %i[subsequent consequent else_clause].filter_map do |name|
              node.public_send(name) if node.respond_to?(name)
            end.first
            case branch
            when nil then []
            when Prism::ElseNode then statements(branch.statements)
            else [conditional(branch)]
            end
          end

          # A condition's text as written on its line: to the end of the line, but for what brackets hold and a line a
          # backslash continues (`a &&\` then `b` on the next), whose break and indentation stay in the text, as the
          # Rust reader kept them.
          def condition(text)
            depth = 0
            text.each_char.with_index do |character, index|
              case character
              when "(", "[", "{" then depth += 1
              when ")", "]", "}" then depth -= 1 if depth.positive?
              when "\n" then return text[...index].rstrip if depth.zero? && text[index - 1] != "\\"
              end
            end
            text
          end

          def expr(kind, node, value: nil, interpolated: false, text: node.location.slice)
            Expr.new(kind:, value:, line: node.location.start_line, text:, interpolated:)
          end

          # An expression, by its node.
          def expression(node)
            case node
            when Prism::NilNode then expr(:nil, node)
            when Prism::TrueNode then expr(:bool, node, value: true)
            when Prism::FalseNode then expr(:bool, node, value: false)
            when Prism::StringNode, Prism::XStringNode then string(node)
            when Prism::InterpolatedStringNode, Prism::InterpolatedXStringNode then interpolated(node)
            when Prism::SymbolNode, Prism::InterpolatedSymbolNode then symbol(node)
            when Prism::IntegerNode, Prism::FloatNode, Prism::RationalNode, Prism::ImaginaryNode then number(node)
            when Prism::RegularExpressionNode, Prism::InterpolatedRegularExpressionNode then regex(node)
            when Prism::ArrayNode then array(node)
            when Prism::HashNode then hash(node)
            when Prism::LambdaNode then expr(:lambda, node, value: Block.new(params: [], body: body(node.body)))
            when Prism::CallNode then call(node)
            when Prism::ConstantReadNode then expr(:const, node, value: node.location.slice)
            when Prism::ConstantPathNode then constant_path(node)
            when Prism::ParenthesesNode then parenthesized(node)
            when Prism::LocalVariableReadNode, Prism::SelfNode then variable(node, node.location.slice)
            when Prism::InstanceVariableReadNode, Prism::GlobalVariableReadNode then variable(node, node.location.slice[1..])
            when Prism::IfNode, Prism::UnlessNode then keyword_conditional?(node) ? raise(Unmodeled) : expr(:other, node)
            else expr(:other, node)
            end
          end

          # A regular expression: its source between its delimiters.
          def regex(node)
            source = @source.byteslice(node.opening_loc.end_offset...node.closing_loc.start_offset)
            expr(:regex, node, value: source)
          end

          # A name read as the call it is to the reader: `t`, `self`, `@name`.
          def variable(node, name)
            expr(:call, node, value: Call.new(receiver: nil, name:, args: [], block: nil))
          end

          def body(node)
            raise Unmodeled if node.is_a?(Prism::BeginNode)

            statements(node)
          end

          def parenthesized(node)
            inner = node.body
            raise Unmodeled unless inner.is_a?(Prism::StatementsNode) && inner.body.length == 1

            expression(inner.body.first).with(text: node.location.slice)
          end

          def constant_path(node)
            text = node.location.slice
            parent = node.parent
            raise Unmodeled unless parent.nil? || parent.is_a?(Prism::ConstantReadNode) || parent.is_a?(Prism::ConstantPathNode)

            value = text.delete_prefix("::").gsub(/\s+/, "")
            expr(:const, node, value:, text: parent.nil? ? value : text)
          end

          # A number as written, without `_`; one the reader reads as an operator on numbers is `:other`.
          def number(node)
            text = node.location.slice
            raise Unmodeled if text.start_with?("+")

            digits = text.delete_prefix("-")
            mantissa = digits[/\A[0-9][0-9A-Za-z_]*/].to_s
            return expr(:other, node) if node.is_a?(Prism::FloatNode) && mantissa.match?(/[eE]\z/) && digits[mantissa.length]&.match?(/[+-]/)

            expr(:number, node, value: text.delete("_"))
          end

          def string(node)
            opening = node.opening_loc&.slice.to_s
            raise Unmodeled if opening == "?"
            return heredoc(node, opening, node.content_loc.start_offset) if opening.start_with?("<<")

            content = node.content_loc.slice
            if opening.start_with?("%")
              open = opening[-1]
              raw = opening.start_with?("%q")
              return expr(:str, node, value: unescape(content, raw:, close: CLOSING.fetch(open, open), open:))
            end
            quote = opening.empty? ? '"' : opening
            expr(:str, node, value: unescape(content, raw: quote == "'", close: quote, open: quote))
          end

          def interpolated(node)
            opening = node.opening_loc&.slice
            # Literals written side by side (`'a' 'b'`), which Ruby joins.
            raise Unmodeled if opening.nil?
            if opening.start_with?("<<")
              start = node.parts.empty? ? node.closing_loc.start_offset : node.parts.first.location.start_offset
              return heredoc(node, opening, start)
            end

            content = @source.byteslice(node.opening_loc.end_offset...node.closing_loc.start_offset)
            open = opening[-1]
            raw = opening.start_with?("%q")
            value = unescape(content, raw:, close: CLOSING.fetch(open, open), open:)
            expr(:str, node, value:, interpolated: value_interpolated?(node))
          end

          def value_interpolated?(node)
            node.parts.any? { |part| part.is_a?(Prism::EmbeddedStatementsNode) }
          end

          # A heredoc's body, its lines as written (`<<~` without their common indentation), never unescaped.
          def heredoc(node, opening, start)
            raw = opening.include?("'")
            body = @source.byteslice(start...node.closing_loc.start_offset)
            body = dedent(body) if opening.start_with?("<<~")
            expr(:str, node, value: body, interpolated: !raw && body.include?("\#{"))
          end

          # `body`'s lines without the least indentation of those that aren't blank, as bytes.
          def dedent(body)
            lines = body.split("\n", -1)
            lines.pop if lines.last == ""
            indent = lines.reject { |line| line.strip.empty? }.map { |line| line.bytesize - line.lstrip.bytesize }.min || 0
            lines = lines.map do |line|
              cut = line.byteslice(indent..)
              cut.nil? || !cut.valid_encoding? ? "" : cut
            end
            lines.empty? ? "" : "#{lines.join("\n")}\n"
          end

          def symbol(node)
            opening = node.opening_loc&.slice.to_s
            closing = node.closing_loc&.slice.to_s
            if node.is_a?(Prism::InterpolatedSymbolNode)
              content = @source.byteslice(node.opening_loc.end_offset...node.closing_loc.start_offset)
              return expr(:symbol, node, value: unescape(content, raw: false, close: '"', open: '"'))
            end
            value = node.value_loc.slice
            quote = [opening[-1], closing[0]].find { |character| ["'", '"'].include?(character) }
            value = unescape(value, raw: quote == "'", close: quote, open: quote) if quote
            expr(:symbol, node, value:)
          end

          # A string literal's value as the reader decodes it: in a double-quoted string `\n`, `\t`, `\s`, `\r`, `\0`
          # and `\e`, and any other escaped character as itself, with `#{...}` as written; in a single-quoted one only
          # the delimiter and `\\`.
          def unescape(content, raw:, close:, open:)
            result = +""
            index = 0
            while index < content.length
              character = content[index]
              if character == "\\"
                following = content[index + 1].to_s
                index += 2
                if !raw && ESCAPES.key?(following)
                  result << ESCAPES.fetch(following)
                elsif raw && following != close && following != "\\"
                  result << "\\" << following
                else
                  result << following
                end
              elsif !raw && character == "#" && content[index + 1] == "{"
                finish = interpolation_end(content, index)
                result << content[index...finish]
                index = finish
              else
                result << character
                index += 1
              end
            end
            result
          end

          # Where the interpolation at `start` ends, past its closing brace, its nested braces and strings.
          def interpolation_end(content, start)
            depth = 0
            index = start + 1
            while index < content.length
              case content[index]
              when "{" then depth += 1
              when "}"
                depth -= 1
                return index + 1 if depth.zero?
              end
              index += 1
            end
            content.length
          end

          def array(node)
            opening = node.opening_loc&.slice.to_s
            return words(node, opening) if opening.match?(/\A%[wWiI]/)

            items = []
            pairs = []
            node.elements.each do |element|
              case element
              when Prism::KeywordHashNode then pairs.concat(element.elements.map { |pair| hash_pair(pair) })
              when Prism::SplatNode then items << expr(:other, element)
              else items << expression(element)
              end
            end
            items << Expr.new(kind: :hash, value: pairs, line: pairs.first.first.line, text: "") unless pairs.empty?
            expr(:array, node, value: items)
          end

          # `%w[]` and `%i[]`: the words of their text, each a string or symbol whose text is itself.
          def words(node, opening)
            content = @source.byteslice(node.opening_loc.end_offset...node.closing_loc.start_offset)
            open = opening[-1]
            raw = opening.match?(/\A%[wi]/)
            value = unescape(content, raw:, close: CLOSING.fetch(open, open), open:)
            kind = opening.match?(/\A%[iI]/) ? :symbol : :str
            line = node.location.start_line
            # Words part at any Unicode whitespace (a non-breaking space too), as the Rust reader's `split_whitespace` did.
            items = value.scan(/[^[:space:]]+/).map { |item| Expr.new(kind:, value: item, line:, text: item) }
            expr(:array, node, value: items)
          end

          def hash(node)
            return expr(:other, node) if node.elements.any? { |element| element.is_a?(Prism::AssocSplatNode) }

            expr(:hash, node, value: node.elements.map { |pair| hash_pair(pair) })
          end

          # A pair's key and value; a key alone (`name:`) passes the local of its name.
          def hash_pair(pair)
            raise Unmodeled unless pair.is_a?(Prism::AssocNode)

            key = expression(pair.key)
            value = if pair.value.is_a?(Prism::ImplicitNode)
                      Expr.new(kind: :other, line: key.line, text: key.text.delete_suffix(":"))
                    else
                      expression(pair.value)
                    end
            [key, value]
          end

          def call(node)
            name = node.name.to_s
            if OPERATORS.include?(name)
              raise Unmodeled if node.call_operator_loc

              return expr(:other, node)
            end
            return expr(:other, node) if name.end_with?("=") && node.call_operator_loc
            return lambda_call(node) if lambda_call?(node, name)

            receiver = node.receiver && expression(node.receiver)
            args = arguments(node.arguments)
            block = nil
            case node.block
            when Prism::BlockArgumentNode then args << Arg.new(kind: :splat, key: nil, value: expr(:other, node.block))
            when Prism::BlockNode then block = Block.new(params: parameters(node.block.parameters), body: body(node.block.body))
            end
            expr(:call, node, value: Call.new(receiver:, name:, args:, block:))
          end

          def lambda_call?(node, name)
            LAMBDAS.include?(name) && node.receiver.nil? && node.arguments.nil? && node.opening_loc.nil? &&
              node.block.is_a?(Prism::BlockNode)
          end

          def lambda_call(node)
            block = node.block
            expr(:lambda, node, value: Block.new(params: parameters(block.parameters), body: body(block.body)))
          end

          def arguments(node)
            return [] if node.nil?

            node.arguments.flat_map do |argument|
              case argument
              when Prism::KeywordHashNode
                argument.elements.map do |element|
                  next Arg.new(kind: :splat, key: nil, value: expr(:other, element)) if element.is_a?(Prism::AssocSplatNode)

                  key, value = hash_pair(element)
                  Arg.new(kind: :pair, key:, value:)
                end
              when Prism::SplatNode, Prism::BlockArgumentNode, Prism::ForwardingArgumentsNode
                [Arg.new(kind: :splat, key: nil, value: expr(:other, argument))]
              else [Arg.new(kind: :positional, key: nil, value: expression(argument))]
              end
            end
          end

          # A block's parameters, as the names its `|...|` lists: each name, but labels and constants.
          def parameters(node)
            return [] unless node.is_a?(Prism::BlockParametersNode)

            text = node.location.slice
            inside = text[/\|(.*)\|/m, 1].to_s
            inside.scan(/([A-Za-z_\u0080-\u{10ffff}][\w\u0080-\u{10ffff}]*[?!]?)(:)?/).filter_map do |name, label|
              name if label.nil? && !name.match?(/\A[A-Z]/)
            end
          end
        end
        private_constant :Reader
      end
    end
  end
end
