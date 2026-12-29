<?php
enum Status: string { case A = 'a'; }
interface I { function up(); }
return new class { function up() { Schema::create('e', ::function ($t) { $t->string('s')->default(Status::A); }); } };
