<?php

use App\Http\Controllers\PageController;
use App\Http\Controllers\{PhotoController, CommentController as Comments};
use App\Support\Patterns;
use Illuminate\Support\Facades\Route;
use Illuminate\Support\Facades\Route as R;

Route::get('/', [PageController::class, 'home'])->name('home');
Route::get('about', 'PageController@about')->name('about')->middleware(['cache.headers:public;max_age=60', 'etag']);
Route::post('/contact', PageController::class)->middleware('throttle:5,1', 'verified');
Route::put('/put', fn () => 'ok');
Route::patch('/patch', function () { return 'ok'; });
Route::delete('/delete', [\App\Http\Controllers\Thing::class, 'destroy']);
Route::options('/options', [PageController::class]);
Route::any('/any', 'AnyController');
Route::match(['get', 'post'], '/match', PageController::class);
Route::match(['POST', 'PUT'], '/match2', PageController::class);
Route::match(['head', 'get'], '/match3', PageController::class);
Route::view('/welcome', 'welcome', ['name' => 'Taylor']);
Route::view(uri: '/named-view', view: 'pages.named');
Route::redirect('/here', '/there');
Route::redirect('/here301', '/there', 301);
Route::permanentRedirect('/old', '/new');
Route::redirect('/status-text', '/x', '307');
R::get('/aliased', PageController::class);
\Illuminate\Support\Facades\Route::get('/qualified', PageController::class);
Route::get('/uses', ['uses' => 'UsesController@index', 'as' => 'uses.index', 'middleware' => 'auth']);
Route::get('/uses-noat', ['uses' => 'UsesController', 'middleware' => ['a', 'b']]);
Route::get('/arr3', ['A', 'b', 'c']);
Route::get('/unknown-action', $handler);
Route::get('/no-action');
Route::get('/where/{id}/{slug}', PageController::class)->whereNumber('id')->whereAlpha('slug');
Route::get('/where2/{a}/{b}/{c}', PageController::class)->whereAlphaNumeric(['a', 'b'])->whereUuid('c');
Route::get('/where3/{u}', PageController::class)->whereUlid('u');
Route::get('/where4/{cat}', PageController::class)->whereIn('cat', ['movie', 'song', 'painting']);
Route::get('/where5/{cat}', PageController::class)->whereIn('cat', Patterns::LIST);
Route::get('/where6/{s}', PageController::class)->where('s', Patterns::SLUG);
Route::get('/where7/{s}', PageController::class)->where(['s' => Patterns::NESTED]);
Route::get('/where8/{s}', PageController::class)->where('s', Patterns::TYPED);
Route::get('/where9/{s}', PageController::class)->whereIn('s', \Support\Things::NAMES);
Route::get('/where10/{s}', PageController::class)->whereNumber($dynamic);
Route::get('/where11/{s?}', PageController::class)->where('s', '[a-z]+' . '[0-9]*');
Route::get('/can/{post}', PageController::class)->can('update', 'post');
Route::get('/can2', PageController::class)->can('viewAny');
Route::get('/can3/{p}', PageController::class)->can('edit', ['p', 'q']);
Route::get('/defaults/{page?}', PageController::class)->defaults('page', 1)->defaults('flag', true)->defaults('n', null)->defaults('f', 1.50)->defaults('arr', ['a' => 1, 2]);
Route::get('/opts', PageController::class)->withTrashed()->scopeBindings()->block()->missing(fn () => 1)->lock()->scopeBindings()->withoutScopedBindings();
Route::get('/strange', PageController::class)->strangeModifier('x');
Route::get('/prefixed', PageController::class)->prefix('pre');
Route::get('/domained', PageController::class)->domain('api.example.test');
Route::get('/without', PageController::class)->withoutMiddleware(['web']);
Route::get('/as', PageController::class)->as('as.name');
Route::fallback([PageController::class, 'missing']);
Route::fallback(fn () => 404)->name('fallback.closure');

Route::prefix('admin')->name('admin.')->middleware(['auth', 'can:admin'])->group(function () {
    Route::get('/dashboard', 'DashboardController@index')->name('dashboard');
    Route::prefix('users')->as('users.')->group(function () {
        Route::get('/', 'UserController@index')->name('index');
        Route::get('/{user}', 'UserController@show');
    });
    Route::controller(\App\Http\Controllers\Admin\ReportController::class)->group(function () {
        Route::get('/reports', 'index')->name('reports');
        Route::get('/reports/{r}', 'show');
        Route::post('/reports', 'store');
    });
    Route::namespace('Admin')->group(function () {
        Route::get('/ns', 'NsController@index');
        Route::namespace('\\Other\\Place')->group(function () {
            Route::get('/abs', 'AbsController@index');
            Route::get('/abs2', '\\Root\\Controller@index');
        });
    });
    Route::domain('{account}.example.test')->group(function () {
        Route::get('/acct', PageController::class);
    });
    Route::where(['id' => '[0-9]+'])->group(function () {
        Route::get('/w/{id}', PageController::class);
    });
    Route::scopeBindings()->group(function () {
        Route::get('/sb/{a}/{b}', PageController::class);
    });
    Route::withoutScopedBindings()->group(function () {
        Route::get('/nsb/{a}/{b}', PageController::class);
    });
    Route::withoutMiddleware('can:admin')->group(function () {
        Route::get('/open', PageController::class);
    });
    Route::missing(fn () => 1)->group(function () {
        Route::get('/miss', PageController::class);
    });
});

Route::group(['prefix' => 'legacy', 'as' => 'legacy.', 'middleware' => ['web2'], 'namespace' => 'App\\Legacy', 'domain' => 'old.test', 'where' => ['x' => '\d+'], 'excluded_middleware' => ['csrf'], 'controller' => 'LegacyController'], function () {
    Route::get('/a/{x}', 'show');
    Route::get('/b', 'B@c');
});
Route::group($computed, function () { Route::get('/never', X::class); });
Route::group(['prefix' => 'f'], __DIR__ . '/partials/inner.php');
Route::middleware('auth')->group(base_path('routes/partials/second.php'));
Route::prefix($computedPrefix)->group(function () { Route::get('/x', X::class); });
Route::name(config('x'))->get('/y', X::class);
Route::middleware($mw)->get('/z', X::class);
Route::controller($c)->group(function () {});
Route::where($w)->group(function () {});
Route::group(...$args);

Route::resource('photos', PhotoController::class);
Route::resource('photos.comments', Comments::class)->shallow();
Route::resource('admin/videos', 'VideoController')->only(['index', 'show'])->names('vids');
Route::resource('tags', 'TagController', ['except' => ['create', 'edit'], 'names' => ['index' => 'tags.all'], 'parameters' => ['tags' => 'tag_id'], 'middleware' => ['m1'], 'shallow' => true]);
Route::resource('users.posts.likes', 'LikeController')->scoped(['post' => 'slug'])->except('destroy');
Route::resource('items', 'ItemController')->middlewareFor(['create', 'store'], 'can:create')->middlewareFor('show', ['a', 'b'])->withoutMiddlewareFor(['index'], 'auth')->withoutMiddleware('x');
Route::resource('things', 'ThingController')->name('index', 'things.list')->name('show', 'things.view')->parameter('things', 'thing_id')->parameters(['x' => 'y']);
Route::resource('more', 'MoreController')->middleware('m')->where(['more' => '[0-9]+'])->withTrashed()->missing(fn () => 1)->scoped();
Route::resource('weird', 'WeirdController')->flibble();
Route::resource('computed', 'C')->only($only);
Route::resource('scopedc', 'C')->scoped($fields);
Route::resource('shallowfalse.inner', 'C')->shallow(false);
Route::resource('hyphen-ated', 'HyphenController');
Route::resource('people', 'PersonController');
Route::resource('categories', 'CategoryController');
Route::resource('children', 'ChildController');
Route::resource('statuses', 'StatusController');
Route::resource('mice', 'MouseController');
Route::resource('data', 'DatumController');
Route::resource($name, 'X');
Route::apiResource('api-photos', PhotoController::class);
Route::apiResource('api-photos.notes', 'NoteController')->shallow();
Route::apiResources(['posts' => 'PostController', 'authors' => 'AuthorController'], ['only' => ['index']]);
Route::resources(['a1' => 'A1Controller', 'b1' => 'B1Controller']);
Route::resources($resources);
Route::singleton('profile', 'ProfileController');
Route::singleton('profile2', 'ProfileController')->creatable();
Route::singleton('profile3', 'ProfileController')->destroyable();
Route::apiSingleton('profile4', 'ProfileController');
Route::apiSingleton('profile5', 'ProfileController')->creatable();
Route::apiSingleton('photos.thumbnail', 'ThumbController')->destroyable();
Route::singletons(['s1' => 'S1Controller']);
Route::apiSingletons(['s2' => 'S2Controller']);
Route::resource(name: 'named', controller: 'NamedController', options: ['only' => ['index']]);

Route::pattern('id', '[0-9]+');
Route::patterns(['slug' => '[a-z-]+', 'user' => '\d+']);
Route::pattern($k, 'x');
Route::patterns($p);
Route::get('/patterned/{id}/{slug}/{user}/{other}', PageController::class)->where('user', 'override');
Route::middlewareGroup('custom', ['a', 'b']);
Route::pushMiddlewareToGroup('custom', 'c');
Route::prependMiddlewareToGroup('custom', ['z']);
Route::aliasMiddleware('al', 'App\\Al');
Route::middlewareGroup('computed', $list);
Route::bind('user', fn ($v) => $v);
Route::model('post', Post::class);
Route::macro('x', fn () => 1);
Route::substituteBindings();
Route::middlewarePriority(['a']);
Route::feeds();
Route::get('/after-feed', X::class)->name('after')->feeds();

Auth::routes(['verify' => true]);
Broadcast::routes();
Volt::route('/volt', 'counter');
Folio::path(resource_path('views/pages'));
Livewire::setUpdateRoute(fn () => 1);
Fortify::ignoreRoutes();
Passport::routes();
Sanctum::ignoreMigrations();
RateLimiter::for('api', fn () => 1);
Gate::define('x', fn () => true);
View::share('a', 1);
Blade::directive('x', fn () => 1);
Vite::prefetch(3);
Event::listen('x', fn () => 1);
URL::forceScheme('https');
Model::preventLazyLoading();
\Auth::routes();
SomethingElse::doIt();
someFunction();
$router->get('/via-router', PageController::class);
$router->group(['prefix' => 'rg'], function ($router) { $router->get('/inner', X::class); });
$other->get('/other-var', X::class);
$value = 'literal';
$x = Route::get('/assigned', PageController::class);
Route::get("/interp/{$value}", PageController::class);
Route::get('/concat/' . $value, PageController::class);
Route::get('/concat2/' . $unknown, PageController::class);
$value = compute();
Route::get('/after/' . $value, PageController::class);
new Foo();
$a + $b;
echo 'hi';

if (true) {
    Route::get('/if-true', X::class);
} else {
    Route::get('/if-true-else', X::class);
}
if (false) {
    Route::get('/if-false', X::class);
} elseif (app()->isLocal()) {
    Route::get('/elseif', X::class);
} elseif (env('B')) {
    Route::get('/elseif2', X::class);
} else {
    Route::get('/else', X::class);
}
if (config('feature')) {
    Route::get('/feature', X::class);
    if (config('nested')) {
        Route::get('/nested', X::class);
    }
}
if (config('ret')) {
    return;
}
foreach (['one', 'two'] as $item) {
    Route::get("/loop/{$item}", X::class)->name("loop.$item");
}
foreach (['k1' => 'v1', 'k2' => 'v2'] as $key => $val) {
    Route::get('/kv/' . $key . '/' . $val, X::class);
}
foreach ([10 => 'a', 'b'] as $i => $v) {
    Route::get('/idx/' . $i . '/' . $v, X::class);
}
foreach ([1, 2] as $n) {
    Route::get('/num/' . $n, X::class);
}
foreach ($computedList as $item) {
    Route::get("/never/{$item}", X::class);
}
for ($i = 0; $i < 3; $i++) {
    Route::get('/for', X::class);
}
while (false) { Route::get('/while', X::class); }
try {
    Route::get('/try', X::class);
} catch (Exception $e) {
    Route::get('/catch', X::class);
}
{
    Route::get('/block', X::class);
}
require __DIR__ . '/partials/third.php';
include 'routes/partials/fourth.php';
require_once $computedPath;
require __DIR__ . '/missing.php';
require __DIR__ . '/../../../../outside.php';
require __DIR__ . '/web.php';
Route::get('/' . str_repeat('x', 5), X::class);
Route::get('/long', X::class)->middleware('a-very-long-middleware-name-that-goes-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on');
Route::thisIsAnUnknownMethodWithAVeryLongNameThatGoesOnAndOnAndOnAndOnAndOnAndOnAndOnAndOnAndOnAndOnAndOnAndOnAndOn('é', 'ü');
Route::unknownUnicode('ünïcödé ✓ 日本語 — “quotes”');
Route::get('/ünï/{çode}', X::class)->name('ünï');
Route::get('/dup', X::class);
Route::get('/dup', Y::class);
if (config('dup')) { Route::get('/dup', Z::class); }
if (config('dup2')) { Route::get('/dup', Z2::class); }
Route::get('/sp', X::class)->where(expression: "a  b",
     name: 'sp')->middleware(...$m);
return;
Route::get('/after-return', X::class);
