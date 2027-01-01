# frozen_string_literal: true

# TEMPORARY DIAGNOSTIC, not to be merged: runs every test file in one process, as rake does, in random orders, to catch
# test_a_tool_whose_quiet_child_holds_stderr_fails_when_it_writes_too_much stalling, and says which test ran before it
# and what zz_probe.rb saw.

require_relative "test_helper"

class ZzDiagnoseQuietChildTest < Minitest::Test
  RUNS = 80
  QUIET = "test_a_tool_whose_quiet_child_holds_stderr_fails_when_it_writes_too_much"

  def test_diagnose_the_quiet_child_in_the_suite
    here = __dir__
    lib = File.expand_path("../lib", here)
    found = []
    times = []
    RUNS.times do
      seed = rand(1..65_535)
      started = Process.clock_gettime(Process::CLOCK_MONOTONIC)
      files = Dir[File.join(here, "*_test.rb")].reject { |file| File.basename(file).start_with?("zz_") }
      script = "ARGV.shift(0); #{files.map { |file| "require #{file.dump}" }.join("; ")}"
      output, = Open3.capture2e(RbConfig.ruby, "-I#{lib}", "-I#{here}", "-r#{File.join(here, "test_helper")}",
                                "-r#{File.join(here, "zz_probe")}", "-e", script, "--", "--seed", seed.to_s, "-v")
      times << (Process.clock_gettime(Process::CLOCK_MONOTONIC) - started).round
      names = output.scan(/^\w+#(\w+) = ([\d.]+) s = (\S)/)
      index = names.index { |name, _, _| name == QUIET }
      quiet = index && names[index]
      next unless quiet.nil? || quiet[2] != "." || quiet[1].to_f > 20

      previous = index && index.positive? ? names[index - 1][0].sub(/\Atest_/, "")[0, 60] : "first"
      probe = output[/PROBE[^\n]*/] || "no probe"
      found << "seed #{seed}: quiet #{quiet&.values_at(1, 2)&.join(" ")} after #{previous}; #{probe[0, 1200]}"
    end
    flunk("DIAG suite runs #{RUNS}: stalls #{found.size}; times #{times.minmax}; #{found.first(2).join(" | ")}")
  end
end
