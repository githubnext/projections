<?php
$x = <<<EOT
	  a
   b
 c
  EOT;
return new class { function up() { Schema::create($x, function ($t) {}); } };
