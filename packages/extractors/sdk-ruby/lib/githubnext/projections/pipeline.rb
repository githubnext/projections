# frozen_string_literal: true

module GitHubNext
  module Projections
    # A pipeline's stage failed: `Stage "<name>" failed`, raised with the stage's error as its cause. A failure's
    # summary says these words, the SDK's own, for a stage the pipeline ran, never what its cause says.
    class StageFailedError < Error
      # The stage that failed.
      attr_reader :stage

      def initialize(stage)
        @stage = stage
        super("Stage #{Json.generate(stage)} failed")
      end
    end

    # A named stage of a pipeline: an operation over the shared context, run in the pipeline's order. Its name is the
    # extractor's namespace and its own (`turbo/tasks`); what it does is a block, or anything that responds to `call`,
    # given the context. It may say what it requires of earlier stages and what it promises later ones as guarantees
    # (decision 0231): it `needs` one an earlier stage `gives`, rather than relying on the order or names of the stages:
    # `Stage.new(NAMES.dependencies, needs: [GUARANTEES.tasks_drawn]) { |context| … }`, say.
    class Stage
      # Its name: the extractor's namespace and its own.
      attr_reader :name
      # The guarantees it gives the stages after it, in the order it declares them: each a value, as
      # `Projections.guarantee` makes it, or a `Guarantee`, whose check runs once it has run.
      attr_reader :gives
      # The values of the guarantees it needs a stage before it to give, in the order it declares them.
      attr_reader :needs

      # The stage `name`, which runs `operation` or the block, giving `gives` (values or `Guarantee`s) to the stages
      # after it and needing a stage before it to give each of `needs` (values, or `Guarantee`s, read as their values).
      def initialize(name, operation = nil, gives: [], needs: [], &block)
        raise ArgumentError, "A stage needs a name" unless name.is_a?(String) && !name.empty?
        raise ArgumentError, "The stage `#{name}` needs an operation or a block, not both" if operation && block

        # A frozen copy, so a name changed after the pipeline checked it never renames the stage.
        @name = name.dup.freeze
        @operation = operation || block
        raise ArgumentError, "The stage `#{name}` needs an operation that responds to call" unless @operation.respond_to?(:call)

        @gives = Guarantees.declared(:gives, gives)
        @needs = Guarantees.declared(:needs, needs)
      end

      # Runs it over `context`, then checks each guarantee it gives that has a check (`check`), and answers what its
      # operation answers. A library that runs its stages itself, rather than through `Pipeline#run`, runs each with
      # this, so their checks run (not those it keeps in a pipeline as a replacement: `Pipeline#run` runs those, and a
      # stage's own, itself, once it has called it).
      def call(context)
        result = @operation.call(context)
        check(context) unless Guarantees.deferred?(self)
        result
      end

      # Checks each guarantee it gives that has a check, once it has run over `context`; raises
      # `GuaranteeBrokenError`, with the SDK contract's words, naming the stage and the guarantee, when one doesn't hold.
      def check(context)
        broken = Guarantees.broken(self, {}, context)
        raise GuaranteeBrokenError.new(name, broken) if broken

        context
      end

      # Whether it gives the guarantee whose value is `value`.
      def gives?(value)
        gives.any? { |given| Guarantees.value(given) == value }
      end

      # Its class and name, as a line of text.
      def inspect
        "#<#{self.class.name} #{name}>"
      end
    end

    # Immutable, ordered named stages over one shared context, which a team composes with stages of its own (`before`,
    # `after`, `replace`, `without`, each a new pipeline). The other SDKs have the same pipeline, with the same names and
    # messages. A composition that names a stage it doesn't have, or has two stages with one name, fails when it is
    # composed; one in which a stage needs a guarantee no stage before it gives fails when it is checked or run, before
    # any stage runs, so a composition may add the stage that gives it later.
    class Pipeline
      # Its stages, in the order they run.
      attr_reader :stages

      # A pipeline of `stages`, in order; fails when two have one name, before any runs.
      def initialize(stages = [])
        # The checks each replacement keeps of the stage it replaced, by value, for each guarantee it gives without
        # one: kept beside the stage, which the pipeline runs as it was given.
        @kept = {}.compare_by_identity.freeze
        stages = stages.to_a.dup.freeze
        names = {}
        stages.each do |stage|
          raise TypeError, "A pipeline's stages are Stages, not #{Messages.described(stage)}" unless stage.is_a?(Stage)
          if names.key?(stage.name)
            raise ArgumentError, Messages.say(:stage_duplicate, name: stage.name, stages: stages.map(&:name).join(", "))
          end

          names[stage.name] = true
        end
        @stages = stages
      end

      # A new pipeline with `added` before the stage named `name`; fails when it has no such stage, or a name twice.
      def before(name, *added)
        index = index(name, "before")
        composed([*stages[...index], *added, *stages[index..]])
      end

      # A new pipeline with `added` after the stage named `name`; fails when it has no such stage, or a name twice.
      def after(name, *added)
        index = index(name, "after") + 1
        composed([*stages[...index], *added, *stages[index..]])
      end

      # A new pipeline with `stage` in place of the one named `name`; fails when it has no such stage, when `stage` has
      # another stage's name, or else when it doesn't give each guarantee the one it replaces gave. A guarantee `stage`
      # gives without a check keeps every check the replaced stage declares of it, each of which must hold.
      def replace(name, stage)
        index = index(name, "in place of")
        # A name the replacement repeats is the composition's failure before any guarantee it drops.
        pipeline = composed([*stages[...index], stage, *stages[index + 1..]])
        replaced = stages[index]
        pipeline.keeping(stage, Guarantees.kept(replaced, @kept.fetch(replaced, {}), stage))
      end

      # A new pipeline without the stage named `name`; fails when it has no such stage.
      def without(name)
        index = index(name, "without")
        composed([*stages[...index], *stages[index + 1..]])
      end

      # Fails, with the SDK contract's words, when a stage needs a guarantee no stage before it gives: the first such
      # need, in the order the stages run, naming the first stage after it that gives it, if one does (decision 0231).
      # An extraction checks it before it reads anything, so no other failure comes first.
      def check
        failure = Guarantees.unmet(stages)
        raise ArgumentError, failure if failure

        self
      end

      # Checks the pipeline's guarantees (`check`), then runs each stage over `context`, in order, and answers it; a
      # `Context` is finished then, its entries drawn. A stage's failure raises `StageFailedError`
      # (`Stage "<name>" failed`), its cause the stage's error; a guarantee it gives whose check then finds it doesn't
      # hold raises `GuaranteeBrokenError`.
      def run(context)
        check
        stages.each do |stage|
          begin
            Guarantees.deferring(stage) { stage.call(context) }
          rescue StandardError, ScriptError
            failure = StageFailedError.new(stage.name)
            # The stage's name, quoted as its summary quotes it.
            FailureSummary.stage_failed(failure, failure.message,
                                        Words.message(Words::STAGE_FAILED, stage: Json.generate(stage.name)))
            raise failure
          end
          broken = Guarantees.broken(stage, @kept.fetch(stage, {}), context)
          raise GuaranteeBrokenError.new(stage.name, broken) if broken
        end
        context.finish if context.is_a?(Context)
        context
      end

      protected

      # This pipeline, whose stage `stage` keeps `checks`, by value, as well as those each other stage keeps.
      def keeping(stage, checks)
        @kept = @kept.merge(stage => checks).freeze unless checks.empty?
        self
      end

      private

      # A new pipeline of `stages`, each of which keeps the checks it keeps in this one.
      def composed(stages)
        kept = @kept.select { |stage, _| stages.any? { |each| each.equal?(stage) } }
        kept.reduce(Pipeline.new(stages)) { |pipeline, (stage, checks)| pipeline.keeping(stage, checks) }
      end

      def index(name, place)
        found = stages.index { |stage| stage.name == name }
        return found if found

        raise ArgumentError, Messages.say(:stage_missing, place:, name:, stages: stages.map(&:name).join(", "))
      end
    end
  end
end
