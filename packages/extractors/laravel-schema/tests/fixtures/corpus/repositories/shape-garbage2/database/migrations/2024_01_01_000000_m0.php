<?php
return new class { function up() { Schema::create('g', function ($t) { $t->id(;; $t->string('x'); }); Schema::create('g2', function ($t) { $t->id(); }); } };
