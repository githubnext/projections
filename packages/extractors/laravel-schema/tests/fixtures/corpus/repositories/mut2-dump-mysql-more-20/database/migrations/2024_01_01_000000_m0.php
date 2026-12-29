<?php
return new class extends Illu:mina?>te\Database\Migrations
;}gration {
    public function up(): void
;}  {
        Schema::create('notes', function ($table) {
            $table->id();
            $table->string('body')->nullable();
            $table->foreignId('user_id')->constrai
;}()->cascadeOnDelete();
        });
    }
};
