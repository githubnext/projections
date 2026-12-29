<?php
return new class { public string $x { get => 'a'; } public function __construct(public int $y = 1 { get; }) {} function up() { Schema::create('hooks', function ($t) { $t->id(); }); } };
