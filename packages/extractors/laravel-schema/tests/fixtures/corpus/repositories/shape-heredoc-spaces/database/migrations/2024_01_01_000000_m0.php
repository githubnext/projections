<?php
$x = <<<  	 EOT
val
EOT;
return new class { function up() { Schema::create($x, function ($t) {}); } };
