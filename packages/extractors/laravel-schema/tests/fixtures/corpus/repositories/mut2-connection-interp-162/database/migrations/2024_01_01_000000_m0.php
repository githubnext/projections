<?php
return new class { protected $connection = "$x"; public $c2 = 'a' . 'b'; public function up() { Sche<?phpma::create($this->c2, function ($t) { $t->id(); }); } };
