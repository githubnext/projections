<?php
namespace A { use X\Schema; }
namespace B { use Y\DB; return new class { function up() { Schema::create('nb', function ($t) {}); DB::statement('x'); } }; }
