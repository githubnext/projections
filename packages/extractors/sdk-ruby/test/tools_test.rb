# frozen_string_literal: true

require_relative "test_helper"

class ToolsTest < Minitest::Test
  Projections = GitHubNext::Projections
  # A tool's children outlive it in another directory than the run's, which Windows can't remove while a process works
  # in it.
  AWAY = "chdir: RbConfig::CONFIG['bindir']"

  def setup
    @root = Dir.mktmpdir
  end

  def teardown
    FileUtils.remove_entry(@root)
  end

  def test_a_tool_runs_with_its_arguments_as_given_and_the_tool_environment
    request = Fixtures.request(@root, definition: {"execution" => {"environment" => ["PROJECTIONS_TEST_GRANTED"]}})
    script = 'print ARGV.join("|"), "|", ENV.key?("PROJECTIONS_TEST_GRANTED"), "|", ENV.key?("PROJECTIONS_TEST_OTHER")'
    program, arguments = Fixtures.ruby(script)

    with_environment("PROJECTIONS_TEST_GRANTED" => "1", "PROJECTIONS_TEST_OTHER" => "1") do
      output = request.run(program, [*arguments, "a b", "$HOME"])
      assert_equal "a b|$HOME|true|false", output.stdout
    end
  end

  def test_a_tool_that_fails_says_how_it_ended_and_what_it_wrote
    program, arguments = Fixtures.ruby('$stderr.puts "no such gem"; exit 3')

    error = assert_raises(Projections::ToolFailedError) { Fixtures.request(@root).run(program, arguments) }
    assert_equal 3, error.exit_status
    assert_equal "#{program} exited with exit code 3: no such gem", error.message
  end

  def test_a_tool_over_the_extractions_limit_fails_saying_which_setting_raises_it
    request = Fixtures.request(@root, definition: {"execution" => {"maxOutputBytes" => 2}})
    program, arguments = Fixtures.ruby('print "abc"')

    error = assert_raises(Projections::ToolOutputTooLargeError) { request.run(program, arguments) }
    assert_equal 3, error.written
    assert_includes error.message, "set execution.maxOutputBytes to at least 3"
  end

  def test_a_tool_whose_child_writes_past_the_most_anything_reads_fails_rather_than_waiting
    child = "loop { $stdout.write(\"x\" * 65_536) }"
    program, arguments = Fixtures.ruby("Process.wait(spawn(RbConfig.ruby, \"-e\", #{child.dump}, #{AWAY}))")

    error = Timeout.timeout(120) do
      assert_raises(Projections::ToolOutputTooLargeError) { Fixtures.request(@root).run(program, arguments) }
    end
    assert_nil error.written
  end

  # The child sleeps far longer than the test waits, so the run can't have waited for it; the wait leaves room for a
  # slow runner (Windows') to write the 128 MiB that stops the tool.
  def test_a_tool_whose_quiet_child_holds_stderr_fails_when_it_writes_too_much
    script = "spawn(RbConfig.ruby, '-e', 'sleep 90', #{AWAY}); loop { $stdout.write('x' * 65_536) }"
    program, arguments = Fixtures.ruby(script)

    error = Timeout.timeout(60) do
      assert_raises(Projections::ToolOutputTooLargeError) { Fixtures.request(@root).run(program, arguments) }
    end
    assert_nil error.written
  end

  def test_text_added_to_a_tool_failures_message_never_reaches_the_summary
    request = Fixtures.request(@root, definition: {"execution" => {"maxOutputBytes" => 2}})
    program, arguments = Fixtures.ruby('print "abc"')
    error = assert_raises(Projections::ToolOutputTooLargeError) { request.run(program, arguments) }
    error.message << ": s3cr3t-token"

    refute_includes Projections.const_get(:FailureSummary).of(error), "s3cr3t-token"
  end

  def test_a_tool_failures_output_stays_out_of_a_wrapper_that_quoted_it_before_its_message_grew
    program, arguments = Fixtures.ruby('$stderr.print "s3cr3t-token"; exit 3')
    error = assert_raises(Projections::ToolFailedError) { Fixtures.request(@root).run(program, arguments) }
    wrapper = begin
      begin
        raise error
      rescue Projections::ToolFailedError => failed
        raise RuntimeError, "Cannot fetch: #{failed.message}"
      end
    rescue RuntimeError => wrapped
      wrapped
    end
    error.message << " (retried)"

    summary = Projections.const_get(:FailureSummary).of(wrapper, :messages)
    refute_includes summary, "s3cr3t-token"
    assert summary.start_with?("Cannot fetch"), summary
  end

  def test_a_tool_whose_quiet_child_holds_stdin_fails_when_it_writes_too_much
    child = "spawn(RbConfig.ruby, '-e', 'sleep 20', out: File::NULL, err: File::NULL, #{AWAY})"
    program, arguments = Fixtures.ruby("#{child}; loop { $stdout.write(\"x\" * 65_536) }")

    error = Timeout.timeout(15) do
      assert_raises(Projections::ToolOutputTooLargeError) do
        Fixtures.request(@root).run(program, arguments, stdin: "x" * 1_048_576)
      end
    end
    assert_nil error.written
  end

  def test_a_tool_named_without_a_path_is_found_on_the_tool_environments_path
    error = assert_raises(Projections::ToolNotStartedError) do
      Fixtures.request(@root).run("projections-no-such-tool", purpose: "Listing the gems")
    end
    assert_equal "Listing the gems", error.purpose
    assert_equal "Could not start projections-no-such-tool", error.message
  end

  def test_an_untrusted_run_runs_no_tool
    program, arguments = Fixtures.ruby("exit 0")

    assert_raises(Projections::TrustRequiredError) { Fixtures.request(@root, trusted: false).run(program, arguments) }
  end

  def test_a_signal_is_said_by_its_name
    assert_equal "SIGKILL", Projections.const_get(:Tools).stopped_by(9)
  end

  def test_a_failed_tools_words_are_its_purpose_then_how_it_ended_as_the_sdks_messages
    program, arguments = Fixtures.ruby("exit 3")
    error = assert_raises(Projections::ToolFailedError) do
      Fixtures.request(@root).run(program, arguments, purpose: " Fetching\n the gems ")
    end

    assert_equal "Fetching the gems failed: #{program} exited with exit code 3", summary(error)
    assert_equal [{"id" => "sdk.purpose-failed", "args" => {"purpose" => "Fetching the gems"}},
                  {"id" => "sdk.tool-exited", "args" => {"tool" => program, "code" => 3}}], words(error)
    # Messages the extractor chose to share are its own words.
    assert_nil words(error, :messages)
    unstarted = assert_raises(Projections::ToolNotStartedError) { Fixtures.request(@root).run("projections-no-such-tool") }
    assert_equal [{"id" => "sdk.tool-not-started", "args" => {"tool" => "projections-no-such-tool"}}], words(unstarted)
    # A `ToolError` the SDK's runner didn't raise says its author's words, which have no message of ours.
    assert_nil words(Projections::ToolError.new("It broke", "make", "make broke"))
  end

  def test_a_tool_a_signal_stopped_says_which_as_the_sdks_message
    skip "a POSIX signal" if Gem.win_platform?
    program, arguments = Fixtures.ruby('Process.kill(:KILL, Process.pid)')
    error = assert_raises(Projections::ToolFailedError) { Fixtures.request(@root).run(program, arguments) }

    assert_equal [{"id" => "sdk.tool-stopped", "args" => {"tool" => program, "by" => "name", "signal" => "SIGKILL"}}],
                 words(error)
    unnamed = Projections::ToolFailedError.new("make", Struct.new(:exitstatus, :termsig).new(nil, 200), "", "")
    assert_equal "make was stopped by signal 200", summary(unnamed)
    assert_equal [{"id" => "sdk.tool-stopped", "args" => {"tool" => "make", "by" => "number", "signal" => 200}}],
                 words(unnamed)
  end

  def test_a_tool_over_its_runs_limit_says_which_setting_raises_it_as_the_sdks_message
    request = Fixtures.request(@root, definition: {"execution" => {"maxOutputBytes" => 2000}})
    program, arguments = Fixtures.ruby('print "x" * 1500')
    error = assert_raises(Projections::ToolOutputTooLargeError) { request.run(program, arguments, max_stdout: 1000) }

    assert_includes summary(error), "which its max_stdout sets"
    assert_equal [{"id" => "sdk.tool-output-too-large",
                   "args" => {"tool" => program, "setting" => "max_stdout", "most" => Projections::MAX_STDOUT,
                              "over" => "command", "written" => 1500, "limit" => 1000, "extraction" => 2000}}],
                 words(error)
  end

  def test_a_summary_cut_to_its_bound_has_no_words_which_would_say_more
    program, arguments = Fixtures.ruby("exit 3")
    long = "projections-#{'x' * Projections.const_get(:FailureSummary)::MAX_SUMMARY_CHARS}"

    assert_equal 2, words(failed(program, arguments, "Building")).length
    [failed(program, arguments, "Building " * 120), failed(long, [])].each do |cut|
      assert summary(cut).end_with?("…"), summary(cut)
      assert_nil words(cut)
    end
  end

  def test_a_size_is_said_in_whole_tenths_with_a_half_rounded_up_as_the_catalog_says_it
    {1_310_720 => "1.3 MiB", 1_153_433 => "1.1 MiB", 2_097_151 => "2.0 MiB", 3 << 20 => "3 MiB"}.each do |count, said|
      assert_equal said, Projections.const_get(:Tools).size(count)
    end
  end

  def test_a_tool_is_recorded_with_how_it_ended
    program, arguments = Fixtures.ruby("exit 3")

    assert_raises(Projections::ToolFailedError) { Fixtures.request(@root).run(program, arguments, purpose: " Checking ") }
    assert_raises(Projections::ToolNotStartedError) { Fixtures.request(@root).run(File.join(@root, "missing")) }
    failed, missing = Projections.started.last(2)
    assert_equal({"program" => program, "purpose" => "Checking", "directory" => @root, "outcome" => "exited",
                  "exitCode" => 3}, failed)
    assert_equal "not-started", missing["outcome"]
    refute_empty missing["reason"]
  end

  def test_the_record_is_reported_only_when_the_runner_asks
    program, arguments = Fixtures.ruby("exit 0")
    reported = [nil, "1"].map do |asked|
      with_environment(Projections::Launch::REPORT_STARTED => asked) do
        _, stdout, = Fixtures.run(@root) { |request| request.run(program, arguments) && {} }
        Projections::Json.parse(stdout)["started"]
      end
    end

    assert_nil reported.first
    assert_equal({"program" => program, "directory" => @root, "outcome" => "exited", "exitCode" => 0},
                 reported.last.last)
  end

  private

  # `error`'s failure summary, as `summaries` shares it.
  def summary(error, summaries = :sdk)
    Projections.const_get(:FailureSummary).of(error, summaries)
  end

  # `error`'s failure summary's words, the SDKs' messages, as `summaries` shares it.
  def words(error, summaries = :sdk)
    Projections.const_get(:FailureSummary).with_words(error, summaries).last
  end

  # The error running `program` with `arguments` for `purpose` raised.
  def failed(program, arguments, purpose = nil)
    Fixtures.request(@root).run(program, arguments, purpose:)
  rescue Projections::ToolError => error
    error
  end

  def with_environment(values)
    saved = values.keys.to_h { |name| [name, ENV.fetch(name, nil)] }
    values.each { |name, value| ENV[name] = value }
    yield
  ensure
    saved.each { |name, value| ENV[name] = value }
  end
end
