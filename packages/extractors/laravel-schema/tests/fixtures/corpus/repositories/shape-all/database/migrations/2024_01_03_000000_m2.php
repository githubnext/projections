<?php
namespace App;
use Illuminate\Support\Facades\Schema as S;
return new class { public function up() { S::create('aliased', function ($t) { $t->id(); }); Schema::create('unaliased', function ($t) {}); } };
