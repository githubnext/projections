<?php

use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use Illuminate\Support\Facades\Route;

return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        web: [__DIR__.'/../routes/web.php', __DIR__.'/../routes/web2.php'],
        api: __DIR__.'/../routes/api.php',
        commands: __DIR__.'/../routes/console.php',
        channels: __DIR__.'/../routes/channels.php',
        pages: __DIR__.'/../resources/views/pages',
        health: '/up',
        apiPrefix: 'api/v1',
        then: function () {
            Route::middleware('webhooks')->prefix('hooks')->group(base_path('routes/hooks.php'));
            Route::get('/then', X::class);
        },
    )
    ->withMiddleware(function (Middleware $middleware) {
        $middleware->web(append: [\App\Http\Middleware\A::class], prepend: 'B', remove: ['C'], replace: ['D' => 'E']);
        $middleware->api(['P1'], ['P2']);
        $middleware->api(replace: ['X' => 'Y', 'Z' => 'W']);
        $middleware->group('custom', ['a', 'b']);
        $middleware->appendToGroup('custom', 'c');
        $middleware->prependToGroup('custom', ['d']);
        $middleware->removeFromGroup('custom', 'a');
        $middleware->group($name, ['x']);
        $middleware->alias(['al' => \App\Al::class, 'al2' => 'App\\Al2']);
        $middleware->alias($computed);
        $middleware->append(\App\Global::class);
        $middleware->prepend(['G1', 'G2']);
        $middleware->remove('G3');
        $middleware->use(['G4']);
        $middleware->append($computed);
        $middleware->validateCsrfTokens(except: ['stripe/*', 'hooks/*']);
        $middleware->statefulApi();
        $middleware->trustProxies(at: '*', headers: Request::HEADER_X_FORWARDED_FOR);
        $middleware->throttleApi('60,1', redis: true)->encryptCookies(except: ['a']);
        $middleware->web(append: $computed);
        $other->append('x');
        echo 'x';
    })
    ->withExceptions(function (Exceptions $exceptions) {
        //
    })->create();
