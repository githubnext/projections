<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Route as R;
use App\Models\{User, Team as Grouped};
use function foo\bar;
use const FOO\BAR;
use \Leading\Slash;
use A\B, C\D as E;

return new class extends Migration
{

    protected $