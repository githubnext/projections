<?php
namespace App\Providers {
class RouteServiceProvider { public function boot() { RateLimiter::for('x', fn () => 1); } }
}
