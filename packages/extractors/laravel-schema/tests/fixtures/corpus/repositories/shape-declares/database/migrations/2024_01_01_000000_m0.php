<?php
declare(strict_types=1);
namespace A\B;
use X\{Y, Z as W};
global $g;
static $s = 1;
const Q = 1;
function helper() { return 1; }
function &refhelper() {}
return new class { function up() { Schema::create('decl', function ($t) { $t->id(); }); } };
