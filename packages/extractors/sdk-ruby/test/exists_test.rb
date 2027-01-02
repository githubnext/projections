# frozen_string_literal: true

require_relative "test_helper"

# `Request#exists?` and `Request#subject_found`, the Rust SDK's `Context::exists` and `Context::subject_found`: a path
# read lexically, which may leave the project but never the repository, never through a link, and the anchor an
# extractor checked with it, recorded as the SDK's own checks record theirs.
class ExistsTest < Minitest::Test
  Projections = GitHubNext::Projections

  def setup
    @root = Dir.mktmpdir
    FileUtils.mkdir_p(File.join(@root, "web/config"))
    File.binwrite(File.join(@root, "web/config/routes.rb"), "routes\n")
    FileUtils.mkdir_p(File.join(@root, "shared/config"))
    File.binwrite(File.join(@root, "shared/config/routes.rb"), "shared\n")
    @outside = Dir.mktmpdir
    FileUtils.mkdir_p(File.join(@outside, "config"))
    File.binwrite(File.join(@outside, "config/routes.rb"), "s3cr3t\n")
  end

  def teardown
    FileUtils.remove_entry(@root)
    FileUtils.remove_entry(@outside)
  end

  def request(**repository)
    Fixtures.request(@root, repository: {"project" => "web", **repository})
  end

  # A request for the revision in `@root` as Git objects, its tree written from the files there.
  def git_objects
    environment = {"GIT_CONFIG_NOSYSTEM" => "1", "GIT_CONFIG_GLOBAL" => File::NULL}
    _, status = Open3.capture2(environment, "git", "-C", @root, "init", "-q")
    assert status.success?
    Open3.capture2(environment, "git", "-C", @root, "add", "-A")
    tree, = Open3.capture2(environment, "git", "-C", @root, "write-tree")
    Fixtures.request(nil, repository: {"mode" => "git-objects", "root" => nil, "project" => "web",
                                       "git" => {"directory" => File.join(@root, ".git"), "tree" => tree.strip}})
  end

  # What `request` reports of its subject once the extractor answers no items.
  def subject(request)
    request.finish({"entities" => [], "relationships" => []}).to_h.slice("presence", "missingInputs")
  end

  def test_a_path_is_read_lexically_out_of_the_project_but_never_out_of_the_repository
    nested = request
    ["config/routes.rb", "./config/./routes.rb", "config//routes.rb", "x/../config/routes.rb", "config", "config/", ".", "",
     "../shared/config/routes.rb", "../shared", "../web/config/routes.rb"].each do |path|
      assert nested.exists?(path), path
    end
    refute nested.exists?("config/gone.rb")
    refute nested.exists?("../shared/config/gone.rb")
    refute nested.exists?("../config")
    ["../../outside", "/etc/passwd", "../../#{File.basename(@outside)}/config/routes.rb"].each do |path|
      error = assert_raises(Projections::ExtractorInputError, path) { nested.exists?(path) }
      assert_equal "Path must stay within the repository: #{path}", error.message
    end
  end

  def test_within_a_declared_scope_a_path_outside_it_is_an_error_not_absence
    scoped = request("scope" => %w[web shared/config])
    assert scoped.exists?("../shared/config/routes.rb")
    refute scoped.exists?("../shared/config/gone.rb")
    error = assert_raises(Projections::ExtractorInputError) { request("scope" => ["web"]).exists?("../shared/config/routes.rb") }
    assert_equal "The extractor read shared/config/routes.rb, outside its declared scope (web); declare it in the definition's " \
                 "scope", error.message
  end

  # A revision may have a file where a later one has a folder (`config` before `config/routes.rb`): a path under it is
  # absent, on disk and in Git objects alike.
  def test_a_path_under_a_file_is_absent
    File.binwrite(File.join(@root, "shared/notes"), "notes\n")
    nested = request
    refute nested.exists?("config/routes.rb/more")
    refute nested.exists?("../shared/notes/config/routes.rb")
    objects = git_objects
    refute objects.exists?("config/routes.rb/more")
    refute objects.exists?("../shared/notes/config/routes.rb")
  end

  # Within an expanded scope, a path only a glob the definition declares holds is absent at a revision whose files
  # lack it (a comparison's base before the file was added), as the Rust SDK's `subject_exists` finds it.
  # A name the file system can't hold, such as `**/config/routes.rb` on Windows, where `*` isn't allowed: no file has it.
  def test_a_name_the_file_system_refuses_is_absent
    require "minitest/mock"
    refuse = ->(path) { path.include?("*") ? raise(Errno::EINVAL, path) : File::Stat.new(path) }

    File.stub(:lstat, refuse) { refute request.exists?("**/config/routes.rb") }
  end

  def test_a_path_only_a_declared_glob_holds_is_absent
    declared = request("scope" => [".projections-scope-matches-nothing"], "declaredScope" => ["**/config/routes.rb"])
    refute declared.exists?("../shared/config/routes.rb")
    refute declared.exists?("config/routes.rb")
    error = assert_raises(Projections::ExtractorInputError) { declared.exists?("../shared/config/gone.yml") }
    assert_match(/outside its declared scope/, error.message)
    # Reads stay within the expanded scope.
    assert_raises(Projections::ExtractorInputError) { declared.read_text("config/routes.rb") }
  end

  # Reading a file indexes the revision's files alone; the folders holding them are indexed when `exists?` first looks
  # for one.
  def test_a_read_indexes_no_folders
    nested = request
    assert_equal "routes\n", nested.read_text("config/routes.rb")
    refute nested.instance_variable_defined?(:@revision_folders)
    assert nested.exists?("config/routes.rb")
    refute nested.instance_variable_defined?(:@revision_folders)
    assert nested.exists?("config")
    assert nested.instance_variable_defined?(:@revision_folders)
  end

  def test_a_link_at_any_component_is_never_followed
    skip "creating a symbolic link needs a privilege on Windows" if Gem.win_platform?
    # A link out of the checkout, beside the project, and one to a file in it.
    File.symlink(@outside, File.join(@root, "linked"))
    File.symlink(File.join(@root, "web/config/routes.rb"), File.join(@root, "web/config/alias.rb"))
    nested = request
    {"../linked/config/routes.rb" => "linked/config/routes.rb", "../linked" => "linked",
     "config/alias.rb" => "web/config/alias.rb"}.each do |path, normalized|
      error = assert_raises(Projections::ExtractorInputError, path) { nested.exists?(path) }
      assert_equal "Extractor input may not traverse symlinks: #{normalized}", error.message
      assert_equal path, error.path
      assert_raises(Projections::ExtractorInputError, path) { nested.read_text(path) }
    end
  end

  def test_a_link_in_git_objects_is_never_followed
    skip "creating a symbolic link needs a privilege on Windows" if Gem.win_platform?
    File.symlink("shared", File.join(@root, "linked"))
    File.symlink("routes.rb", File.join(@root, "web/config/alias.rb"))
    objects = git_objects
    assert objects.exists?("../shared/config/routes.rb")
    {"../linked/config/routes.rb" => "linked/config/routes.rb", "../linked" => "linked",
     "config/alias.rb" => "web/config/alias.rb"}.each do |path, normalized|
      error = assert_raises(Projections::ExtractorInputError, path) { objects.exists?(path) }
      assert_equal "Extractor input may not traverse symlinks: #{normalized}", error.message
    end
  end

  def test_an_anchor_found_by_the_extractor_is_recorded_as_given
    absent = request
    absent.subject_found("./../shared/./gone.rb/", absent.exists?("../shared/./gone.rb"))
    assert_equal({"presence" => "absent", "missingInputs" => ["../shared/./gone.rb"]}, subject(absent))

    present = request
    present.subject_found("../shared/config/routes.rb", present.exists?("../shared/config/routes.rb"))
    present.subject_found("config/gone.rb", present.exists?("config/gone.rb"))
    assert_equal({"presence" => "present"}, subject(present))

    assert_raises(TypeError) { request.subject_found(3, true) }
    assert_raises(TypeError) { request.subject_found("config/routes.rb", nil) }
  end

  def test_an_anchor_beside_the_project_is_checked_against_the_declared_scope_where_it_leads
    scoped = request("scope" => %w[web shared/config])
    assert scoped.subject_exists?("../shared/config/routes.rb")
    # One rooted once its leading `./` is dropped is refused.
    assert_raises(ArgumentError) { scoped.subject_exists?(".//config/routes.rb") }
    # So is one with a NUL, even in a step a `..` drops.
    assert_raises(ArgumentError) { scoped.subject_exists?("bad\0/../config/routes.rb") }
    # Alternatives are resolved as a single glob anchor is.
    assert scoped.subject_matches_any?([".//config/*.rb"])
    error = assert_raises(ArgumentError) { request("scope" => ["web"]).subject_exists?("../shared/config/routes.rb") }
    assert_equal 'The anchor "shared/config/routes.rb" is outside the declared scope (web); declare it in the ' \
                 "definition's scope", error.message
    assert_equal({"presence" => "present"}, subject(scoped))
  end

  def test_an_anchor_is_never_found_through_a_link
    skip "creating a symbolic link needs a privilege on Windows" if Gem.win_platform?
    File.symlink(File.join(@root, "shared"), File.join(@root, "linked"))
    nested = request
    error = assert_raises(Projections::ExtractorInputError) { nested.subject_exists?("../linked") }
    assert_equal "Extractor input may not traverse symlinks: linked", error.message
    assert nested.subject_exists?("../shared/config/routes.rb")
  end

  def test_an_anchor_a_missing_build_output_names_is_absent
    nested = request("buildOutputs" => ["shared/schema.json"])
    refute nested.subject_exists?("../shared/schema.json")
    assert nested.subject_exists?("../shared/config/routes.rb")
  end

  def test_a_dot_dot_never_drops_a_drive_on_windows
    nested = request
    if Gem.win_platform?
      assert_raises(ArgumentError) { nested.subject_exists?("C:/../config/routes.rb") }
      assert_raises(ArgumentError) { nested.subject_matches?("C:/../config/*.rb") }
    else
      # Elsewhere a `:` is a character of a name.
      assert nested.subject_exists?("C:/../config/routes.rb")
    end
  end

  def test_a_glob_anchor_is_checked_as_written_before_its_dot_steps_resolve
    nested = request
    assert nested.subject_matches?("x/../config/*.rb")
    {"bad\0/../config/*.rb" => TypeError, "bad\\/../config/*.rb" => ArgumentError,
     "/../config/*.rb" => ArgumentError, "../../*.rb" => ArgumentError}.each do |pattern, refusal|
      assert_raises(refusal, pattern.inspect) { nested.subject_matches?(pattern) }
    end
  end

  def test_a_declared_path_is_read_by_its_text_and_refuses_a_backslash
    nested = request
    assert_equal "../shared/config/routes.rb", nested.declared_path("../shared/./config//routes.rb")
    assert_equal "shared\n", nested.read_text(nested.declared_path("x/../../shared/config/routes.rb"))
    error = assert_raises(ArgumentError) { nested.declared_path("config\\routes.rb") }
    assert_equal "Use / to separate the folders of a declared path, not \\: config\\routes.rb", error.message
    assert_raises(Projections::ExtractorInputError) { nested.declared_path("../../outside") }
    assert_raises(ArgumentError) { nested.declared_path(nil) }
  end

  def test_a_listed_file_with_a_backslash_in_its_name_is_still_read_and_found
    skip "Windows separates folders with a \\" if Gem.win_platform?
    File.binwrite(File.join(@root, "web/config\\routes.rb"), "listed\n")
    nested = request
    assert_equal "listed\n", nested.read_text("config\\routes.rb")
    assert nested.exists?("config\\routes.rb")
    assert_raises(ArgumentError) { nested.subject_exists?("config\\routes.rb") }
  end
end
