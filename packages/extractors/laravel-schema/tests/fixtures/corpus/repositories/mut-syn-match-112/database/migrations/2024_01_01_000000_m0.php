<?php
return new class { function up() { $x = match($a)0x { 1 => 'a', default => 'b' }; Schema::create($x, function ($t) {}); Schema::create('m', fn($t) => match(true) { default => $t->id() }); } };
