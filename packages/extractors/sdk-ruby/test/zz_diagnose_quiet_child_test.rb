# frozen_string_literal: true

# TEMPORARY DIAGNOSTIC, not to be merged: repeats test_a_tool_whose_quiet_child_holds_stderr_fails_when_it_writes_too_much
# and records, when the tool's stdout stalls, how far it got and what the tool said.

require_relative "test_helper"

module QuietChildProbe
  PROBE = {counted: 0, last: 0.0, stderr: +"", stdout: nil, pid: nil}

  def read_bounded(pipe, limit)
    PROBE[:stdout] = pipe
    super
  end

  def read_chunk(pipe)
    chunk = super
    if pipe.equal?(PROBE[:stdout])
      PROBE[:counted] += chunk.bytesize if chunk
      PROBE[:last] = Process.clock_gettime(Process::CLOCK_MONOTONIC)
    elsif chunk && PROBE[:stderr].bytesize < 600
      PROBE[:stderr] << chunk
    end
    chunk
  end
end

module SpawnProbe
  def spawn(*arguments, **options)
    pid = super
    QuietChildProbe::PROBE[:pid] = pid
    pid
  end
end

GitHubNext::Projections.const_get(:Tools).singleton_class.prepend(QuietChildProbe)

class ZzDiagnoseQuietChildTest < Minitest::Test
  Projections = GitHubNext::Projections
  AWAY = "chdir: RbConfig::CONFIG['bindir']"
  ROUNDS = 25
  STALL = 15
  GIVE_UP = 25

  def test_diagnose_a_quiet_child_holding_stderr
    Process.singleton_class.prepend(SpawnProbe)
    script = "spawn(RbConfig.ruby, '-e', 'sleep 90', #{AWAY}); loop { $stdout.write('x' * 65_536) }"
    program, arguments = Fixtures.ruby(script)
    stalls = []
    times = []
    ROUNDS.times do |round|
      root = Dir.mktmpdir
      probe = QuietChildProbe::PROBE
      probe.merge!(counted: 0, last: Process.clock_gettime(Process::CLOCK_MONOTONIC), stderr: +"", stdout: nil, pid: nil)
      started = Process.clock_gettime(Process::CLOCK_MONOTONIC)
      seen = nil
      watchdog = Thread.new do
        loop do
          sleep 0.5
          now = Process.clock_gettime(Process::CLOCK_MONOTONIC)
          next unless seen.nil? && now - probe[:last] > STALL

          pid = probe[:pid]
          listed = begin; pid && `tasklist /FI "PID eq #{pid}" /NH 2>&1`.include?(pid.to_s); rescue SystemCallError; :unknown; end
          rubies = begin; `tasklist /FI "IMAGENAME eq ruby.exe" /NH 2>&1`.lines.count { |line| line.include?("ruby.exe") }; rescue SystemCallError; -1; end
          seen = "r#{round} at #{(now - started).round(1)}s: #{probe[:counted]} B read, tool #{pid} alive=#{listed}, " \
                 "#{rubies} ruby.exe, stderr=#{probe[:stderr].inspect[0, 300]}"
        end
      end
      outcome = begin
        Timeout.timeout(GIVE_UP) { Fixtures.request(root).run(program, arguments) }
        "no error"
      rescue Projections::ToolOutputTooLargeError
        "too large"
      rescue Timeout::Error
        "timeout"
      rescue => error
        "#{error.class}: #{error.message[0, 200]}"
      ensure
        watchdog.kill
      end
      times << (Process.clock_gettime(Process::CLOCK_MONOTONIC) - started).round(1)
      stalls << "#{seen} -> #{outcome}" if seen || outcome != "too large"
      FileUtils.remove_entry(root, true)
    end
    flunk("DIAG stalls #{stalls.size}/#{ROUNDS}; times #{times.minmax}; #{stalls.first(2).join(" | ")}")
  end
end
