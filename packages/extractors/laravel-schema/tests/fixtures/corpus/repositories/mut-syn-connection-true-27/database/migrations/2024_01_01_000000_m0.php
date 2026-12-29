<?php

return new class { protected $connection = true; public function up() { Schema::create('ct', function ($t) { $t->id(); }); } };
