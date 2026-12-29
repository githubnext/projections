<?php
return new class { function up() { Schema::create('ct', function ($t) { $t->id(); }) ?>
<?php Schema::create('ct2', function ($t) {}); } };