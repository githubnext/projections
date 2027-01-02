# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # A route: its HTTP `verbs` (`ANY` for `via: :all` and mounts), its `path` without its format suffix and its
        # `pattern` as Rails prints it (with `(.:format)` when it has one), its `controller` and `action` or its
        # `endpoint` (`redirect("/new")`, a Rack application, a mounted engine, as written), its `name`, its
        # `constraints` (every constraint Rails applies to it, from its scopes, its resource and its own options:
        # those whose key is one of its path's segments or an attribute of the request, and constraint objects) and
        # the `listed_constraints` it lists (its segments' requirements, wherever they're declared, then the request
        # constraints it or its resource declares), its `defaults` and `conditions`, whether it is a `mount`, the file
        # (`source`) and `line` it is declared at, and the innermost constrained `Scope` it's declared in that gives it
        # a request constraint (`scope`, or nil).
        Route = Data.define(
          :verbs, :path, :pattern, :controller, :action, :endpoint, :name, :constraints, :listed_constraints, :defaults,
          :conditions, :mount, :source, :line, :scope
        )

        # A `scope`, `namespace`, `controller` or `constraints` block that gives every route inside it constraints,
        # recorded once rather than as a change of each route: its place among the application's constrained scopes
        # (`index`, in the order they're declared), its `path`, what tells a `constraints` block from other constrained
        # blocks at its path (`identity`: the keys it constrains, or a constraint object as written up to its
        # arguments; nil for another block, which its path identifies), the `constraints` it adds to those of the scope
        # it is in (`parent`), and the file (`source`) and `line` it is declared at.
        Scope = Data.define(:index, :path, :identity, :constraints, :parent, :source, :line)

        # A declaration whose routes aren't expanded: its `text`, why (`reason`), the file (`source`) and `line` it is
        # declared at, and the conditions it is declared under.
        Unresolved = Data.define(:text, :reason, :source, :line, :conditions)

        # A requirement or condition as written (`id: /\d+/`, its `text`), with the `key` it constrains (nil for a
        # constraint object or lambda, which constrains the whole request), whether its value is a regular expression
        # literal (`regexp`, which a nested resource's parameter takes over), and whether the route or its resource
        # declares it (`own`) rather than a block, whose constraints are its scope's.
        Constraint = Data.define(:key, :text, :regexp, :own)

        # What one routes file evaluates to: its routes, unresolved declarations and constrained scopes.
        Evaluated = Data.define(:routes, :unresolved, :scopes)

        # One application's routes file, as the files stage reads it: the application's `root` directory (`""` or
        # ending in `/`), the file's `path` and `source`, whether the application is API-only (`api_only`) and its
        # `inflections`.
        RoutesFile = Data.define(:root, :path, :source, :api_only, :inflections)

        # One application's routes file and how to read the files it draws (`read`: anything that responds to `call`,
        # given a drawn file's path, answering its source or nil when it doesn't exist). That path is in the `routes`
        # folder beside `path`, relative to the same base, not necessarily the repository's root: `draw :admin` in
        # `config/routes.rb` reads `config/routes/admin.rb`, and in `web/config/routes.rb`,
        # `web/config/routes/admin.rb`. The built-in's paths are relative to the project, as `Request#read_text` reads
        # them.
        Application = Data.define(:root, :path, :source, :api_only, :inflections, :read)
      end
    end
  end
end
