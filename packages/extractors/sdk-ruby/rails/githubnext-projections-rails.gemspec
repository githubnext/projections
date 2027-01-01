# frozen_string_literal: true

require_relative "../lib/githubnext/projections/version"

# The Rails built-ins' library (rails-schema's and rails-routes'), on the Ruby extractor SDK, released with Projections at
# its version.
Gem::Specification.new do |gem|
  gem.name = "githubnext-projections-rails"
  gem.version = GitHubNext::Projections::VERSION
  gem.summary = "The Rails built-ins of Projections, as a library to compose your own conventions on"
  gem.description = "rails-schema's reader of db/schema.rb and db/structure.sql, and rails-routes' evaluator of " \
                    "config/routes.rb, as public stages of the Projections extractor SDK, with Ruby's standard library " \
                    "and Prism alone."
  gem.authors = ["GitHub Next"]
  gem.homepage = "https://github.com/githubnext/projections/tree/main/packages/extractors/sdk-ruby/rails"
  gem.license = "MIT"
  gem.required_ruby_version = ">= 3.3"
  gem.files = Dir["lib/**/*.rb", "README.md"].sort
  gem.require_paths = ["lib"]
  gem.add_dependency "githubnext-projections", GitHubNext::Projections::VERSION
  # Ruby's own parser, which Ruby ships with every install from 3.3: schema.rb and routes.rb are read with it, never run.
  gem.add_dependency "prism", ">= 0.19"
  gem.metadata = {
    "source_code_uri" => "https://github.com/githubnext/projections/tree/main/packages/extractors/sdk-ruby/rails",
    "changelog_uri" => "https://github.com/githubnext/projections/blob/main/CHANGELOG.md",
    "rubygems_mfa_required" => "true"
  }
end
