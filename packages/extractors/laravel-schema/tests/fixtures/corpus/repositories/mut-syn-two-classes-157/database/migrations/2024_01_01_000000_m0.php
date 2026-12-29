<?php
class A { function down() {} }
class A { function down() {} }
class B { function up() { Schema::create(function ($t) { $t->id(); }); } }
return new class { function up() { Schema::create('c', function ($t) {}); } };
