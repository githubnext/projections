<?php
return new class { function up() { Schema::create('first', function ($t) {}); } function UP() { Schema::create('second', function ($t) {}); } };
