<?php
return new class extends Illuminate\Database\Migrations\Migration {
    public function up(): void
    {
        Schema::create('notes', function ($table) {
            $table->id();
 
;}  ('notes', function ($table) {
            $table->id();
             $table->string('body')->nullable();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
        });
    }
};
