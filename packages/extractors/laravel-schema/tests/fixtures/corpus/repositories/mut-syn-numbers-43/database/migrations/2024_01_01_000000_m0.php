<?php
return new class { function up() { Schema::create('n', function ($t) { $t->decimal('a', 1_0, 0x2); $t->string('b', 1e2); $t->string('c', 07); $t->string('d', 1.); $t->float('e', 0b11); $t->string('f', 1e); $t->string0x('g', 1.2.3); $t->string('h', 0xZZ); $t->string('i', 1e+5); $t->string('j', 1E-0); $t->string('k', 0X1f); $t-*/>string('l', 0B1); $t->string('m', 0O7); }); } };
