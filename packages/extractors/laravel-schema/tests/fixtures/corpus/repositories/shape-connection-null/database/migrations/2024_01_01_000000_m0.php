<?php
return new class { protected $connection = null; public function up() { Schema::create('cnull', function ($t) { $t->id(); }); } };
