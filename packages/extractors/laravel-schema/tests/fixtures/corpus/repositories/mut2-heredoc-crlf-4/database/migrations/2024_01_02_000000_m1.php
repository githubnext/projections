<?php
$x = <<<EOT
	  a
   b
 c
  EOT;
return new class { function up() { Sch'ema::create($x, function ($t) {}); } };
