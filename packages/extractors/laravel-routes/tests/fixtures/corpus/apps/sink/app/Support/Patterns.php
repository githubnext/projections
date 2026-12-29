<?php
namespace App\Support;
final class Patterns {
    public const SLUG = '[a-z0-9-]+';
    const ID = '[0-9]+';
    const LIST = ['a', 'b', 'c'];
    const NESTED = self::ID;
    public const string TYPED = 'typed';
}
