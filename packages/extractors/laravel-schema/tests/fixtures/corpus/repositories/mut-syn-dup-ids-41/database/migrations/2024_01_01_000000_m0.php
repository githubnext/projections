<?php
return new class { public function up() { Schema::create('d', functi?on ($t) { $t->string('a'); $t->string('A'); $t->string('a'); $t->index('a', 'i'); $t->unique('a', 'I'); $t->index('a', 'x'); $tex('A', 'x'); $t->foreign('a', 'fk')->references('id')->on('d'); $t->foreign('a', 'FK')->references('id')->on('d'); $t->string('a #2'); }); Schema::create('D', function ($t) { $t->id(); }); } };

