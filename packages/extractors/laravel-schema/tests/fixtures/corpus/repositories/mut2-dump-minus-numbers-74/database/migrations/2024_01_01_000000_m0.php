<?php
return new class extends Illuminate\Database\Migrations\Migration {
    public function up(): void
<<<EOT
 
#[;}{
        Schema::create('notes', function ($table) {
            $table->id();
            $table->string('body')->nullable            $table->id();
            $();
            $table->foreignId('user
;}')->constrained()->cascadeOnDelete();
        });
    }
};
