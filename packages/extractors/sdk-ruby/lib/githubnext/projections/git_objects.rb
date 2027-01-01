# frozen_string_literal: true

module GitHubNext
  module Projections
    # The examined revision read from Git's object store, with nothing on disk (`repository.mode` `git-objects`): its
    # tree listed with `git ls-tree` and its blobs read, on demand, with one `git cat-file --batch`, as the Rust SDK
    # reads them.
    class GitObjects
      # The tree entries that are files: regular files, executables and symbolic links. A submodule's gitlink, or any
      # other special entry, isn't one.
      FILE_MODES = %w[100644 100755 120000].freeze
      # A symbolic link's mode: listed, as Git lists it, but never read.
      SYMLINK = "120000"
      # The fewest hexadecimal digits a full Git object ID has (SHA-1's; SHA-256's has more).
      OBJECT_ID_DIGITS = 40
      # How much of a blob too large to read is dropped at a time.
      SKIP_CHUNK_BYTES = 64 * 1024
      # The characters Windows doesn't allow in a file's name; with a trailing dot or space and the reserved device
      # names, the runner skips such paths there, and so does reading a Git tree.
      WINDOWS_FORBIDDEN = /[<>:"|?*\\\x00-\x1f]/
      WINDOWS_RESERVED = /\A(?:CON|PRN|AUX|NUL|(?:COM|LPT)[1-9\u00b9\u00b2\u00b3])\z/

      attr_reader :directory, :tree

      def initialize(directory, tree)
        raise RequestError, "repository.git.tree must be a Git object ID" unless tree.is_a?(String) &&
                                                                                tree.match?(/\A\h{#{OBJECT_ID_DIGITS},}\z/o)
        raise RequestError, "A git-objects request names no repository.git.directory" unless directory.is_a?(String) &&
                                                                                           !directory.empty?

        @directory = directory
        @tree = tree
        @entries = listed
        # Held across a whole read, so reads from several threads never interleave on the one stream.
        @lock = Mutex.new
        @batch = nil
      end

      # The tree's files, repository-relative, in byte order.
      def files
        @entries.keys.sort
      end

      # The bytes of the regular file `relative` (repository-relative), at most `max_bytes`; a symbolic link is
      # refused, as reads never follow one.
      def read(relative, max_bytes)
        mode, blob = @entries.fetch(relative) { raise IOError, "Cannot open extractor input #{relative}" }
        raise IOError, "Not a regular file: #{relative}" if mode == SYMLINK

        @lock.synchronize { blob(blob, max_bytes) }
      rescue IOError => error
        raise if error.message.start_with?("Cannot open", "Not a regular")

        raise IOError, "Cannot read extractor input #{relative}: #{error.message}"
      end

      # Whether the repository-relative `relative` is a symbolic link of the tree.
      def link?(relative)
        @entries[relative]&.first == SYMLINK
      end

      # Ends the `git cat-file --batch` it keeps running, if any.
      def close
        @lock.synchronize do
          next unless @batch

          input, output, thread, start = @batch
          # Git ended on its own, or this reader ends it by closing its input.
          ended = !thread.alive?
          [input, output].each { |io| io.close unless io.closed? }
          status = thread.value
          ended ? start.ended(status) : start.stopped
          @batch = nil
        end
      end

      # Why the SDK starts Git, as the record of the programs started says it (`Projections.started`).
      GIT_PURPOSE = "Reading the revision with Git"
      # The variable a Projections bridge sets to the absolute path of the Git it found outside the examined repository,
      # and its value when it found none.
      GIT_VARIABLE = "PROJECTIONS_GIT"
      NO_GIT = "-"
      # What reading the revision fails with when the bridge found no Git.
      GIT_NEEDED = "git is needed on PATH, outside the repository: install Git"

      # The Git to start: the one `PROJECTIONS_GIT` names when it is set, as a bridge sets it for a built-in, so no lookup
      # by name (Windows' searches the working directory first) chooses it; else `git` on `PATH`. When it is `-`, the
      # bridge found no Git outside the repository, and this raises `IOError` rather than run one by name.
      def self.program
        named = ENV.fetch(GIT_VARIABLE, nil)
        raise IOError, GIT_NEEDED if named == NO_GIT

        named.nil? || named.empty? ? "git" : named
      end

      # Git's command line and environment, configured as the runner configures it: no system or global configuration,
      # hooks, pager, filesystem monitor, replacement objects, optional locks, prompts or fetching of missing objects.
      def self.git(directory, *arguments)
        environment = {
          "GIT_CONFIG_NOSYSTEM" => "1",
          "GIT_CONFIG_GLOBAL" => File::NULL,
          "GIT_NO_REPLACE_OBJECTS" => "1",
          "GIT_OPTIONAL_LOCKS" => "0",
          "GIT_TERMINAL_PROMPT" => "0",
          "GIT_NO_LAZY_FETCH" => "1"
        }
        [environment, program, "--git-dir", directory, "--no-pager", "-c", "core.fsmonitor=false", "-c",
         "core.hooksPath=#{File::NULL}", *arguments]
      end

      # Whether Windows can't create the file `name`: a character it doesn't allow, a trailing dot or space, or a
      # reserved device name in one of its segments.
      def self.unwritable_on_windows?(name)
        name.split("/").any? do |segment|
          stem = segment.split(".").first.to_s.rstrip.upcase
          segment.match?(WINDOWS_FORBIDDEN) || segment.end_with?(".", " ") || stem.match?(WINDOWS_RESERVED)
        end
      end

      private

      # Each file of the tree, by its repository-relative path: its mode and blob.
      def listed
        begin
          output, error, status = Launch.capture3(*GitObjects.git(@directory, "ls-tree", "-r", "-z", "--full-tree", @tree),
                                                  purpose: GIT_PURPOSE, stdin_data: "", binmode: true)
        rescue SystemCallError
          raise RequestError, "Could not start git, which reading the revision needs"
        rescue IOError => error
          raise RequestError, error.message
        end
        unless status.success?
          # What Git wrote is the run's log, never the failure the extractor reports.
          $stderr.write(error)
          raise RequestError, "git exited with exit code #{status.exitstatus}"
        end
        listing = output.force_encoding(Encoding::UTF_8)
        raise RequestError, "Git tree paths are not UTF-8" unless listing.valid_encoding?

        listing.split("\0").each_with_object({}) do |line, entries|
          record, separator, name = line.partition("\t")
          mode, kind, blob = record.split
          raise RequestError, "Invalid Git tree entry" if separator.empty? || blob.nil?
          next if kind != "blob" || !FILE_MODES.include?(mode)
          next if Gem.win_platform? && GitObjects.unwritable_on_windows?(name)

          entries[name] = [mode, blob]
        end
      end

      # The blob `blob`, from the `git cat-file --batch` this reader keeps running.
      def blob(blob, max_bytes)
        input, output, = started
        input.write("#{blob}\n")
        input.flush
        header = output.gets.to_s.split
        unless header.length == 3 && header[0] == blob && header[1] == "blob"
          raise IOError, "Git object #{blob} is missing from the tree #{@tree}"
        end

        size = Integer(header[2])
        if size > max_bytes
          # Consumed, so the next read stays in step.
          skip(output, size + 1)
          raise IOError, "exceeds #{max_bytes} bytes"
        end
        data = output.read(size + 1)
        raise IOError, "Truncated Git object #{blob}" unless data&.bytesize == size + 1 && data.end_with?("\n")

        data.byteslice(0, size)
      end

      def skip(output, count)
        while count.positive?
          chunk = output.read([count, SKIP_CHUNK_BYTES].min)
          break if chunk.nil?

          count -= chunk.bytesize
        end
      end

      # The `git cat-file --batch` that reads blob IDs from its standard input, started when first needed.
      def started
        @batch ||= begin
          input, output, thread, start = Launch.popen2(*GitObjects.git(@directory, "cat-file", "--batch"),
                                                       purpose: GIT_PURPOSE, err: File::NULL)
          [input, output].each(&:binmode)
          [input, output, thread, start]
        rescue SystemCallError
          raise IOError, "Could not start git, which reading the revision needs"
        end
      end
    end
  end
end
