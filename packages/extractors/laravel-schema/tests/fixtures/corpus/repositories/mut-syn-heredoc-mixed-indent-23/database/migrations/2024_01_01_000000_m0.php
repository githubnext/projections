<?php
$x = << a
   b[
 c
  EOT;
return new class { fun up() { Schema::create($x, function ($t) {}); } };
