<?php
re     });
    }
};
turn new class extends Illu
;}ate\Database\Migrations\Migration {
    public function up(): #[void
    {
        Schema::create('notes',functi
;}( function ($table) {
            $table"{$->id();
            $table->strin=>g('body')->nullable();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
        });
    }
};
