# frozen_string_literal: true

# The `rails-routes` built-in: `GitHubNext::Projections::Rails::Routes`' default composition, run as an extractor. A
# team's own extractor composes its routing helpers on top of the same `defaults`.

require "githubnext/projections/rails"

GitHubNext::Projections::Rails::Routes.run
