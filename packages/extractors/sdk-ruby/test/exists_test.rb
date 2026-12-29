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
    environment = {"GIT_CONFIG_NOSYSTEM" => "1", "GIT_CONFIG_GLOBAL" => File::NULL}
    _, status = Open3.capture2(environment, "git", "-C", @root, "init", "-q")
    assert status.success?
    Open3.capture2(environment, "git", "-C", @root, "add", "-A")
    tree, = Open3.capture2(environment, "git", "-C", @root, "write-tree")
    objects = Fixtures.request(nil, repository: {"mode" => "git-objects", "root" => nil, "project" => "web",
                                                 "git" => {"directory" => File.join(@root, ".git"), "tree" => tree.strip}})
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
end
