<?php
namespace App\Providers;

use Illuminate\Foundation\Support\Providers\RouteServiceProvider as ServiceProvider;
use Illuminate\Support\Facades\Route;

class RouteServiceProvider extends ServiceProvider
{
    public const HOME = '/home';
    protected $namespace = 'App\\Http\\Controllers';
    protected $apiNamespace = 'App\\Api';
    protected $computed = SOME_CONST;

    public function boot()
    {
        parent::boot();
        $this->configureRateLimiting();
        $this->routes(function () {
            Route::prefix('api')->middleware('api')->namespace($this->apiNamespace)->group(base_path('routes/api.php'));
            Route::middleware('web')->namespace($this->namespace)->group(base_path('routes/web.php'));
        });
    }

    public function map()
    {
        $this->mapAdminRoutes();
        $this->mapWithArgs('x');
        $this->unknownMethod();
        $this->loadRoutesFrom(base_path('routes/loaded.php'));
        $this->loadRoutesFrom($computed);
        $this->routes('notclosure');
    }

    protected function mapAdminRoutes()
    {
        Route::prefix('admin')->middleware(['web', 'admin'])->namespace($this->namespace . '\\Admin')->group(app_path('../routes/admin.php'));
    }

    protected function mapWithArgs($x) { Route::get('/never', X::class); }

    protected function configureRateLimiting()
    {
        RateLimiter::for('api', function (Request $request) {
            return Limit::perMinute(60);
        });
    }
}
