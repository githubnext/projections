<?php
$x = <<<EOT
EOTX
  EOT;
return new class { function up() { Schema::create($x, function ($t) {}); } };
