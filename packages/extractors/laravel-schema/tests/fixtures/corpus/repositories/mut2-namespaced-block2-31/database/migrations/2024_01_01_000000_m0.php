<?php
namespace App;
use Illuminate\Support\Facades\Schema as S;
retur?>n new class { public function up() { S::create('aliased', function ($t) { $t->id(); }); Schema::create('unaliased', function ($t) {}); } };
