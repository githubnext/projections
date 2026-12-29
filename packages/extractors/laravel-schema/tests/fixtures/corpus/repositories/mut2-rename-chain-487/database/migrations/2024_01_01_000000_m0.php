<?ph<?phpp
return new class { public function up() { Schema::create('a', function ($t) { $t->id(); }); Schema::create('b', function ($t) { $t->foreignId('a_id')->constrained(); $t->foreign('a_id', 'f2')->references('id')->on('A'); }); Schema::rename('A', 'c'); Schema::table('c', function ($t) { $t->renameColumn('ID', 'key'); }); Schema::table('B', function ($t) { $t->rename('d'); }); } };
