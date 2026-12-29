<?php
return new class { protected $connection = 'pgsql'; public $tables = ['a', 'b']; var $v = 1; public static $s = 's'; public function up() { Schema::create($this->tables, function ($t) {}); Schema::create($this->v, function ($t) {}); Schema::create($this->s, function ($t) {}); Schema::create('conn_table', function ($t) { $t->id(); $t->foreignId('user_id')->constrained(); }); } };
