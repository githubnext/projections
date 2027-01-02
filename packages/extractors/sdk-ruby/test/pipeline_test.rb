# frozen_string_literal: true

require_relative "test_helper"

class PipelineTest < Minitest::Test
  Projections = GitHubNext::Projections

  def stage(name)
    Projections::Stage.new(name) { |ran| ran << name }
  end

  def test_a_composition_runs_its_stages_in_order
    pipeline = Projections::Pipeline.new([stage("a/one"), stage("a/two")])
                                    .before("a/two", stage("team/first"))
                                    .after("a/two", stage("team/last"))
                                    .replace("a/one", stage("team/one"))

    assert_equal %w[team/one team/first a/two team/last], pipeline.run([])
    assert_equal %w[team/one a/two], pipeline.without("team/first").without("team/last").stages.map(&:name)
  end

  def test_a_name_changed_after_the_pipeline_checked_it_never_renames_its_stage
    name = +"a/one"
    pipeline = Projections::Pipeline.new([stage(name), stage("a/two")])
    name.replace("a/two")

    assert_equal ["a/one", "a/two"], pipeline.stages.map(&:name)
  end

  def test_a_stage_the_pipeline_lacks_or_has_twice_fails_before_any_runs
    pipeline = Projections::Pipeline.new([stage("a/one")])

    missing = assert_raises(ArgumentError) { pipeline.before("a/two", stage("b/one")) }
    assert_equal "the pipeline was to run a stage before `a/two`, which it doesn't have; its stages are a/one",
                 missing.message
    duplicate = assert_raises(ArgumentError) { pipeline.after("a/one", stage("a/one")) }
    assert_equal "the pipeline has two stages named `a/one`; its stages are a/one, a/one", duplicate.message
  end

  def test_a_stage_that_fails_raises_its_failure_from_the_stages_error
    failing = Projections::Stage.new("a/fails") { raise KeyError, "token" }

    error = assert_raises(Projections::StageFailedError) { Projections::Pipeline.new([failing]).run([]) }
    assert_equal 'Stage "a/fails" failed', error.message
    assert_instance_of KeyError, error.cause
    assert_equal 'Stage "a/fails" failed with KeyError', Projections.const_get(:FailureSummary).of(error)
    assert_equal [{"id" => "sdk.stage-failed-with-type", "args" => {"stage" => '"a/fails"', "type" => "KeyError"}}],
                 Projections.const_get(:FailureSummary).with_words(error).last
  end

  def test_text_added_to_a_stage_failures_message_never_reaches_the_summary
    failing = Projections::Stage.new("a/fails") { raise KeyError, "token" }
    error = assert_raises(Projections::StageFailedError) { Projections::Pipeline.new([failing]).run([]) }
    error.message << ": s3cr3t-token"
    GC.start(full_mark: true, immediate_sweep: true)

    assert_equal 'Stage "a/fails" failed with KeyError', Projections.const_get(:FailureSummary).of(error)
    refute_includes Projections.const_get(:FailureSummary).of(error, :messages), "s3cr3t-token"
  end

  STRIPPED = GitHubNext::Projections.guarantee("typescript-public-api", "internal-stripped")
  BROKEN = "`wrapped` gives `typescript-public-api/guarantee/internal-stripped`, which doesn't hold once it has run"

  def test_guarantees_are_the_extractor_then_guarantee_then_each_key
    names = Projections.guarantees("prisma", tables_read: "tables-read", uses_drawn: "uses-drawn")

    assert_equal ["prisma/guarantee/tables-read", "prisma/guarantee/uses-drawn"], [names.tables_read, names.uses_drawn]
    assert_match "not `prisma` and `TablesRead`",
                 assert_raises(ArgumentError) { Projections.guarantees("prisma", tables_read: "TablesRead") }.message
    ["Prisma", ""].each do |extractor|
      assert_match "not `#{extractor}` and ``", assert_raises(ArgumentError) { Projections.guarantees(extractor) }.message
    end
  end

  def test_a_replacement_keeps_every_check_the_stage_it_replaces_declares
    checks = %w[strip audit].map { |name| Projections::Guarantee.new(STRIPPED) { |ran| ran.include?(name) } }
    defaults = Projections::Pipeline.new([Projections::Stage.new("strip", gives: checks) { |ran| ran << "strip" }])
    wrapped = defaults.replace("strip", Projections::Stage.new("wrapped", gives: [STRIPPED]) { |ran| ran << "strip" })

    assert_equal BROKEN, assert_raises(Projections::GuaranteeBrokenError) { wrapped.run([]) }.message
    assert_equal %w[audit strip], wrapped.run(["audit"])
  end

  def test_a_stage_run_on_its_own_checks_what_it_gives
    checked = Projections::Guarantee.new(STRIPPED) { |names| names.none? { |name| name.start_with?("_") } }
    wrapped = Projections::Stage.new("wrapped", gives: [checked]) { |names| names << "api" }

    assert_equal BROKEN, assert_raises(Projections::GuaranteeBrokenError) { wrapped.call(["_internal"]) }.message
    assert_equal %w[api], wrapped.call([])
  end

  def test_a_stage_answers_what_its_operation_answers
    holds = Projections::Guarantee.new(STRIPPED) { true }

    assert_equal 2, Projections::Stage.new("count") { |items| items.length }.call([1, 2])
    assert_equal 2, Projections::Stage.new("count", gives: [holds]) { |items| items.length }.call([1, 2])
  end

  # A stage that overrides `call`, counting its calls, and then runs as a stage runs.
  class Counted < GitHubNext::Projections::Stage
    attr_reader :calls

    def initialize(...)
      super
      @calls = 0
    end

    def call(context)
      @calls += 1
      context << "counted"
      super
    end
  end

  def test_a_replacement_that_overrides_call_is_kept_and_its_checks_run_once
    checked = Hash.new(0)
    counted = Projections.guarantee("acme", "counted")
    stripped = Projections::Guarantee.new(STRIPPED) { |ran| (checked[:stripped] += 1) && ran.include?("strip") }
    own = Projections::Guarantee.new(counted) { |ran| (checked[:counted] += 1) && ran.include?("counted") }
    defaults = Projections::Pipeline.new([Projections::Stage.new("strip", gives: [stripped]) { |ran| ran << "strip" }])
    replacement = Counted.new("wrapped", gives: [STRIPPED, own]) { |ran| ran << "strip" }
    pipeline = defaults.replace("strip", replacement).after("wrapped", stage("report"))

    assert_same replacement, pipeline.stages.first
    assert_equal %w[counted strip report], pipeline.run([])
    assert_equal [1, {stripped: 1, counted: 1}], [replacement.calls, checked]

    skipping = defaults.replace("strip", Counted.new("wrapped", gives: [STRIPPED]) { nil })
    assert_equal BROKEN, assert_raises(Projections::GuaranteeBrokenError) { skipping.run([]) }.message
    again = pipeline.replace("wrapped", Projections::Stage.new("again", gives: [STRIPPED, counted]) { nil })
    assert_match "`again` gives `#{STRIPPED}`", assert_raises(Projections::GuaranteeBrokenError) { again.run([]) }.message
  end

  def test_what_a_stage_declares_changed_after_it_is_made_changes_nothing
    needs = [+STRIPPED]
    gives = [+"prisma/guarantee/tables-read"]
    pipeline = Projections::Pipeline.new([Projections::Stage.new("uses", gives:, needs:) { nil }])
    needs.first.replace("prisma/guarantee/tables-read")
    needs << "prisma/guarantee/uses-drawn"
    gives.first.replace(STRIPPED)

    assert_equal [[STRIPPED], ["prisma/guarantee/tables-read"]], [pipeline.stages.first.needs, pipeline.stages.first.gives]
    assert_predicate Projections::Guarantee.new(STRIPPED) { true }, :frozen?
  end
end
