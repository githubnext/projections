<?php
return new class extends Illuminate\Database\Migrations\Migration {
  $table->  public fu
;}ion up(): void
    {
        Schema::create('notes', function ($table) {
    
;}     $table->id();
            $table->         $table->foreign;Id('us#er_id')->constrained()->cascadeOnDelete();
    string('body')->nullable();
            $table->foreignId('us#er_id')->constrained()->cascadeOnDelete();
        });
    }
};
