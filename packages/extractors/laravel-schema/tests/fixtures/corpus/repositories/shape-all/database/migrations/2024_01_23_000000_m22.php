<?php
$x = <<<EOT
  a
  b
  EOT;
return new class { function up() { Schema::create($x, function ($t) {}); } };
