# frozen_string_literal: true

require "fileutils"
require "json"

# rails-schema's differential corpus (tests/fixtures/corpus in the rails-schema crate), packed as JSON Lines: each
# line of `repositories.jsonl` a repository, its name and its files, and each line of `cases.jsonl` a case, its
# repository and inputs, and the Rust reader's capture, the extraction or the failure it wrote and its log, byte for
# byte. A case reads a packed repository (`repository`) or one of the crate's fixture directories beside the corpus
# (`directory`), which other tests read too.
module Corpus
  # The rails-schema crate's fixtures, and the corpus in them.
  FIXTURES = File.expand_path("../../../rails-schema/tests/fixtures", __dir__)
  DIRECTORY = File.join(FIXTURES, "corpus")
  REPOSITORIES = File.join(DIRECTORY, "repositories.jsonl")
  CASES = File.join(DIRECTORY, "cases.jsonl")

  # A case's fields, in the order a line writes them.
  CASE_FIELDS = %w[name repository directory inputs extraction failure diagnostics].freeze

  module_function

  # Each line of the JSON Lines file `path`, parsed.
  def lines(path)
    File.read(path, encoding: Encoding::UTF_8).each_line.map { |line| JSON.parse(line) }
  end

  # The packed repositories, by name.
  def repositories
    lines(REPOSITORIES).to_h { |repository| [repository["name"], repository["files"]] }
  end

  # The cases, in order.
  def cases
    lines(CASES)
  end

  # The bytes a packed file holds: its `text`, or its `base64` for bytes that aren't UTF-8.
  def bytes(file)
    file.key?("base64") ? file["base64"].unpack1("m0") : file["text"].b
  end

  # A packed file of `bytes` at `path`.
  def packed(path, bytes)
    text = bytes.dup.force_encoding(Encoding::UTF_8)
    text.valid_encoding? ? {"path" => path, "text" => text} : {"path" => path, "base64" => [bytes].pack("m0")}
  end

  # Writes the packed repository `files` into the directory `root`, byte for byte.
  def materialize(files, root)
    files.each do |file|
      path = File.join(root, file["path"])
      FileUtils.mkdir_p(File.dirname(path))
      File.binwrite(path, bytes(file))
    end
  end

  # `value` as one line of JSON Lines.
  def line(value)
    "#{JSON.generate(value)}\n"
  end

  # Writes `cases` to the cases file, each line's fields in `CASE_FIELDS` order.
  def write_cases(cases)
    File.binwrite(CASES, cases.map { |entry| line(CASE_FIELDS.filter_map { |field| [field, entry[field]] if entry.key?(field) }.to_h) }.join)
  end

  # Writes `repositories` (name to files) to the repositories file, by name, each one's files by path.
  def write_repositories(repositories)
    text = repositories.keys.sort.map do |name|
      line({"name" => name, "files" => repositories[name].sort_by { |file| file["path"] }})
    end
    File.binwrite(REPOSITORIES, text.join)
  end
end
