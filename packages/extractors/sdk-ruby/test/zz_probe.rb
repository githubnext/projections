# frozen_string_literal: true

# TEMPORARY DIAGNOSTIC, not to be merged: loaded with -r by zz_diagnose_quiet_child_test.rb. When a tool's stdout stalls
# for 15 s, writes one PROBE line to stderr: how much was read, the tool and the ruby.exe processes by parent, and what
# the tool wrote to stderr.

module QuietChildProbe
  PROBE = {counted: 0, last: Process.clock_gettime(Process::CLOCK_MONOTONIC), stderr: +"", stdout: nil, pid: nil,
           started: Process.clock_gettime(Process::CLOCK_MONOTONIC), said: false}

  def spawned(*arguments)
    now = Process.clock_gettime(Process::CLOCK_MONOTONIC)
    PROBE.merge!(counted: 0, last: now, started: now, stderr: +"", stdout: nil, pid: nil, said: false)
    super
  end

  def read_bounded(pipe, limit)
    PROBE[:stdout] = pipe
    super
  end

  def read_chunk(pipe)
    chunk = super
    if pipe.equal?(PROBE[:stdout])
      PROBE[:counted] += chunk.bytesize if chunk
      PROBE[:last] = Process.clock_gettime(Process::CLOCK_MONOTONIC)
    elsif chunk && PROBE[:stderr].bytesize < 400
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
Process.singleton_class.prepend(SpawnProbe)

Thread.new do
  probe = QuietChildProbe::PROBE
  loop do
    sleep 0.5
    now = Process.clock_gettime(Process::CLOCK_MONOTONIC)
    next if probe[:said] || probe[:stdout].nil? || now - probe[:last] < 15

    probe[:said] = true
    processes = begin
      script = "Get-CimInstance Win32_Process -Filter \"Name='ruby.exe'\" | ForEach-Object { \"$($_.ProcessId)<$($_.ParentProcessId)\" }"
      IO.popen(["powershell", "-NoProfile", "-Command", script], err: File::NULL, &:read).split.join(",")
    rescue SystemCallError
      "unknown"
    end
    $stderr.puts "PROBE at #{(now - probe[:started]).round(1)}s: #{probe[:counted]} B read, tool #{probe[:pid]}, " \
                 "ruby.exe pid<parent #{processes}, self #{Process.pid}, stderr=#{probe[:stderr].inspect[0, 200]}"
  end
end
