<?php
return new class { function up() { Schema::create('cv', function (Blueprint ...$t) { $t->id(); }); } };
