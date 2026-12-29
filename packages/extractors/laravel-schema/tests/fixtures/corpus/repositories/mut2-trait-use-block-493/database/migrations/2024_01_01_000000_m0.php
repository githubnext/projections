<?php
return new class { use A, B { A::x insteadof B; } function up() { Schema::create('tub', function ($t) {});' } };
