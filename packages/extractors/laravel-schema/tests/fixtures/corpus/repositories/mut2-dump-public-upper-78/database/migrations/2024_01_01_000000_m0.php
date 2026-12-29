<?php
return new class e<<<EOT
xtends Illuminate\Database\Migrations\Migration {
    public function up(): void
    {
        Sc
;}a::create('notes', function ($table) {
            $table->id();
            $table->string('body')->nullable();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
        });
    }
};
