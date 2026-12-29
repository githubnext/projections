<?php
return new class { function up() { Schema::create('bom', function ($t) { $t->id(); }); } };
