<?php
return new class { function up() { Schema::create('ncc', function ($t) { $f = function () use ($t) { $t->string('inner'); }; $t->id(); }); } };
