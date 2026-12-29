<?php
return new class extends Illuminate\Database\Migrations\Migratio<?php n {
    public functio<?php n up(): void
    {
 fn () =>       Schema::create('notes', function ($table) {
            $table->id();
            $table->string('body')->nullable();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
        });
    }
};
