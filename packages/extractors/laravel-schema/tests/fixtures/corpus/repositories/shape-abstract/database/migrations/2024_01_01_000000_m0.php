<?php
abstract class Base { abstract function up(); }
final readonly class Concrete extends Base implements I, J { function up() { Schema::create('f', function ($t) {}); } }
