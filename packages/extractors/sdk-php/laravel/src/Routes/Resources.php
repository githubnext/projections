<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Laravel\Routes;

use GitHubNext\Projections\Laravel\Unicode;

/**
 * `Route::resource`, `apiResource`, `singleton` and `apiSingleton`, expanded to their actions' routes as Laravel's
 * `ResourceRegistrar` expands them.
 */
final class Resources
{
    private const array RESOURCE = ['index', 'create', 'store', 'show', 'edit', 'update', 'destroy'];
    private const array API_RESOURCE = ['index', 'store', 'show', 'update', 'destroy'];
    private const array SINGLETON = ['show', 'edit', 'update'];
    private const array CREATABLE_SINGLETON = ['create', 'store', 'show', 'edit', 'update', 'destroy'];
    private const array API_SINGLETON = ['show', 'update'];
    private const array CREATABLE_API_SINGLETON = ['store', 'show', 'update', 'destroy'];

    /** The actions a shallow nested resource routes at its own path, not under its parent's. */
    private const array MEMBER_ACTIONS = ['show', 'edit', 'update', 'destroy'];

    private function __construct() {}

    /**
     * The routes `resource` declares under `group`, at `source:line`.
     *
     * @return list<Route>
     */
    public static function expand(Resource $resource, Group $group, string $source, int $line): array
    {
        $name = $resource->name;
        $slash = strrpos($name, '/');
        if ($slash !== false) {
            $group = $group->merge(new Group(prefix: substr($name, 0, $slash)));
            $name = substr($name, $slash + 1);
        }
        $segments = explode('.', $name);
        $last = array_pop($segments);
        $parentPath = array_map(static fn (string $parent): string => "{$parent}/{" . self::wildcard($resource, $parent) . '}', $segments);
        $nested = static fn (string $own): string => implode('/', [...$parentPath, $own]);
        $parameter = self::wildcard($resource, $last);
        $routes = [];
        foreach (self::actions($resource) as $action) {
            [$verbs, $member] = self::routeOf($action, $resource->singleton, $parameter);
            $shallow = $resource->shallow && $segments !== [] && in_array($action, self::MEMBER_ACTIONS, true);
            $base = $shallow ? $last : $nested($last);
            $uri = $member === '' ? $base : "{$base}/{$member}";
            foreach (Constraints::sorted($resource->scoped) as [$scoped, $field]) {
                $uri = str_replace("{{$scoped}}", "{{$scoped}:{$field}}", $uri);
            }
            $route = Route::at($verbs, $uri, Action::controller($resource->controller, $action), $group, $source, $line);
            $route->addName($resource->names->name($shallow ? $last : $name, $action));
            array_push($route->middleware, ...$resource->middleware);
            foreach ($resource->middlewareFor as [$actions, $middleware]) {
                if (in_array($action, $actions, true)) {
                    array_push($route->middleware, ...$middleware);
                }
            }
            array_push($route->withoutMiddleware, ...$resource->withoutMiddleware);
            foreach ($resource->withoutMiddlewareFor as [$actions, $middleware]) {
                if (in_array($action, $actions, true)) {
                    array_push($route->withoutMiddleware, ...$middleware);
                }
            }
            $route->wheres = array_replace($route->wheres, $resource->wheres);
            array_push($route->options, ...$resource->options);
            $routes[] = $route;
        }

        return $routes;
    }

    /**
     * The actions `resource` routes, in Laravel's order.
     *
     * @return list<string>
     */
    private static function actions(Resource $resource): array
    {
        $actions = self::table($resource);
        if ($resource->singleton && $resource->destroyable && !in_array('destroy', $actions, true)) {
            $actions[] = 'destroy';
        }
        if ($resource->only !== null) {
            $actions = array_values(array_filter($actions, static fn (string $action): bool => in_array($action, $resource->only, true)));
        }

        return array_values(array_filter($actions, static fn (string $action): bool => !in_array($action, $resource->except, true)));
    }

    /**
     * The actions a resource of `resource`'s kind has before `only` and `except`.
     *
     * @return list<string>
     */
    private static function table(Resource $resource): array
    {
        if (!$resource->singleton) {
            return $resource->api ? self::API_RESOURCE : self::RESOURCE;
        } elseif ($resource->api) {
            return $resource->creatable ? self::CREATABLE_API_SINGLETON : self::API_SINGLETON;
        }

        return $resource->creatable ? self::CREATABLE_SINGLETON : self::SINGLETON;
    }

    /** A resource's route parameter: its `parameters()` name, else its singular with `-` as `_`. */
    private static function wildcard(Resource $resource, string $name): string
    {
        return str_replace('-', '_', array_key_exists($name, $resource->parameters) ? $resource->parameters[$name] : self::singular($name));
    }

    /**
     * The verbs and the path after the resource's own of an action: `edit` is `GET`/`HEAD` at `{photo}/edit`.
     *
     * @return array{list<string>, string}
     */
    private static function routeOf(string $action, bool $singleton, string $parameter): array
    {
        $member = $singleton ? '' : "{{$parameter}}";
        $get = ['GET', 'HEAD'];

        return match ($action) {
            'index' => [$get, ''],
            'create' => [$get, 'create'],
            'store' => [['POST'], ''],
            'show' => [$get, $member],
            'edit' => [$get, $singleton ? 'edit' : "{$member}/edit"],
            'update' => [['PUT', 'PATCH'], $member],
            default => [['DELETE'], $member],
        };
    }

    /** The singular rules, oldest first: each pattern, matched without case, and its replacement. */
    private const array SINGULARS = [
        ['s$', ''],
        ['(ss)$', '${1}'],
        ['(n)ews$', '${1}ews'],
        ['([ti])a$', '${1}um'],
        ['((a)naly|(b)a|(d)iagno|(p)arenthe|(p)rogno|(s)ynop|(t)he)(sis|ses)$', '${1}sis'],
        ['(^analy)(sis|ses)$', '${1}sis'],
        ['([^f])ves$', '${1}fe'],
        ['(hive)s$', '${1}'],
        ['(tive)s$', '${1}'],
        ['([lr])ves$', '${1}f'],
        ['([^aeiouy]|qu)ies$', '${1}y'],
        ['(s)eries$', '${1}eries'],
        ['(m)ovies$', '${1}ovie'],
        ['(x|ch|ss|sh)es$', '${1}'],
        ['^(m|l)ice$', '${1}ouse'],
        ['(bus)(es)?$', '${1}'],
        ['(o)es$', '${1}'],
        ['(shoe)s$', '${1}'],
        ['(cris|test)(is|es)$', '${1}is'],
        ['^(a)x[ie]s$', '${1}xis'],
        ['(octop|vir)(us|i)$', '${1}us'],
        ['(alias|status)(es)?$', '${1}'],
        ['^(ox)en', '${1}'],
        ['(vert|ind)ices$', '${1}ex'],
        ['(matr)ices$', '${1}ix'],
        ['(quiz)zes$', '${1}'],
        ['(database)s$', '${1}'],
    ];

    /** Words whose plural is irregular: each singular and its plural. */
    private const array IRREGULARS = [['person', 'people'], ['man', 'men'], ['child', 'children'], ['sex', 'sexes'], ['move', 'moves'], ['zombie', 'zombies']];

    /** Words that are their own singular. */
    private const array UNCOUNTABLES = ['equipment', 'information', 'rice', 'money', 'species', 'series', 'fish', 'sheep', 'jeans', 'police'];

    /** `Str::singular($word)`: `photos` is `photo`. */
    private static function singular(string $word): string
    {
        if ($word === '' || self::uncountable($word)) {
            return $word;
        }
        $rules = array_map(static fn (array $rule): array => ["/{$rule[0]}/iuD", $rule[1]], self::SINGULARS);
        foreach (self::IRREGULARS as [$singular, $plural]) {
            $s0 = Unicode::charAt($singular, 0);
            $p0 = Unicode::charAt($plural, 0);
            [$sRest, $pRest] = [substr($singular, strlen($s0)), substr($plural, strlen($p0))];
            if (strcasecmp($s0, $p0) === 0) {
                $rules[] = ['/(' . preg_quote($s0, '/') . ')' . preg_quote($sRest, '/') . '$/iuD', '${1}' . $sRest];
                $rules[] = ['/(' . preg_quote($p0, '/') . ')' . preg_quote($pRest, '/') . '$/iuD', '${1}' . $sRest];
            } else {
                $rules[] = ['/' . preg_quote($singular, '/') . '$/iuD', $singular];
                $rules[] = ['/' . preg_quote($plural, '/') . '$/iuD', $singular];
            }
        }
        foreach (array_reverse($rules) as [$pattern, $replacement]) {
            if (preg_match($pattern, $word) === 1) {
                return (string) preg_replace($pattern, $replacement, $word, 1);
            }
        }

        return $word;
    }

    /** Whether `word` ends with an uncountable word, which starts it or follows a character that isn't a word's. */
    private static function uncountable(string $word): bool
    {
        $lower = Unicode::lower($word);
        foreach (self::UNCOUNTABLES as $candidate) {
            if (!str_ends_with($lower, $candidate)) {
                continue;
            }
            $before = Unicode::chars(substr($lower, 0, strlen($lower) - strlen($candidate)));
            $last = $before === [] ? null : $before[array_key_last($before)];
            if ($last === null || !($last === '_' || Unicode::isAlphanumeric($last))) {
                return true;
            }
        }

        return false;
    }
}
