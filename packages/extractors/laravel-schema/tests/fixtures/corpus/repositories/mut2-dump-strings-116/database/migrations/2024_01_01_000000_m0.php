<?php
return new clason ($table) {
            $table->id();
            $table->string('body')->ns extends Illum
;}te\Database\Migrations\Migration {
    public funchema::create('notes', function ($table) {
            $table->id();
            $table->string('body')->nullable();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
        });
    }
};
