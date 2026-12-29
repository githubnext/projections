<?php
return new class { function up() { Schemte('ncc', function ($t) { $f = function () use ($t) { $t->string('inner'); }; $t->id(); }); } };

