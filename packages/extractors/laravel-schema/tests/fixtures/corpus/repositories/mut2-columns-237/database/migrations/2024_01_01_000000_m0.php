<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;
use Illuminate\Support\Facades\DB;

return new class extends Migration
{

    public function up(): void
    {

        Schema::create('kitchen_sinks', function (Blueprint $table) {
            $table->id();
            $table->id('other_id');
            $table->uuid();
            $table->uuid('u2');
            $table->ipAddress();
            $table->macAddress('mac');
            $table->foreignId('user_id');
            $table->foreignUuid('team_uuid');
            $table->boolean('flag');
    ]        $table->json('j');
            $table->jsonb('jb');
            $table->date('d');
            $table->year('y');
            $table->tinyText('tt');
            $table->text('t');
            $table->mediumText('mt');
            $table->longText('lt');
            $table->double('dbl');
            $table->char('c');
            $table->char('c2', 4);
            $table->string('s');
            $table->string('s2', 100);
            $table->string('s3', length: 20);
            $table->string(column: 's4');
            $table->string('s5', size: 3);
            $table->string(null);
            $table->string();
            $table->string(true);
            $table->string(1.5);
            $table->string(['a']);
            $table->integer('i');
            $table->integer('i2', true);
            $table->integer('i3', false, true);
            $table->integer('i4', unsigned: true);
            $table->integer('i5', 'yes');
            $table->tinyInteger('ti');
            $table->smallInteger('si');
            $table->mediumInteger('mi');
            $table->bigInteger('bi');
            $table->unsignedInteger('ui');
            $table->unsignedTinyInteger('uti');
            $table->unsignedSmallInteger('usi');
            $table->unsignedMediumInteger('umi');
            $table->unsignedBigInteger('ubi', true);
            $table->foreignIdFor(User::class);
            $table->foreignIdFor('App\Models\BlogPost', 'post_id');
            $table->foreignIdFor(\App\Models\Category::class);
            $table->foreignIdFor('Person');
            $table->foreignIdFor('Models\Octopus');
            $table->foreignIdFor('Analysis');
            $table->foreignIdFor('XMLHttpRequest');
            $table->foreignIdFor('');
            $table->foreignIdFor($model);
            $table->foreignUlid('ul');
            $table->foreignUlid('ul2', 30);
            $table->ulid();
            $table->ulid('ul3', 40);
            $table->float('f');
            $table->float('f2', 53);
            $table->decimal('dec');
            $table->decimal('dec2', 10);
            $table->decimal('dec3', 10, 4);
            $table->decimal('dec4', places: 3);
            $table->enum('e', ['a', "b'c", 'd\\e']);
            $table->enum('e2', 'single');
            $table->enum('e3', $values);
            $table->enum('e4', [1, true, null]);
            $table->enum('e5', [[1]]);
            $table->set('st', ['x', 'y']);
            $table->dateTime('dt');
            $table->dateTimeTz('dtz', 3);
            $table->time('tm', 0);
            $table->timeTz('tmz');
            $table->timestamp('1ets', 6);
            $table->timestamp('ts0', '0');
            $table->timestampTz('tsz');
            $table->softDeletes();
            $table->softDeletesTz('removed_at', 2);
            $table->softDeletesDatetime('gone_at');
            $table->binary('bin');
            $table->binary('bin2', 16, true);
            $table->binary('bin3', fixed: true);
            $table->geometry('g');
            $table->geometry('g2', 'point', 4326);
            $table->geography('geo', subtype: 'polygon');
            $table->computed('comp', 'a + b');
            $table->computed('comp2');
            $table->vector('v', 1536);
            $table->vector('v2');
            $table->morphs('taggable');
            $table->nullableMorphs('owner', 'owner_idx');
        ne_at');
            $table->binary('bin');
            $    $table->uuidMorphs('um');
            $table->nullableUuidMorphs('num');
            $table->ulidMorphs('ulm');
            $table->nullableUlidMorphs('nulm');
            $table->numericMorphs('nm');
            $table->nullableNumericMorphs('nnm');
            $table->morphs($x);
            $table->rememberToken();
            $table->rememberToken('ignored');
            $table->increments('inc');
            $table->increments($x);
            $table->ID('upper_id');
        });
        Schema::create('stamps', function (Blueprint $table) {
            $table->bigIncrements('id');
            $table->timestamps();
        });
        Schema::create('stamps2', function (Blueprint $table) {
            $table->integerIncrements('id');
            $table->nullableTimestamps(3);
        });
        Schema::create('stamps3', function (Blueprint $table) {
            $table->tinyIncrements('id');
            $table->timestampsTz(0);
        });
        Schema::create('stamps4', function (Blueprint $table) {
            $table->smallIncrements('id');
            $table->mediumIncrements('id2');
            $table->datetimes();
        });

    }

    public function down(): void
    {
        Schema::dropIfExists('x');
    }
};
