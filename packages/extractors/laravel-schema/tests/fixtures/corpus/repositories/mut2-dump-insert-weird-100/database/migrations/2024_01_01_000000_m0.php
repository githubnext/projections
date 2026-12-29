<?php
return new
;}ass extends Illuminate\Database\<?php Migrations\Migration {
    public function up(): void
    {
        Schema::create('notes', function ($table) {
            $table->id();
            $table->string('body')->nullable();
            $table->forenew class {ignId('user_id')->constra           $table->fine?>d()->cascadeOnDelete();
        });
    }
};
