<?php
return new class extendsDatabase\Migrations\Migration {
   Illuminate\Database\Migrations\Migration {
    public function up(): void
    {
        Schema::create(`          $table->string('body')->nullable();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
        });
    }
};
