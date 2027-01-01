# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # Which of the constraints in effect constrain a route, as `ActionDispatch::Routing::Mapper::Mapping` splits
        # them: a key naming one of the route's segments is that segment's requirement, a key naming an attribute of the
        # request (`subdomain`, `host`, `format`) is a condition on the request, a constraint object or lambda checks
        # the request, and Rails drops any other key. So a scope's requirement for `:id` reaches only the routes with an
        # `:id` segment.
        class Mapper
          # A path's segment: `:id`, `*path`.
          SEGMENT = /[:*]([A-Za-z_][A-Za-z0-9_]*)/

          # Request attributes a route's conditions can match: the public methods of `ActionDispatch::Request` that
          # Rails keeps as conditions (`Mapping#build_conditions`) and that a routes file might name.
          REQUEST = %w[
            subdomain subdomains domain host hostname host_with_port raw_host_with_port port port_string standard_port
            optional_port server_name server_port protocol scheme ssl? local? xhr? xml_http_request? format formats variant
            accepts accept accept_charset accept_encoding accept_language ip remote_ip method request_method
            request_method_symbol method_symbol get? post? put? patch? delete? head? path path_info fullpath
            original_fullpath script_name url original_url base_url query_string user_agent referer referrer authorization
            content_type content_mime_type media_type content_length content_charset server_software from headers
            request_id uuid
          ].freeze

          # The constraints that apply to a route: every one Rails applies (`constraints`), those it lists (`listed`: its
          # segments' requirements, wherever they're declared, then the request constraints it or its resource
          # declares), and the innermost constrained scope it's declared in that gives it a request constraint (`scope`).
          Applied = Data.define(:constraints, :listed, :scope)

          class << self
            # The constraints that apply to a route at `path` declared in `frame` with its own `declared` constraints.
            def applied(frame, declared, path)
              segments = path.scan(SEGMENT).map(&:first).uniq
              all = latest(frame.constraints + declared)
              # Each segment's requirement in path order, wherever it's declared: moving it between declarations changes
              # nothing, and a block's requirement for a segment the route lacks never reaches it.
              requirements = segments.filter_map do |segment|
                all.find { |constraint| constraint.key == segment && role(constraint, segments) == :segment }&.text
              end
              # The request constraints in effect, all of them or only those it or its resource declares: one a block
              # overrides is no longer its own.
              request = lambda do |own|
                all.select { |constraint| (!own || constraint.own) && role(constraint, segments) == :request }.map(&:text)
              end
              Applied.new(constraints: requirements + request.call(false), listed: requirements + request.call(true),
                          scope: request_scope(frame.scope, segments))
            end

            private

            # A block's request constraints are its scope's; a block with none for this route isn't its scope, so
            # constraining the block's other segments, or moving the route out of it, leaves the route as it was.
            def request_scope(scope, segments)
              scope = scope.parent while scope && scope.constraints.none? { |constraint| role(constraint, segments) == :request }
              scope
            end

            # A constraint's role for a route with `segments`: `:segment`, the requirement of one of its segments;
            # `:request`, a condition on the request or a constraint object that checks it; or `:unused`, which Rails
            # drops for it.
            def role(constraint, segments)
              key = constraint.key
              # A segment the path names, `:format` included, before any request attribute of the same name.
              if key.nil? then :request
              elsif segments.include?(key) then :segment
              # Rails keeps a `controller` requirement for every route; `format` is the request's, whether its optional
              # `(.:format)` suffix or its `Accept` header gives it.
              elsif key == "controller" || key == "format" || REQUEST.include?(key) then :request
              else :unused
              end
            end

            # The last entry for each key, at its place, and every unkeyed one: a later declaration overrides an earlier
            # one, as Rails merges them. One pass from the end keeps it linear in the constraints.
            def latest(constraints)
              seen = {}
              constraints.reverse_each.select do |constraint|
                key = constraint.key
                next true if key.nil?
                next false if seen.key?(key)

                seen[key] = true
              end.reverse
            end
          end
        end
      end
    end
  end
end
