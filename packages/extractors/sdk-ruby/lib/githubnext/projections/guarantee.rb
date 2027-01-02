# frozen_string_literal: true

module GitHubNext
  module Projections
    # A guarantee with a check (decision 0231): once a stage that gives it has run, its check says whether its promise
    # holds of the context, and the run fails, naming the stage, when it doesn't. Give one where the check is cheap and
    # meaningful; a stage gives a guarantee without one as its value alone, as `Projections.guarantee` makes it.
    # `Guarantee.new(INTERNAL_STRIPPED) { |names| names.none? { |name| name.start_with?("_") } }`, say. It is frozen:
    # a pipeline keeps the guarantee it was made with.
    class Guarantee
      # Its value: its extractor, `/guarantee/` and its name, as `Projections.guarantee` makes it.
      attr_reader :name
      # Whether its promise holds of the context, once a stage that gives it has run: anything that responds to `call`.
      attr_reader :check

      # The guarantee `name`, a value `Projections.guarantee` makes, checked by `check`, a block or anything that
      # responds to `call`, given the context.
      def initialize(name, check = nil, &block)
        raise TypeError, "A guarantee's name is a string, not #{Messages.described(name)}" unless name.is_a?(String)
        raise ArgumentError, "The guarantee `#{name}` needs a check or a block, not both" if check && block

        @name = name.dup.freeze
        @check = check || block
        raise ArgumentError, "The guarantee `#{name}` needs a check that responds to call" unless @check.respond_to?(:call)

        freeze
      end

      # Whether its promise holds of `context`.
      def holds?(context)
        @check.call(context)
      end

      # Its class and name, as a line of text.
      def inspect
        "#<#{self.class.name} #{name}>"
      end
    end

    # A stage's guarantee broke: it gave `guarantee`, whose check found it doesn't hold once the stage had run.
    class GuaranteeBrokenError < Error
      # The stage that gave it.
      attr_reader :stage
      # The guarantee's value.
      attr_reader :guarantee

      def initialize(stage, guarantee)
        @stage = stage
        @guarantee = guarantee
        super(Messages.say(:guarantee_broken, stage:, guarantee:))
      end
    end

    # The guarantee `name` of `extractor` (decision 0231): `<extractor>/guarantee/<name>`, so
    # `guarantee("typescript-public-api", "internal-stripped")` is `"typescript-public-api/guarantee/internal-stripped"`,
    # which never equals a stage's name. Fails, with the SDK contract's words, when either isn't lowercase words joined
    # by hyphens, starting with a letter.
    def self.guarantee(extractor, name)
      raise ArgumentError, Messages.say(:guarantee_name, extractor:, name:) unless Guarantees.word?(extractor) &&
                                                                                    Guarantees.word?(name)

      "#{extractor}/guarantee/#{name}".freeze
    end

    # An extractor's guarantees, to export as constants beside its stage names: each of `keys` under `extractor`, so
    # `guarantees("prisma", tables_read: "tables-read").tables_read` is `"prisma/guarantee/tables-read"`. Name each for
    # the state it promises (`tables-read`, not `tables`), and document what holds once it's given. Fails, with the SDK
    # contract's words, on an extractor or name that isn't lowercase words joined by hyphens, even with no names.
    def self.guarantees(extractor, **keys)
      # Checked on its own, so an extractor with no guarantees yet is still checked; the message then names no guarantee.
      raise ArgumentError, Messages.say(:guarantee_name, extractor:, name: "") unless Guarantees.word?(extractor)

      Data.define(*keys.keys).new(**keys.transform_values { |name| guarantee(extractor, name) })
    end

    # How a pipeline reads and enforces what its stages give and need.
    module Guarantees
      module_function

      # Whether `text` is lowercase words joined by hyphens, the first starting with a letter, as a stage's namespace
      # and name are.
      def word?(text)
        text.is_a?(String) && text.match?(Namespace::NAME)
      end

      # The value of a guarantee a stage gives or needs, with its check or without.
      def value(given)
        given.is_a?(Guarantee) ? given.name : given
      end

      # What a stage declares it gives (`field` `:gives`, each a value or a `Guarantee`) or needs (each a value), frozen
      # copies, so changing what it was given afterwards changes nothing.
      def declared(field, guarantees)
        Array(guarantees).map do |given|
          next given if given.is_a?(Guarantee) && field == :gives
          next given.name if given.is_a?(Guarantee)
          next given.dup.freeze if given.is_a?(String)

          raise TypeError, "A stage's #{field} are guarantees, not #{Messages.described(given)}"
        end.freeze
      end

      # The SDK contract's words for the first of `stages` that needs a guarantee no stage before it gives, in the
      # order they run, naming the first stage after it that gives it, if one does; nil when each need is met.
      def unmet(stages)
        stages.each_with_index do |stage, at|
          need = stage.needs.find { |each| stages[...at].none? { |earlier| earlier.gives?(each) } }
          next unless need

          return unmet_need(stage, need, stages[at + 1..].find { |later| later.gives?(need) })
        end
        nil
      end

      # The SDK contract's words for `stage`'s `need`, which no stage before it gives, and `giver`, the first stage
      # after it that does, if one does.
      def unmet_need(stage, need, giver)
        if giver
          Messages.say(:guarantee_given_later, stage: stage.name, guarantee: need, giver: giver.name)
        else
          Messages.say(:guarantee_not_given, stage: stage.name, guarantee: need)
        end
      end

      # The checks `stage`, in place of `replaced`, keeps, by value: each guarantee it gives without a check keeps
      # every check `replaced` declares of it, or kept itself (`replaced_kept`), all of which must hold, so a wrapper
      # that skips the stage it wraps is still found out. Fails, with the SDK contract's words, when it doesn't give
      # each guarantee `replaced` gave.
      def kept(replaced, replaced_kept, stage)
        dropped = replaced.gives.map { |given| value(given) }.find { |given| !stage.gives?(given) }
        if dropped
          raise ArgumentError, Messages.say(:guarantee_dropped, stage: stage.name, replaced: replaced.name,
                                                                guarantee: dropped)
        end

        unchecked = stage.gives.grep(String).uniq
        unchecked.to_h { |given| [given, checks(replaced, replaced_kept, given)] }.reject { |_, held| held.empty? }.freeze
      end

      # Every check `stage` has of the guarantee `given`: those it declares, then those it keeps (`kept`).
      def checks(stage, kept, given)
        [*stage.gives.select { |old| old.is_a?(Guarantee) && old.name == given }, *kept.fetch(given, [])].freeze
      end

      # The value of the first guarantee `stage` gives, in the order it declares them, whose check, or one it keeps
      # (`kept`, by value), finds it doesn't hold of `context`; nil when each holds.
      def broken(stage, kept, context)
        given = stage.gives.find do |each|
          held = each.is_a?(Guarantee) ? [each] : kept.fetch(each, [])
          !held.all? { |guarantee| guarantee.holds?(context) }
        end
        given && value(given)
      end

      # The key under which a fiber notes the stage whose checks `Pipeline#run` runs itself, once it has called it.
      DEFERRED = :githubnext_projections_deferred_checks

      # Calls the block, in which `Stage#call` leaves `stage`'s checks to its caller, which runs them once it returns.
      def deferring(stage)
        outer = Thread.current[DEFERRED]
        Thread.current[DEFERRED] = stage
        yield
      ensure
        Thread.current[DEFERRED] = outer
      end

      # Whether `Stage#call` leaves `stage`'s checks to its caller (`deferring`).
      def deferred?(stage)
        Thread.current[DEFERRED].equal?(stage)
      end
    end
  end
end
