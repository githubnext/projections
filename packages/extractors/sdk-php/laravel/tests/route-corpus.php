<?php

declare(strict_types=1);

// Runs the `laravel-routes` corpus (RouteCorpus) as `RoutesCorpusTest` reads it, in a process of its own so each case's
// lines in the run's log can be told apart: before each case it writes `RouteCorpus::MARK` and the case's number to
// stderr, and after it one line of JSON to stdout, the case's canonical extraction (a truncation's digest of it) or its
// failure. `php -n route-corpus.php`.

require __DIR__ . '/../../autoload.php';
require __DIR__ . '/../autoload.php';
require __DIR__ . '/RouteCorpus.php';

use GitHubNext\Projections\Extractor\Json;
use GitHubNext\Projections\Laravel\Routes\LaravelRoutes;
use GitHubNext\Projections\Laravel\Tests\RouteCorpus;
use GitHubNext\Projections\Laravel\Tests\RouteRequests;

/** What `inputs` make of the application at `root`: its canonical extraction, or its failure. */
$run = static function (string $root, object $inputs): array {
    try {
        return ['extraction' => RouteCorpus::canonical(Json::encode(RouteRequests::extract($root, get_object_vars($inputs))))];
    } catch (\Throwable) {
        return ['failure' => RouteRequests::failure($root, get_object_vars($inputs))];
    }
};

$corpus = json_decode((string) file_get_contents(RouteCorpus::path('cases.json')), false, 512, JSON_THROW_ON_ERROR);
$number = 0;
foreach ($corpus->cases as $case) {
    fwrite(STDERR, RouteCorpus::MARK . $number++ . "\n");
    echo json_encode($run(RouteCorpus::path("apps/{$case->app}"), $case->inputs), JSON_THROW_ON_ERROR), "\n";
}
// Each truncation reads a scratch copy of its application, the one file cut short.
$copies = [];
foreach ($corpus->truncations as $case) {
    $copy = $copies[$case->app] ??= RouteCorpus::copy($case->app);
    $whole = (string) file_get_contents(RouteCorpus::path("apps/{$case->app}/{$case->file}"));
    file_put_contents("{$copy}/{$case->file}", substr($whole, 0, $case->at));
    fwrite(STDERR, RouteCorpus::MARK . $number++ . "\n");
    $result = $run($copy, $case->inputs);
    if (isset($result['extraction'])) {
        $result['extraction'] = RouteCorpus::digest($result['extraction']);
    }
    echo json_encode($result, JSON_THROW_ON_ERROR), "\n";
    file_put_contents("{$copy}/{$case->file}", $whole);
}
