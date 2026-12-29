<?php
return new class { function up() { Route::if(); Schema::list(); Schema::create('kw', function ($t) { $t->if(); $t->class('c'); $t->string('fn'); $t->new('n'); $t->array('a'); }); } };
