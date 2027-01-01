# frozen_string_literal: true

module GitHubNext
  module Projections
    module Rails
      module Routes
        # The `api/v0` extraction of a route table: one entity per route, mount and unresolved declaration, listed by
        # path, and one per block that constrains the routes inside it, whose constraints are recorded there, not on each
        # route.
        module Build
          # The longest label an unresolved declaration's first line is shown as, in characters, its ellipsis included.
          MAX_LABEL = 80

          module_function

          # An entity's ID: its application's directory, its path, then what tells it from others at that path (a
          # route's verbs, a `constraints` block's keys) after a space, which sorts before any path character, so IDs
          # order routes by path with a resource's own routes before those nested under it.
          def id(kind, app, path, qualifier)
            app = app.empty? ? "" : "#{app}:"
            qualifier.empty? ? "#{kind}:#{app}#{path}" : "#{kind}:#{app}#{path} #{qualifier}"
          end

          # What a route reaches and how it is named and qualified, as one line: `photos#show as photo`,
          # `redirect("/articles")`, `mount Sidekiq::Web as sidekiq_web`.
          def signature(route)
            signature = reached(route)
            signature += " as #{route.name}" if route.name
            signature += " constraints #{route.listed_constraints.join(', ')}" unless route.listed_constraints.empty?
            signature += " defaults #{route.defaults.join(', ')}" unless route.defaults.empty?
            route.conditions.each { |condition| signature += " #{condition}" }
            signature
          end

          # What a route reaches: its mount, its endpoint, or its controller and action.
          def reached(route)
            if route.endpoint && route.mount then "mount #{route.endpoint}"
            elsif route.endpoint then route.endpoint
            elsif route.controller && route.action then "#{route.controller}##{route.action}"
            elsif route.controller then "#{route.controller}#:action"
            else ""
            end
          end

          def evidence(source, line)
            [{"kind" => "rails-routes", "source" => source, "location" => {"line" => line}}]
          end

          # `item` labelled by `parts`, each a format and its text: the text's runs, each in its format, as `labelParts`
          # (or one run as the label's format), and the label their text.
          def label_parts(item, parts)
            runs = []
            parts.each do |format, text|
              next if text.empty?

              if runs.last&.first == format
                runs.last[1] += text
              else
                runs << [format, +text]
              end
            end
            item = item.merge("label" => runs.map(&:last).join).except("labelFormat", "labelParts")
            return item if runs.empty?
            return item.merge("labelFormat" => runs.first.first) if runs.length == 1

            item.merge("labelParts" => runs.map { |format, text| {"text" => text, "format" => format} })
          end

          # Entities for the constrained scopes, routes and unresolved declarations of the application at `app` (its
          # root directory, `""` at the repository root).
          def entities(app, routes, unresolved, scopes)
            seen = Hash.new(0)
            unique = lambda do |identity|
              seen[identity] += 1
              seen[identity] == 1 ? identity : "#{identity} ##{seen[identity]}"
            end
            # Each scope's ID, by its index: its path, and what a `constraints` block constrains, so adding a block
            # renumbers only the blocks identical to it declared after it, and a route added never renumbers them.
            ids = {}
            scopes.map { |scope| scope_entity(app, scope, unique, ids) } +
              routes.map { |route| route_entity(app, route, unique, ids) } +
              unresolved.map { |item| unresolved_entity(app, item, unique) }
          end

          def scope_entity(app, scope, unique, ids)
            identity = unique.call(id("scope", app, scope.path, scope.identity || ""))
            ids[scope.index] = identity
            constraints = scope.constraints.map(&:text)
            {
              "id" => identity, "kind" => "scope", "label" => scope.path, "confidence" => "authoritative",
              "data" => {
                "signature" => "constraints #{constraints.join(', ')}", "path" => scope.path, "constraints" => constraints,
                "scope" => scope.parent && ids.fetch(scope.parent.index)
              },
              "evidence" => evidence(scope.source, scope.line)
            }
          end

          def route_entity(app, route, unique, ids)
            verbs = route.verbs.join("|")
            kind = route.mount ? "mount" : "route"
            identity = unique.call(id(kind, app, route.path, route.mount ? "" : verbs))
            entity = {
              "id" => identity, "kind" => kind, "label" => route.path, "confidence" => "authoritative",
              "data" => {
                "signature" => signature(route), "verbs" => route.verbs, "path" => route.path, "pattern" => route.pattern,
                "controller" => route.controller, "action" => route.action, "endpoint" => route.endpoint,
                "name" => route.name, "constraints" => route.listed_constraints, "defaults" => route.defaults,
                "conditions" => route.conditions, "scope" => route.scope && ids.fetch(route.scope.index)
              },
              "evidence" => evidence(route.source, route.line)
            }
            # A route's label is its verbs in words, then its path in code; a mount's is its path, code as undeclared.
            route.mount ? entity : label_parts(entity, [["text", "#{verbs} "], ["code", route.path]])
          end

          def unresolved_entity(app, item, unique)
            first = Text.trim(item.text.split("\n", 2).first.to_s.chomp("\r"))
            label = first.length > MAX_LABEL ? "#{first[0, MAX_LABEL - 1]}…" : first
            identity = unique.call(id("unresolved", app, "#{item.source}:#{first}", ""))
            signature = item.reason + item.conditions.map { |condition| " (#{condition})" }.join
            {
              "id" => identity, "kind" => "unresolved", "label" => label, "confidence" => "authoritative",
              "data" => {"signature" => signature, "text" => item.text, "reason" => item.reason, "conditions" => item.conditions},
              "evidence" => evidence(item.source, item.line)
            }
          end
        end
      end
    end
  end
end
