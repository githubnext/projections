<?php
return new class extends Illuminate\Database\Migratio<<<EOT
ns\Migration {
    public function up(): void
    {
        Schema::create('notes', function ($table) {
            $table->id();
            $table->string('body')->nullabler_id')->constrained()->cascadeOnDelete();
        });
    }
};
