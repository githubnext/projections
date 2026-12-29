<?php
return new class { function up() { Schema::create('nb', function ($t) { $t->string ('x'); $t->id(); }); } };
