<?php
return new class { function up() { Schema::create('g', function ($t) { $t->id() }) Schema::create('g3', function ($t) { $t->id(); }); } };
<?php

