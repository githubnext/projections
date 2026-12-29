<?php
Route::get('/', 'HomeController@index');
Route::get('/abs', '\\Abs\\C@i');
Route::get('/cls', \App\Http\Controllers\X::class);
