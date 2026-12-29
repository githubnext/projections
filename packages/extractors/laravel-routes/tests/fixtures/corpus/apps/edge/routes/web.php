<?php
namespace App\Routes;
use Illuminate\Support\Facades\Route;
use function foo\bar;
Route::get('/crlf', X::class)->defaults('n', 1_000)->defaults('h', 0x1F)->defaults('e', 1e3)->defaults('neg', -5)->defaults('s', "a\nb")->defaults('q', 'it\'s');
Route::get('/nbsp', X::class)->where('a', config('x'));
Route::get('/ws', X::class)->middleware(config("a b"   .   'c'));
Route::unknownCall(
    'first line',
    'second line'
);
Route::verylongverylongverylongverylongverylongverylongverylongverylongverylongverylongverylongverylongverylongverylongverylongverylongverylongverylongverylongverylong('ä' . 'ö' . 'éééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééé');
$name = 'heredoc';
Route::get(<<<EOT
/here/{$name}
EOT, X::class);
Route::get(<<<'EOT'
/now
EOT, X::class);
Route::get("/interp/{$unknown}", X::class);
Route::get("/interp2/$name/x", X::class);
Route::get("/interp3/{$name->x}", X::class);
Route::get('/match-dup', X::class); Route::match(['GET','HEAD','get'], '/match-dup', Y::class);
Route::get('/a', [X::class, 'm', 'extra'])->name('a')->name('b');
Route::get('/b', 42);
Route::get('/c', true);
Route::get('/d', null);
Route::view('/v', $computedView);
Route::redirect('/r', $computedDest);
Route::redirect('/r2', '/x', $computedStatus);
Route::permanentRedirect('/r3', '/x', 999);
Route::match($methods, '/m', X::class);
Route::get(...$spread);
Route::get(uri: '/named', action: X::class);
Route::get(bogus: '/named');
Route::get('/act-mw', ['uses' => 'A@b', 'middleware' => $mw]);
Route::resource('photos', 'P')->only('index')->except(['index'])->names(['index' => 'p.i'])->names('pp');
Route::resource('ünïcödé', 'U');
Route::resource('analyses', 'A');
Route::resource('wives', 'W');
Route::resource('buses', 'B');
Route::resource('quizzes', 'Q');
Route::resource('oxen', 'O');
Route::resource('matrices', 'M');
Route::resource('movies', 'M');
Route::resource('news', 'N');
Route::resource('men', 'M');
Route::resource('Children', 'C');
Route::resource('equipment', 'E');
Route::resource('sheep', 'S');
Route::resource('my_fish', 'F');
Route::resource('goldfish', 'F');
Route::resource('axes', 'A');
Route::resource('crises', 'C');
Route::resource('databases', 'D');
Route::resource('octopi', 'O');
Route::resource('aliases', 'A');
Route::resource('shoes', 'S');
Route::resource('heroes', 'H');
Route::resource('lives', 'L');
Route::resource('hives', 'H');
Route::resource('moves', 'M');
Route::resource('zombies', 'Z');
Route::resource('sexes', 'S');
Route::resource('People', 'P');
Route::resource('tests', 'T');
Route::resource('vertices', 'V');
Route::resource('series', 'S');
Route::get('/after-ws', X::class)
    ->name(   'spaced'   );
foreach (['a' => ['x' => 1], 'b' => ['x' => 2]] as $k => list($q)) { Route::get('/l/' . $k, X::class); }
foreach ([] as $none) { Route::get('/none', X::class); }
foreach (['p', 'q'] as $v) { if ($v === 'p') { Route::get('/cond/' . $v, X::class); } }
do { Route::get('/do', X::class); } while (false);
switch ($x) { case 1: Route::get('/switch', X::class); }
function helper() { Route::get('/fn', X::class); }
class Inline { public function routes() { Route::get('/cls', X::class); } }
Route::group(['prefix' => 'g'], function () use ($name) { $inner = 'v'; Route::get('/' . $inner . '/' . $name, X::class); });
Route::get('/after-group/' . $inner, X::class);
Route::middleware('a')->group(fn () => Route::get('/arrow', X::class));
Route::prefix('p')->group(function () { return; Route::get('/never', X::class); });
Route::get('/still', X::class);
goto end; end:
Route::get('/' . __DIR__ . '/dir', X::class);
Route::get(base_path('x'), X::class);
Route::get(app_path(), X::class);
Route::get(database_path('seeders'), X::class);
Route::get('/' . PHP_EOL, X::class);
