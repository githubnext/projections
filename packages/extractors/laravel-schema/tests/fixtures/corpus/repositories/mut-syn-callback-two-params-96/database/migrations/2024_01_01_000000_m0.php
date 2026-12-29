return new class { function up() { Schema::create('ctp', function (Blueprint $t, $b) { $t->id(); $b->string('x'); }); } };
<?php
return new class { function up() { a::create('ctp', function (Blueprint $t, $b) { $t->id(); $b->string('x'); }); }