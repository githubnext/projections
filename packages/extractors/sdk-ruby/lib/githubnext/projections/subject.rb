# frozen_string_literal: true

module GitHubNext
  module Projections
    # What the extractor found of its subject: `Request#subject_exists?` and `Request#subject_matches?` record each
    # anchor they check, and `Request#finish` reports it as the extraction's `presence` and `missingInputs`, as every
    # SDK does.
    class Subject
      def initialize(project, repository)
        @project = project
        @repository = repository
        @checked = false
        @found = false
        @missing = {}
      end

      # `anchor` without a leading `./` or a trailing `/`; "" for the project itself, which only a path anchor may name.
      # One that holds a `\` is refused, as every declared path is (`Paths.declared`), and so is one that starts at a
      # root; its `..` steps may leave the project, never the repository (`anchor_path`).
      def anchor_name(anchor, glob: false)
        invalid = Messages.say(:anchor_invalid, anchor: Messages.quoted(anchor))
        raise TypeError, invalid unless anchor.is_a?(String)

        Paths.declared(anchor)
        raise TypeError, invalid if anchor.strip.empty?
        raise ArgumentError, outside_project(anchor) if anchor.start_with?("/")

        name = anchor.dup
        name = name.delete_prefix("./") while name.start_with?("./")
        name = Paths.without_trailing_slashes(name)
        return name unless ["", "."].include?(name)
        raise TypeError, invalid if glob

        ""
      end

      # The glob anchor `pattern` as the extraction names it (`anchor_name`), with its `.` and `..` steps resolved by
      # their text (`Paths.glob_pattern`): an error when it climbs above the repository, or resolves to nothing. It is
      # checked as written first, so a step a `..` drops (`bad\0/../*.rb`) can't hide a `\` or a NUL.
      def glob_anchor(pattern)
        name = anchor_name(pattern, glob: true)
        raise TypeError, Messages.say(:anchor_invalid, anchor: Messages.quoted(pattern)) if pattern.include?("\0")
        return name unless Paths.dot_steps?(pattern)

        resolved = Paths.glob_pattern(pattern)
        anchor_path(pattern, resolved)
        raise TypeError, Messages.say(:anchor_invalid, anchor: Messages.quoted(pattern)) if resolved.empty?

        resolved
      end

      # The anchor `name`, as `anchor` gave it, as a repository-relative path, read by its text: `.` steps drop and each
      # `..` climbs one folder, out of the project if it must; one that climbs above the repository, is rooted once its
      # leading `./` is dropped (`.//a`), or holds a NUL, is an error. So, on Windows, is one whose `..` drops a step with a
      # `:` (`C:/../a`): a drive or a stream, which resolving it would hide.
      def anchor_path(anchor, name)
        raise ArgumentError, outside_project(anchor) if name.start_with?("/") || name.include?("\0")

        "#{@project}/#{name}".split("/").each_with_object([]) do |step, steps|
          next if ["", "."].include?(step)

          if step != ".."
            steps << step
          elsif steps.empty? || (Gem.win_platform? && steps.last.include?(":"))
            raise ArgumentError, outside_project(anchor)
          else
            steps.pop
          end
        end.join("/")
      end

      # Fails when the anchor `name`, as `anchor` gave it, is outside a declared scope: the revision's files there aren't
      # listed, so its absence would say nothing.
      def require_in_scope(anchor, name, glob: false)
        outside = outside_scope(anchor, name, glob:)
        raise ArgumentError, outside if outside
      end

      # Why the anchor `name`, as `anchor` gave it, is outside a declared scope, or nil when it isn't. It is in the scope
      # when `scope` or `declaredScope` holds it, the latter matched as the runner matches its globs, so an anchor a glob
      # declares is absent at a revision that lacks it. A pattern with a wildcard is matched within the listed scope
      # instead: the scope can't tell a pattern whose files the revision lacks from one outside it.
      def outside_scope(anchor, name, glob: false)
        scope = @repository["scope"]
        return nil if name.empty? || scope.nil? || (glob && name.match?(/[*?]/))

        path = anchor_path(anchor, name)
        return nil if scope.any? { |entry| path == entry || path.start_with?("#{entry}/") }

        declared = @repository["declaredScope"]
        return nil if declared && ScopeGlob.within_declared?(declared, path)

        Messages.say(:anchor_outside_scope, anchor: Messages.quoted(path), scope: (declared || scope).join(", "))
      end

      # Records that the anchor `name` was checked, and whether it exists.
      def record(name, exists)
        @checked = true
        @found ||= exists
        @missing[name] = true unless exists
      end

      # `document`, a normalized extraction, with what the subject says of it: the anchors it lacks are missing inputs
      # when the subject is absent (once one exists, those checked beside it aren't, unless the extractor reports it
      # absent itself), and its `presence` unless the extractor gave one.
      def apply(document)
        add_missing(document) if !@missing.empty? && (!@found || document["presence"] == "absent")
        return document if !@checked || document.key?("presence")

        if !@found && (!document["entities"].empty? || !document["relationships"].empty?)
          raise ArgumentError, Messages.say(:subject_absent_with_items, missing: @missing.keys.sort.join(", "))
        end

        document["presence"] = @found ? "present" : "absent"
        document
      end

      # `pattern` as a regular expression, in the Rust SDK's glob grammar: `*` within a folder, `**` across them,
      # `**/` any folders, `?` one character.
      def self.glob(pattern)
        source = +"\\A"
        index = 0
        while index < pattern.length
          character = pattern[index]
          if character == "*" && pattern[index + 1] == "*"
            index += 1
            if pattern[index + 1] == "/"
              index += 1
              source << "(?:.*/)?"
            else
              source << ".*"
            end
          elsif character == "*"
            source << "[^/]*"
          elsif character == "?"
            source << "[^/]"
          else
            source << Regexp.escape(character)
          end
          index += 1
        end
        # `.` matches a line feed too, as a file's name may hold one.
        Regexp.new("#{source}\\z", Regexp::MULTILINE)
      end

      private

      # The shared words for an anchor that leaves the repository or starts at a root.
      def outside_project(anchor)
        Messages.say(:anchor_outside_project, anchor: Messages.quoted(anchor))
      end

      # A `missingInputs` that isn't a list of strings is left as given, for the runner to report.
      def add_missing(document)
        given = document["missingInputs"]
        return unless given.nil? || (given.is_a?(Array) && given.all?(String))

        document["missingInputs"] = ((given || []) | @missing.keys).sort
      end
    end
  end
end
