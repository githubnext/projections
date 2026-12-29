<?php
Route::get('/a/{x}', X::class)->where('x', \App\C::A);
