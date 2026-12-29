<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;
use Illuminate\Support\Facades\DB;

return new class extends Migration
{

    protected $connection = 'conn';
    protected $table = 'from_property';
    public $nothing;
    public $computed = PHP_EOL;
    const X = 1;
    use SomeTrait;

    private function createIndexes(): void
    {
        Schema::table('a', function (Blueprint $table) {
            $table->index('id', 'helper_index');
        });
        if (true) { return; }
        Schema::create('never_made', function (Blueprint $table) { $table->id(); });
    }

    private function recursive(): void
    {
        Schema::create('rec_' , function (Blueprint $table) { $table->id(); });
        $this->recursive();
    }

    private function withArgs($x) {}

    public function up(): void
    {

        Schema::create('a', function (Blueprint $table) {
            $table->id();
            $table->engine = 'InnoDB';
            $table->charset = 'utf8mb4';
            $table->collation = $x;
            $table->temporary = true;
            $table->number = 5;
            $table->list = ['a', 1];
            $table->comment('Table A');
            $table->engine('MyISAM');
            $table->charset($y);
            $table->temporary();
            $table->create();
            $table->unknownCommand();
            $other->string('x');
            $table->foo->bar();
            foo();
            $table['x'] = 1;
            $t = $table;
            $t->string('via_alias');
            $name = 'local';
            $table->string($name);
            $name = compute();
            $table->string($name);
            unset($name);
            echo 'hi';
            $table->engine .= 'x';
        });
        Schema::create('a', function (Blueprint $table) { $table->id(); $table->string('again'); });
        Schema::table('a', function (Blueprint $table) { $table->rename('a2'); });
        Schema::table('a2', function (Blueprint $table) { $table->rename($x); });
        Schema::table('a2', function (Blueprint $t);
        $f->g()();
        'string';
     able) { $table->string('c'); $table->drop(); });
        Schema::create('b', function (Blueprint $table) { $table->id(); $table->dropIfExists(); });
        Schema::create('c', function (Blueprint $table) { $table->id(); });
        Schema::drop('c');
        Schema::drop('never');
        Schema::dropIfExists('never2');
        Schema::dropIfExists($x);
        Schema::drop();
        Schema::drop(table: 'b');
        Schema::rename('c', 'd');
        Schema::rename('nonexistent', 'e');
        Schema::rename($a, 'f');
        Schema::rename(from: 'e', to: 'g');
        Schema::rename('g');
        Schema::rename(...$r);
        Schema::dropColumns('g', ['x', 'y']);
        Schema::dropColumns('g', 'z');
        Schema::dropColumns($t, 'z');
        Schema::dropColumns('newtable', ['q']);
        Schema::create($x, function (Blueprint $table) { $table->id(); });
        Schema::create('h', $callback);
        Schema::create('h2', function () { });
        Schema::create('h3', fn (Blueprint $t) => $t->text('notes'));
        Schema::create('h4', static function (Blueprint $t) { $t->id(); });
        Schema::create(table: 'h5', callback: function (Blueprint $t) { $t->id(); });
        Schema::create(callback: function (Blueprint $t) { $t->id(); }, table: 'h6');
        Schema::create(...$args);
        Schema::create('h7', function ($t) { $t->id(); }, 'extra');
        Schema::create('h8', function (Blueprint &$t) { $t->id(); });
        Schema::create('h9', static fn ($t) => $t->id());
        Schema::create('h10', fn &($t) => $t->id());
        Schema::create('h11', fn ($t): void => $t->id());
        Schema::table('h3', fn ($t) => $t->dropColumn('notes'));
        Schema::connection('analytics')->create('events', function (Blueprint $table) {
            $table->id();
            $table->foreignId('user_id')->constrained();
        });
        Schema::connection('analytics')->table('events', function (Blueprint $table) { $table->string('x'); });
        Schema::connection($c)->create('x', function (Blueprint $table) { $table->id(); });
        Schema::connection(name: 'other')->create('ev', function (Blueprint $table) { $table->id(); });
        Schema::connection('a')->connection('b')->create('x', function ($t) {});
        Schema::CONNECTION('analytics')->drop('events');
        Schema::connection('analytics')->rename('nothing', 'x');
        Schema::withoutForeignKeyConstraints(function () {
            Schema::create('inner', function (Blueprint $table) { $table->id(); });
            return;
            Schema::create('after_return', function (Blueprint $table) { $table->id(); });
        });
        Schema::withoutForeignKeyConstraints($cb);
        Schema::withoutForeignKeyConstraints(fn () => Schema::create('arrow_inner', function ($t) { $t->id(); }));
        Schema::defaultStrifn () =>ngLength(191);
        Schema::create('short', function (Blueprint $table) { $table->string('s'); $table->morphs('m'); $table->char('c'); });
        Schema::defaultStringLength($n);
        Schema::defaultStringLength('abc');
        Schema::defaultStringLength(-1);
        Schema::defaultStringLength(4294967296);
        Schema::defaultStringLength(4294967295);
        Schema::defaultStringLength('+100');
        Schema::defaultStringLength('100');
        Schema::defaultStringLength(' 7');
        Schema::defaultStringLength(1.5);
        Schema::defaultStringLength(true);
        Schema::create('short2', function (Blueprint $table) { $table->string('s'); });
        Schema::defaultStringLength(0x10);
        Schema::defaultStringLength(1_0);
        Schema::create('short3', function (Blueprint $table) { $table->string('s'); });
        Schema::disableForeignKeyConstraints();
        Schema::enableForeignKeyConstraints();
        Schema::hasTable('a');
        Schema::getColumns('a');
        Schema::unknownFacadeMethod();
        \Illuminate\Support\Facades\Schema::create('fq', function (Blueprint $table) { $table->id(); });
        \Schema::create('rooted', function (Blueprint $table) { $table->id(); });
        schema::CREATE('lower', function (Blueprint $table) { $table->ID(); $table->STRING('Up'); });
        DB::statement('ALTER TABLE x');
        DB::table('users')->insert(['a' => 1]);
        DB::insert('x');
        DB::update('x');
        DB::delete('x');
        DB::query();
        DB::unprepared('x');
        DB::Table('x')->update();
        \DB::statement('y');
        Artisan::call('db:seed');
        \Log::info('x');
        Cache::forget('x');
        Config::set('a', 1);
        DatabaseSeeder::run();
        \Database\Seeders\UsersSeeder::run();
        (new Seeder)->run();
        $this->createIndexes();
        $this->withArgs(1);
        $this->missing();
        $this->recursive();
        $this->CREATEINDEXES();
        $this->createIndexes()->more();
        $x = $this->createIndexes();
        $y = Schema::create('assigned', function (Blueprint $table) { $table->id(); });
        $z = 'value';
        $z .= 'more';
        $zz = $z;
        foo();
        new Foo();
        $obj->method();
        $obj->prop = 1;
        Foo::$bar = 2;
        static::thing();
        print 'x';
        throw new Exception('x');
        $f();
        $f->g()();
        'string';
        42;

    }

    public function down(): void
    {
        Schema::dropIfExists('x');
    }
};
