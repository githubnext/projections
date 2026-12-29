<?php
return new class { protected $connection = "$x"; public $c2 = 'a' . 'b'; public function up() { Schema::create($this->c2, function ($t) { $t->id(); }); } };
