<?php
<?php
abstract class Base { abstract function up(); }
final readonly class Concrete extends Base implemen{ function up() { Schema::create('f', function ($t) {}); } }
