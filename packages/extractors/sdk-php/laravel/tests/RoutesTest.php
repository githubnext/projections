<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Laravel\Tests;

use GitHubNext\Projections\Extractor\Tests\Assert;
use GitHubNext\Projections\Laravel\Routes\Action;
use GitHubNext\Projections\Laravel\Routes\Group;
use GitHubNext\Projections\Laravel\Routes\Resource;
use GitHubNext\Projections\Laravel\Routes\Resources;
use GitHubNext\Projections\Laravel\Routes\Route;

require_once __DIR__ . '/RouteRequests.php';

/** Groups nest and resources expand as Laravel's router does. */
final class RoutesTest
{
    public function testGroupsNestAsLaravelMergesThem(): void
    {
        Assert::same(['admin/users', ''], [Group::joinPaths('/admin/', '/users'), Group::joinPaths('', '/')]);
        $outer = new Group(prefix: 'admin', name: 'admin.', middleware: ['web'], namespace: 'App\\Http\\Controllers');
        $inner = new Group(prefix: 'users', name: 'users.', middleware: ['auth'], namespace: 'Admin');
        $merged = $outer->merge($inner);
        Assert::same(['admin/users', 'admin.users.', ['web', 'auth'], 'App\\Http\\Controllers\\Admin'], [$merged->prefix, $merged->name, $merged->middleware, $merged->namespace]);
        // A route's name is the group's prefix and its own, or the prefix alone when it names none.
        $named = Route::at(['GET'], '/users', Action::closure(), $merged, 'routes/web.php', 1);
        $unnamed = clone $named;
        $named->addName('index');
        Assert::same(['admin.users.index', 'admin.users.', '/admin/users/users'], [$named->name, $unnamed->name, $unnamed->path]);
        Assert::same(['ticket', 'comment'], Route::at(['GET'], '/tickets/{ticket:slug?}/comments/{comment}', Action::closure(), new Group(), 'routes/web.php', 1)->parameters());
    }

    /** @return list<string> */
    private static function table(Resource $resource): array
    {
        return array_map(
            static fn (Route $route): string => implode('|', $route->verbs) . " {$route->path} " . ($route->name ?? '-'),
            Resources::expand($resource, new Group(), 'routes/web.php', 1),
        );
    }

    public function testExpandsResourcesAsTheResourceRegistrarDoes(): void
    {
        Assert::same([
            'GET|HEAD /photos photos.index',
            'GET|HEAD /photos/create photos.create',
            'POST /photos photos.store',
            'GET|HEAD /photos/{photo} photos.show',
            'GET|HEAD /photos/{photo}/edit photos.edit',
            'PUT|PATCH /photos/{photo} photos.update',
            'DELETE /photos/{photo} photos.destroy',
        ], self::table(new Resource('photos', 'PhotoController')));
        Assert::same([
            'GET|HEAD /photos/{photo}/comments photos.comments.index',
            'GET|HEAD /comments/{comment} comments.show',
        ], self::table(new Resource('photos.comments', 'CommentController', api: true, only: ['index', 'show'], shallow: true)));
        Assert::same([
            'GET|HEAD /admin/profile profile.show',
            'GET|HEAD /admin/profile/edit profile.edit',
            'PUT|PATCH /admin/profile profile.update',
            'DELETE /admin/profile profile.destroy',
        ], self::table(new Resource('admin/profile', 'ProfileController', singleton: true, destroyable: true)));
    }

    /** A resource's parameter is its name's singular, with `-` as `_`, unless `parameters` names it. */
    public function testAResourcesParameterIsItsSingular(): void
    {
        $show = static fn (Resource $resource): string => self::table($resource)[3];
        Assert::same('GET|HEAD /people/{person} people.show', $show(new Resource('people', 'PersonController')));
        Assert::same('GET|HEAD /gift-cards/{gift_card} gift-cards.show', $show(new Resource('gift-cards', 'GiftCardController')));
        Assert::same('GET|HEAD /photos/{image} photos.show', $show(new Resource('photos', 'PhotoController', parameters: ['photos' => 'image'])));
    }

    /**
     * A route file cut off right after a loop's or `try`'s header, where the Rust reader panicked on an index out of
     * bounds, fails the read stage with those words.
     */
    public function testARouteFileCutOffAfterAControlFlowHeaderFailsTheReadStage(): void
    {
        foreach (["foreach ([10 => 'a', 'b'] as \$i => \$v) ", 'for ($i = 0; $i < 3; $i++) ', 'try '] as $tail) {
            $root = Requests::repository(['composer.json' => '{"require": {"laravel/framework": "^11.0"}}', 'routes/web.php' => "<?php\nRoute::get('/', X::class);\n{$tail}"]);
            $error = Assert::throws(\GitHubNext\Projections\Extractor\StageFailedException::class, 'The stage `laravel-routes/read` failed', static fn () => RouteRequests::extract($root));
            $cause = $error->getPrevious();
            Assert::same([\OutOfBoundsException::class, true], [get_class($cause), str_starts_with($cause->getMessage(), 'index out of bounds: the len is ')], $tail);
        }
    }
}
