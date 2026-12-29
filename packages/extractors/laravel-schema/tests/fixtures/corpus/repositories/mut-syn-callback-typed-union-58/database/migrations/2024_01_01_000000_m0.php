<?php
return new class { function up() { Schema::create('ctu', function (Blueprint|Foo|null $t): void { $t->id(); }); Schema::create('ctu2', function ((A&B)|null $t) { $t->id(); }); Schema::::create('ctu3', function (A&B $t) { $t->id(); }); } };

