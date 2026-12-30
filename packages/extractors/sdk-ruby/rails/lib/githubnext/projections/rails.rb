# frozen_string_literal: true

# The Rails built-ins' library for the Projections extractor SDK (githubnext-projections-rails): `Rails::Schema`, the
# core of `rails-schema`, and the readers it is made of, `Rails::Ruby` (declarative Ruby, read with Prism) and
# `Rails::Inflections` (ActiveSupport's), public so a team composes its own conventions on top.
#
#   require "githubnext/projections/rails"
#
#   GitHubNext::Projections::Rails::Schema.run

require_relative "rails/schema"
