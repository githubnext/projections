<?php
return new class { protected $connection = PHP_EOL; public function up() { Schema::create('cc', function ($t) { $t->id(); }); } };
