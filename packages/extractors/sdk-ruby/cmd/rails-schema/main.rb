# frozen_string_literal: true

# The `rails-schema` built-in: `GitHubNext::Projections::Rails::Schema`'s default composition, run as an extractor. A
# team's own extractor composes its conventions on top of the same `defaults`.

require "githubnext/projections/rails"

GitHubNext::Projections::Rails::Schema.run
