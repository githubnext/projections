# frozen_string_literal: true

# TEMPORARY DIAGNOSTIC, not to be merged: runs every test file in one process, as rake does, in random orders, to catch
# test_a_tool_whose_quiet_child_holds_stderr_fails_when_it_writes_too_much stalling, and says which test ran before it
# and what zz_probe.rb saw.

require_relative "test_helper"

class ZzDiagnoseQuietChildTest < Minitest::Test
  RUNS = 200
  QUIET = "test_a_tool_whose_quiet_child_holds_stderr_fails_when_it_writes_too_much"

  def test_diagnose_the_quiet_child_in_the_suite
    here = __dir__
    lib = File.expand_path("../lib", here)
    found = []
    times = []
    RUNS.times do
      seed = rand(1..65_535)
      started = Process.clock_gettime(Process::CLOCK_MONOTONIC)
      # The one stall so far came with the quiet test first in its process: each run is that test alone, in a new one.
      script = "require #{File.join(here, "tools_test.rb").dump}"
      outside = nil
      output = Open3.popen2e(RbConfig.ruby, "-I#{lib}", "-I#{here}", "-r#{File.join(here, "test_helper")}",
                             "-r#{File.join(here, "zz_probe")}", "-e", script, "--", "--seed", seed.to_s, "-v",
                             "-n", QUIET) do |stdin, both, waiter|
        stdin.close
        reader = Thread.new { both.read }
        # Seen from outside, as a stuck process can't say: the test process's tree 15 and 25 s in, with each one's CPU
        # time, so the two say what is still working.
        outside = "15s #{tree(waiter.pid)}; 25s #{reader.join(10) ? "done" : tree(waiter.pid)}" unless reader.join(15)
        reader.value
      end
      times << (Process.clock_gettime(Process::CLOCK_MONOTONIC) - started).round
      names = output.scan(/^\w+#(\w+) = ([\d.]+) s = (\S)/)
      index = names.index { |name, _, _| name == QUIET }
      quiet = index && names[index]
      next unless quiet.nil? || quiet[2] != "." || quiet[1].to_f > 20

      probe = output[/PROBE[^\n]*/] || "no probe"
      ending = output.lines.last(6).join.gsub(/\s+/, " ")[-500..] || output
      found << "seed #{seed}: outside #{outside}; #{probe[0, 600]}; output ends #{ending}"
    end
    flunk("DIAG first-in-process runs #{RUNS}: stalls #{found.size}; times #{times.minmax}; #{found.first(3).join(" | ")}")
  end

  # `pid` and its descendants, each as pid<parent:name:CPU time.
  def tree(pid)
    script = "Get-CimInstance Win32_Process | ForEach-Object { \"$($_.ProcessId)<$($_.ParentProcessId):$($_.Name):$([int64](($_.UserModeTime + $_.KernelModeTime) / 10000))ms\" }"
    entries = IO.popen(["powershell", "-NoProfile", "-Command", script], err: File::NULL, &:read).split
    family = [pid.to_s]
    3.times do
      entries.each do |entry|
        child, parent, = entry.split(/[<:]/, 3)
        family << child if family.include?(parent) && !family.include?(child)
      end
    end
    entries.select { |entry| family.include?(entry.split(/[<:]/, 3).first) }.join(",")
  rescue SystemCallError => error
    "unknown (#{error.class})"
  end
end
