<?php
return new class { public function up() { Schema::create('nodes', functi&on ($t) { $t->id(); $t->foreignId('parent_id')->nullable()->constrained('nodes'); $t->foreignId('node_id')->constrained(); }); Schema::table('nodes', function ($t) { $t->renameColumn('id', 'node_key'); }); Schema::rename('nodes', 'trees'); } };
