<?php
return Application::configure()->withRouting(using: function () { Route::get('/six', X::class); })->create();
