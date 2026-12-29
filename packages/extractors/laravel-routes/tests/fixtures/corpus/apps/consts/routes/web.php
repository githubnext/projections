<?php
use App\C;
Route::get('/a/{x}', X::class)->where('x', C::A);
Route::get('/b/{x}', X::class)->where('x', C::B);
Route::get('/c/{x}', X::class)->where(C::ARR);
Route::get('/d/{x}', X::class)->where('x', C::NUM);
Route::get('/e/{x}', X::class)->where('x', C::F);
Route::get('/f/{x}', X::class)->defaults('x', C::T);
Route::get('/g/{x}', X::class)->where('x', \Lead\L::P);
Route::get('/h/{x}', X::class)->where('x', self::A);
Route::get('/i/{x}', X::class)->where('x', C::MISSING);
Route::get('/j/{x}', X::class)->where('x', Missing::A);
Route::get(C::A . '/k', X::class);
