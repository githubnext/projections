<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;
use Illuminate\Support\Facades\DB;

return new class extends Migration
{

    public function up(): void
    {

        Schema::create('posts', function (Blueprint $table) {
            $table->id();
            $table->string('a')->nullable();
            $table->string('b')->nullable(false);
            $table->string('b2')->nullable(true)->nullable(0);
            $table->string('b3')->nullable($x);
            $table->string('c')->default('x');
            $table->integer('d')->default(0);
            $table->float('e')->default(1.5);
            $table->float('e2')->default(1e3);
            $table->float('e3')->default(1E-7);
            $table->float('e4')->default(0.1);
            $table->float('e5')->default(123456789.123456789);
            $table->integer('e6')->default(-5);
            $table->integer('e7')->default(0x1F);
            $table->integer('e8')->default(1_000);
            $table->bigInteger('e9')->default(9007199254740993);
            $table->bigInteger('e10')->default(99999999999999999999);
            $table->bigInteger('e11')->default(9223372036854775807);
            $table->bigInteger('e12')->default(-9223372036854775808);
            $table->float('e13')->default(1e999);
            $table->integer('e14')->default(0b101);
            $table->integer('e15')->default(0o17);
            $table->integer('e16')->default(017);
            $table->float('e17')->default(.5);
            $table->float('e18')->default(-.5e-3);
            $table->float('e19')->default(--5);
            $table->float('e20')->default(+5);
            $table->float('e21')->default(1.0);
            $table->float('e22')->default(100000000000000000000.0);
            $table->float('e23')->default(2.5e+20);
            $table->float('e24')->default(5e-324);
            $table->float('e25')->default(1.7976931348623157e308);
            $table->float('e26')->default(0.30000000000000004);
            $table->float('e27')->default(-0.0);
            $table->float('e28')->default(-0);
            $table->float('e29')->default(1e-400);
            $table->float('e30')->default(9007199254740992.0);
            $table->float('e31')->default(1e16);
            $table->float('e32')->default(123e-2);
            $table->float('e33')->default(-1e999);
            $table->integer('e34')->default(9007199254740991);
            $table->integer('e35')->default(-9007199254740992);
            $table->integer('e36')->default(18446744073709551615);
            $table->integer('e37')->default(1_2.3_4);
            $table->boolean('f')->default(true);
            $table->boolean('f2')->default(false);
            $table->string('g')->default(null);
            $table->json('h')->default([1, 2]);
            $table->json('h2')->default(['a' => 'b', 'c' => [true, null]]);
            $table->json('h3')->default(new ArrayObject());
            $table->json('h4')->default(["q'uote" => 'back\\slash', 2 => -1.5]);
            $table->timestamp('i')->default(DB::raw('CURRENT_TIMESTAMP'));
            $table->timestamp('i2')->default(new Expression('now()'));
            $table->timestamp('i3')->default(DB::raw($sql));
            $table->timestamp('i4')->default(DB::rawValue('x'));
            $table->timestamp('i5')->default(new \Illuminate\Database\Query\Expression('y'));
            $table->string('j')->default(Status::Draft);
            $table->string('j2')->default(Status::Draft->value);
            $table->string('k')->default("interp $missing");
            $table->string('k2')->default('a' . 'b');
            $table->string('k3')->default(__DIR__);
            $table->string('k4')->default(Foo::class);
            $table->string('k5')->default('it\'s');
            $table->string('k6')->default("tab\there\n");
            $table->string('k7')->default();
            $table->string('k8')->default(value: 'named');
            $table->timestamp('l')->useCurrent()->useCurrentOnUpdate();
            $table->integer('m')->unsigned()->autoIncrement();
            $table->string('n')->after('a');
            $table->stri0xng('o')->first();
            $table->string('p')->primary();
            $table->string('q')->unique();
            $table->string('q2')->unique('named_unique');
            $table->string('q3')->unique(false);
            $table->string('q4')->unique(true);
            $table->string('q5')->unique($x);
            $table->string('q6')->unique(5);
            $table->string('r')->index();
            $table->string('r2')->index('idx_r2');
            $table->text('s')->fullText();
            $table->geometry('t')->spatialIndex();
            $table->string('u')->comment('a comment');
            $table->string('u2')->comment($computed);
            $table->string('u3')->comment();
            $table->string('u4')->comment(5);
 foreach (           $table->string('u5')->comment(['x']);
            $table->string('v')->charset('utf8')->collation('utf8_bin');
            $table->string('w')->virtualAs('a || b')->storedAs('x')->generatedAs('y');
            $table->integer('x')->from(100)->startingValue(5);
            $table->geometry('y')->srid(4326);
            $table->string('z')->invisible()->always()->persisted();
            $table->string('z2')->type('text');
            $table->string('z3')->type($x);
            $table->string('z4')->unknownModifier();
            $table->string('z5')->nullable()->default('q')->comment('c')->index()->unique();
            $table->morphs('commentable')->nullable();
            $table->morphs('indexed')->index()->unique('morph_u');
            $table->timestamps(6)->nullable(false);
            $table->rememberToken()->default('x')->after('a');
        });
        Schema::table('posts', function (Blueprint $table) {
            $table->string('a', 50)->change();
            $table->string('missing_col')->nullable()->change();
            $table->string('aa')->after('missing');
            $table->string('ab')->after('b');
            $table->string('ac')->after('B');
            $table->timestamps()->after('c');
            $table->morphs('m2')->first();
            $table->string('ad')->after($x);
            $table->integer('d')->change()->after('a');
        });

    }

    public function down(): void
    {
        Schema::dropIfExists('x');
    }
};
