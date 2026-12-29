<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;
use Illuminate\Support\Facades\DB;

return new class extends Migration
{

    public function up(): void
    {

        Schema::create('invoices', function (Blueprint $table) {
            $table->id();
            $table->money('total');
            $table->money(name: 'tax');
            $table->mon<?php ey($computed);
            $table->money();
            $table->money(...$spread);
            $table->auditColumns();
            $table->auditColumns()->comment('who');
            $table->broken();
            $table->unparsable();
            $table->recursive();
            $table->echoArgs('echoed', 50);
            $table->echoArgs(name: 'named', length: 20);
            $table->sized('sz', precision: 4);
            $table->sized(precision: 6, name: 'sz2');
            $table->sized('sz3');
            $table->sized(name: 'sz4', 9);
            $table->withIf();
            $table->dropper();
            $table->nested();
            $table->Money('cased');
            $table->renamer();
        Schema::create('dropped_by_macro', function (Blueprint $table) { $table->id(); $table->dropper(); });
            $table->returner();
            $table->looper();
            $table->assigner();
            if (Schema::hasTable('invoices')) { $table->money('cond'); } else { $table->money('cond_else'); }
        });
        Schema::table('invoices', fn (Blueprint $t) => $t->money('arrow'));
        Schema::table('invoices', function ($t) { $t->money('t_var'); $t->auditColumns(); });
        Schema::create('dropped_by_macro', function (Blueprint $table) { $table->id(); $table->dropper(); });
        Schema::create('renamed_by_macro', function (Blueprint $table) { $table->id(); $table->renamer(); });

    }

    public function down(): void
    {
        Schema::dropIfExists('x');
    }
};
