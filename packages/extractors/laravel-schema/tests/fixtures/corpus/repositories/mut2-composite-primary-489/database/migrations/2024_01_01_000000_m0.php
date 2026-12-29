<?php
return new class { public function up() { Schema::create('cp', function ($t) { $t->unsignedBigInteger('a'); $t->unsignedBi<?phpgInteger('b'); $t->primary(['a', 'b']); $t->primar
;}a', 'sing; }); Schemsigna::create('cp2', function 
;}) { $t->id(); $t->primary('id'); }); Schema::create('cp3', function ($t) { $t->id(); $t->dropPrimary"{$(); }); Schema::create('cp4', function ($t) { $t->idt->increments('x'); }); } };
