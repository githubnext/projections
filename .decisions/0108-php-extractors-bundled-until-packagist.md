---
id: '0108'
title: "Interim: the CLI bundles the PHP extractors, in PHP, until they publish to Packagist"
status: accepted
date: 2026-12-28
kind: decision
supersedes: []
superseded_by: []
keywords:
  - interim
  - exception
  - bundled
  - bundle
  - PHP
  - Packagist
  - Composer
  - php-public-api
  - laravel-schema
  - laravel-routes
  - githubnext/projections-php-api
  - githubnext/projections-laravel
  - GitHubNext\Projections\PhpApi
  - GitHubNext\Projections\Laravel
  - program
  - bridge
  - Rust crate
  - machine PHP
  - php -n
  - linkFree
  - link-free copy
paths:
  - "packages/extractors/php-runtime/**"
  - "packages/extractors/php-public-api/**"
  - "packages/extractors/php-api/**"
  - "packages/extractors/sdk-php/cmd/**"
  - "packages/extractors/sdk-php/php-api/**"
  - "packages/extractors/laravel-schema/**"
  - "packages/extractors/laravel-routes/**"
  - "packages/extractors/sdk-php/laravel/**"
  - "packages/cli/build.rs"
links:
  - ".decisions/0030-bundled-extractors.md"
  - ".decisions/0018-integrations-as-extractors.md"
  - ".decisions/0061-python-extractors-bundled-until-pypi.md"
  - ".decisions/0072-runner-gives-a-link-free-copy.md"
  - ".decisions/0086-php-sdk-bundled-extensions-alone.md"
  - ".decisions/0092-built-ins-may-require-ecosystem-runtimes.md"
  - ".decisions/0098-programs-need-trust-per-input.md"
---

# Interim: the CLI bundles the PHP extractors, in PHP, until they publish to Packagist

## Decision

Until the PHP extractors' libraries publish to Packagist, the CLI keeps shipping
`php-public-api`, `laravel-schema` and `laravel-routes` as each moves to PHP,
one at a time (`php-public-api` first): each one's Rust crate then describes it
and runs its PHP program (`packages/extractors/sdk-php/cmd/<id>/main.php`) with
the machine's PHP 8.3 or newer, without php.ini (`php -n`), and the PHP SDK and
its library, which the CLI embeds (`helpers/php-extractors`). This is a
temporary exception to [0030](0030-bundled-extractors.md), as
[0061](0061-python-extractors-bundled-until-pypi.md) is for Python. It ends when
the libraries publish to Packagist: then the extractors move out as packages a
team requires ([0018](0018-integrations-as-extractors.md)), and the bridge is
deleted.

`php-public-api`'s library is the Composer package
`githubnext/projections-php-api`, the namespace `GitHubNext\Projections\PhpApi`,
in `packages/extractors/sdk-php/php-api`. The Laravel built-ins' library is
`githubnext/projections-laravel`, the namespace
`GitHubNext\Projections\Laravel`, with `\Schema` for `laravel-schema` and
`\Routes` for `laravel-routes`, in `packages/extractors/sdk-php/laravel`. Each
lives beside the PHP SDK and depends on it and PHP alone
([0086](0086-php-sdk-bundled-extensions-alone.md)).

## Why

Packagist publishing isn't set up for the PHP libraries yet. Moving the
extractors to PHP now, behind the same definitions and with byte-identical
output, lets their libraries and public stages ship without changing anyone's
definition twice.

## Implications

- The Rust-to-PHP bridge stays thin and is marked interim in code (the
  `php-runtime` crate's `run`, each crate's call to it, the CLI's
  `helpers/php-extractors`), so it can be deleted at the switch.
- The program runs with the machine's `php` on `PATH`, never one the examined
  repository holds or names, without php.ini: it loads only PHP's built-in
  extensions, and nothing a machine's configuration enables writes to its
  output. The libraries read source as text and run none of it, so a built-in
  that only reads files still needs no `--trust`
  ([0092](0092-built-ins-may-require-ecosystem-runtimes.md),
  [0098](0098-programs-need-trust-per-input.md)).
- PHP can't read a checkout without following links on macOS and Windows
  ([0086](0086-php-sdk-bundled-extensions-alone.md)), so each PHP built-in
  declares those systems in the catalog (`LINK_FREE`), and the runner gives it a
  copy with no links in it there, as a definition's `extractor.linkFree` asks
  for ([0072](0072-runner-gives-a-link-free-copy.md)). Linux, and a commit read
  from Git objects, read the revision directly.
- Each Rust PHP-extractor library is removed in the release its PHP extractor
  ships. What `projections explore` applies before anything runs stays in Rust
  (`php-api` keeps the Composer rules), and a test runs it and the library's
  copy over the same layouts so the two never drift.

## Rejected alternatives

- Moving them out as packages now: there's no registry to publish them to yet,
  and every team would change its definitions before the packages exist.
- Reading source with PHP's `tokenizer` (`PhpToken`): an extension some builds
  leave out, and one `php -n` doesn't load where it is shared; and its tokens
  differ from the Rust reader's, so the output would change.
- Running the program with the machine's php.ini: a debugger or profiler it
  enables can write to the output, and an extension it loads could change what
  the library does from one machine to the next.
