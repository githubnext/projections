<?php
Route::get('/user', 'UserController@show');
Route::apiResource('items', 'ItemController');
