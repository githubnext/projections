<?php
$x = <<<EOT
  a
  b
  EOT;
return new cla() { Schema::create($x, funct