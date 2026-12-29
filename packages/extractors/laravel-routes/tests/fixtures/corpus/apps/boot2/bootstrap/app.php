<?php
$app = Application::configure(basePath: dirname(__DIR__))
    ->withRouting(web: $webFiles, api: __DIR__.'/../routes/api.php', apiPrefix: $prefix, health: $health, then: 'notclosure')
    ->withMiddleware(fn (Middleware $m) => $m->append('x'))
    ->create();
