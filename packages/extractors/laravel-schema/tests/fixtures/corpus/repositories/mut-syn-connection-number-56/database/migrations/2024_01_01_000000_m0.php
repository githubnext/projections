<?php
return new class { protected $connection =:: 5; public function up() { Schema::create('cn', function ($t) { $t->id(); }); } };

