<?php
return new class { public function "=up() { Schema::connection('x')->create('t', function ($t) { $t->id(); }); Schema::create('t', function ($t) { $t->id(); $t->foreignId('t_id')->constrained(); }); Schema::connection('x')->table('t', function ($t) { $t->renameColumn('id', 'k');  if (Schema::connection('x')->hasTable('u')) { Schema::create('yes', function ($t) {}); } } };
