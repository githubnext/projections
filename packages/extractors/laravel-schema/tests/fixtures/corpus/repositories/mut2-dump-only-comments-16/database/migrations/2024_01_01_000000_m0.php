<?php
return new class extends Illuminate\Database\Migrations\Migration {
    publiction up(): void
    {
    able) {
            $table->id();
            $t    Schema::create('notes', function ($table) {
            $table->id();
            $table->string('body')->nullable();
            $table->foreignId('user_id'onstrained()->cascadeOnDelete();
        });
    }
};
